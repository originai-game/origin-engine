//! Prepare pipelines stage.

use super::*;

pub(super) struct PrepareFramePipelinesInputs<'a> {
    pub(super) scene: &'a RenderScene,
    /// The AO texture is bound (screen-space AO or GI).
    pub(super) ao: bool,
    /// The prepass gathers the probes' light (post/probe_light.rs).
    pub(super) probe_light: bool,
    pub(super) batches: &'a mut [Batch],
    /// The batches of instances not drawn yet (`Renderer::ahead_batches`).
    pub(super) ahead: &'a mut [Batch],
    pub(super) skinned_batches: &'a mut [Batch],
    pub(super) skinned_visible: &'a mut [Batch],
    pub(super) view_skinned: &'a mut [Vec<Batch>],
    pub(super) probe_skinned: &'a mut [Vec<Batch>],
    pub(super) particle_frame: &'a particles_gpu::ParticleFrame,
    pub(super) view_plans: &'a [views::ViewPlan],
    pub(super) probe_frame: &'a probes::ProbeFrame,
    pub(super) fluids_3d: bool,
    pub(super) scene_water: &'a [crate::WaterBody],
    pub(super) prepass: bool,
    /// A mirror, a view or a probe is drawn, now or as soon as the world shows.
    pub(super) secondary: bool,
}

impl Renderer {
    pub(super) fn prepare_frame_pipelines(
        &mut self,
        PrepareFramePipelinesInputs {
            scene,
            ao,
            probe_light,
            batches,
            ahead,
            skinned_batches,
            skinned_visible,
            view_skinned,
            probe_skinned,
            particle_frame,
            view_plans,
            probe_frame,
            fluids_3d,
            scene_water,
            prepass,
            secondary,
        }: PrepareFramePipelinesInputs<'_>,
    ) -> (bool, bool, bool) {
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(scene.frame.camera.exposure, crate::Exposure::Auto { .. }) {
            let hardware = !prepass;
            let msaa = hardware && self.samples > 1;
            crate::deferred::Start::start(self.post.exposure.incident.pipeline(
                &self.device,
                &self.shared.frame_layout,
                hardware,
                msaa,
            ));
        }
        // Decals and screen-space AO (or GI) need the effect shader on every batch.
        // (No decal in a renderer made without them, RenderDesc::without.)
        let decals =
            !scene.effects.decals.is_empty() && !self.info.without.contains(LitFeatures::DECALS);
        self.lit.plain_effects = ao || decals;
        self.lit.screened = probe_light && self.samples == 1;
        self.lit.gathers = secondary || !scene.lighting.reflection_probes.is_empty();
        // The deferred lit pipelines take it as a feature of their variants
        // (pipeline_features.rs), so turning AO or decals on or off draws
        // with a variant already made while the new one compiles. The
        // frame has it with a material's own effects too (a capture has
        // every feature already).
        let materials = self.rw.cache.any_effects;
        self.frame_features = (self.frame_features).with(
            crate::pipeline_features::Features::EFFECTS,
            self.lit.plain_effects || materials,
        );
        for v in (self.lit.pbr_pipelines.values_mut())
            .chain(self.lit.lean_pipelines.values_mut())
            .chain(
                self.lit
                    .physical
                    .iter_mut()
                    .flat_map(|p| p.pipelines.values_mut()),
            )
            .chain(self.prepass.prepass_pipelines.values_mut())
            .chain(self.prepass.lean_prepass_pipelines.values_mut())
            .chain(self.oit.pipelines.values_mut())
        {
            v.settle();
            // Before a pass waits for one (variants.rs `start_drawn`).
            v.start_drawn(self.frame_features);
        }
        if let Some(bt) = &mut self.lit.bindless {
            bt.settle();
        }
        self.lights.lightmaps.settle();
        if let Some(m) = &mut self.rw.visibility.meshlet {
            m.settle();
            m.start_drawn(self.frame_features);
            if self.lit.plain_effects {
                let features = match self.lit.screened {
                    true => {
                        (self.frame_features).without(crate::pipeline_features::Features::GI_OWN)
                    }
                    false => self.frame_features,
                };
                m.start_effects(
                    &self.device,
                    [
                        &self.shared.frame_layout,
                        &self.shared.material_layout,
                        &self.shared.fx_layout,
                    ],
                    self.samples,
                    features,
                );
            }
        }
        // The pipelines made at once when a frame first needs them (the
        // meshlet, bindless, lightmapped and transmission volume ones) take
        // it as each batch's flag.
        if self.lit.plain_effects {
            for b in (batches.iter_mut())
                .chain(ahead.iter_mut())
                .chain(skinned_batches.iter_mut())
            {
                b.effects = true;
            }
            for b in skinned_visible
                .iter_mut()
                .chain(view_skinned.iter_mut().flatten())
                .chain(probe_skinned.iter_mut().flatten())
            {
                b.effects = true;
            }
        }
        // At one sample a pixel the prepass drew every pixel the opaque pass
        // does. With more, an edge covers pixels it left to the sky.
        // A material shader's own shape is see-through to the lighting and yet
        // drawn as opaque: it gathers for itself, as every such material does.
        for b in (batches.iter_mut())
            .chain(ahead.iter_mut())
            .chain(skinned_batches.iter_mut())
            .chain(skinned_visible.iter_mut())
        {
            b.screened = self.lit.screened && b.effects && !b.transparent && b.shader.is_none();
        }
        // A target's depth texture, and the depth a view's soft particles
        // fade against, are drawn by the view's own prepass (views.rs):
        // its pipelines are the main prepass's.
        let view_depth = particle_frame.soft
            || view_plans
                .iter()
                .any(|p| matches!(p.dest, views::Dest::Texture { depth: Some(_), .. }));
        // A due capture's faces draw their own depth prepass for the water
        // and 3D fluids over them, which also show the copy of the face
        // drawn so far through them, and for their soft particles to fade
        // against (probes.rs `FaceTargets`): only when a capture is due.
        let due = !probe_frame.due.is_empty();
        let face_fluid = due && fluids_3d;
        let face_copy = due && (!scene_water.is_empty() || fluids_3d);
        let face_depth = face_copy || (due && particle_frame.soft);
        if face_depth {
            self.probes
                .ensure_targets(&self.device, probe_frame, face_copy);
        }
        // The 3D fluids' own targets of those faces.
        let fluid_faces: Vec<u32> = if face_fluid {
            let size = |&(slot, _): &(usize, usize)| self.probes.targets_of(slot).size;
            probe_frame.due.iter().map(size).collect()
        } else {
            Vec::new()
        };
        if let Some(f) = self.world.fluid3d.get_mut() {
            f.keep_faces(&self.device, &self.probes.target_sizes(), &fluid_faces);
        }
        let need_prepass = prepass || view_depth || face_depth;
        let bindless_active = self.gpu_culls()
            && self
                .rw
                .visibility
                .gpu_cull
                .as_ref()
                .is_some_and(|gc| gc.uses_first_instance());
        let mdi_prepass = prepass
            && self.mdi_slabs_enabled()
            && self
                .rw
                .cache
                .mesh_allocator
                .as_ref()
                .is_some_and(crate::MeshAllocator::has_slabs);
        let object_space = prepass && scene.look.stylise.in_object_space();
        let pipe_key = crate::renderer::phases::PipelinesCheckKey {
            scene_id: scene.id(),
            structure_rev: self.rw.instances.sorted.revisions().structure,
            batches_rev: self.rw.phases.batches.revision,
            asset_rev: self.rw.cache.asset_rev,
            material_serial: scene.material_serial(),
            samples: self.samples,
            frame_features: self.camera_features(),
            bindless_active,
            mdi_prepass,
            need_prepass,
            object_space,
            lightmap_rev: self.lights.lightmaps.revision(),
        };
        let check_static_pipelines =
            self.rw.phases.pipelines_pending || self.rw.phases.pipelines_key != Some(pipe_key);
        if check_static_pipelines {
            self.ensure_pipelines(batches, skinned_batches, need_prepass, secondary);
        } else if !skinned_batches.is_empty() {
            self.ensure_pipelines(&[], skinned_batches, need_prepass, secondary);
        }
        if let Some(bt) = &mut self.lit.bindless {
            let instance_count = batches
                .iter()
                .map(|b| (b.first + b.count) as usize)
                .max()
                .unwrap_or(0);
            bt.sync_instances(
                &self.device,
                &self.queue,
                self.rw.instances.sorted.revisions().structure,
                instance_count,
                batches,
            );
            bt.ensure_bind_group(
                &self.device,
                &self.shared.default_white,
                &self.shared.default_normal,
                &self.rw.cache.textures,
                &self.shared.material_sampler,
            );
            if bindless_active && check_static_pipelines {
                bt.ensure_pipelines(
                    &self.device,
                    batches,
                    &self.rw.cache.materials,
                    self.samples,
                    (self.frame_features, self.lit.gathers),
                    mdi_prepass,
                );
            }
        }
        // The instances fading in whose first frame is still to come.
        self.ensure_ahead(scene, ahead, need_prepass);
        // A view may draw a skinned batch the main camera culled or hides.
        for v in &*view_skinned {
            self.ensure_pipelines(&[], v, view_depth, true);
        }
        for v in &*probe_skinned {
            self.ensure_pipelines(&[], v, face_depth, true);
        }
        // Lightmapped batches (lightmap.rs): their family's pipeline, and a
        // physical one's standard family too (passes without the physical
        // groups, views and probes, draw it standard).
        if check_static_pipelines {
            for b in &*batches {
                let physical = [b.physical, false];
                for physical in &physical[..if b.physical { 2 } else { 1 }] {
                    let Some(family) = Self::lightmap_family(&self.lights.lightmaps, b, *physical)
                    else {
                        continue;
                    };
                    use lightmap::Family;
                    // Without the planar reflection, where it takes a slot.
                    let lightmap_fx = self
                        .shared
                        .fx_lean_layout
                        .as_ref()
                        .unwrap_or(&self.shared.fx_layout);
                    let filter_only = crate::pipeline_features::Features::FILTERS;
                    let (groups, module, declared) = match family {
                        Family::Standard | Family::Compact => (
                            [&self.shared.material_layout, lightmap_fx],
                            self.lit.pbr_shader.get(),
                            self.lit.pbr_shader.declared,
                        ),
                        Family::Shader(sh) => (
                            [&self.shared.material_layout, lightmap_fx],
                            &self.rw.cache.shaders[sh],
                            filter_only,
                        ),
                        Family::Array => {
                            let a = self.lit.array_maps.as_ref().expect("an array batch");
                            ([&a.layout, lightmap_fx], &a.module, filter_only)
                        }
                        Family::Physical | Family::PhysicalShader(_) => {
                            let p = self.lit.physical.as_ref().expect("a physical batch");
                            let (module, declared) = match family {
                                Family::PhysicalShader(sh) => {
                                    (&self.rw.cache.physical_shaders[&sh], filter_only)
                                }
                                _ => (&p.module, p.declared),
                            };
                            ([&p.material_layout, &p.fx_layout], module, declared)
                        }
                    };
                    self.lights.lightmaps.ensure_pipeline(
                        &self.device,
                        family,
                        groups,
                        module,
                        declared,
                        (b.faces, b.blend, b.effects),
                        self.samples,
                        self.frame_features,
                    );
                }
            }
        }
        // A pattern in object space: the object pass after the prepass.
        if object_space {
            let object = self.prepass.stylise_object.get_or_insert_with(|| {
                stylise_object::ObjectPass::new(&self.device, self.info.without.features())
            });
            if check_static_pipelines {
                for b in batches.iter().filter(|b| !b.transparent) {
                    object.ensure(
                        &self.device,
                        (&self.lit.pbr_layout, &self.lit.pbr_skinned_layout),
                        b.faces,
                        false,
                    );
                }
            }
            for b in skinned_visible.iter() {
                object.ensure(
                    &self.device,
                    (&self.lit.pbr_layout, &self.lit.pbr_skinned_layout),
                    b.faces,
                    true,
                );
            }
        }
        self.rw.phases.pipelines_key = Some(pipe_key);
        self.rw.phases.pipelines_pending = crate::deferred::frame_pipelines_pending() > 0
            || self
                .lit
                .bindless
                .as_ref()
                .is_some_and(|bt| bt.compiling(self.frame_features));
        (face_fluid, face_depth, object_space)
    }

    /// Whether GPU-culled multi-draw indirect over [`MeshAllocator`] slabs is
    /// supported on this device.
    pub(super) fn mdi_slabs_enabled(&self) -> bool {
        self.gpu_culls()
            && !self.info.indirect_per_draw
            && self
                .info
                .caps
                .contains(Caps::MULTI_DRAW_INDIRECT_COUNT | Caps::INDIRECT_FIRST_INSTANCE)
    }
}
