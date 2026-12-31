//! Stage 2 node: particles, frame effects, pipeline warming, overlay,
//! lines, sprite/strip arenas, OIT planning, and sprite groups.

use super::super::*;

impl Renderer {
    #[allow(clippy::too_many_lines)]
    pub(in crate::renderer::render) fn node_prepare_effects<'f>(
        &mut self,
        scene: &'f RenderScene,
        prep: &mut ScenePrepBoard,
        frames: &mut PassFrames,
        plans: &mut FramePlans<'f>,
        stages: &mut Stages,
    ) -> Result<EffectsBoard, RenderError> {
        let post_fx = &scene.look.post;
        let scene_water: &[crate::WaterBody] = &scene.world.water;
        let main_oit_capable = self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND)
            && scene.frame.debug == DebugView::None;
        // No view or probe draws the effects beside the main camera.
        let one_eye = scene.frame.views.is_empty() && scene.lighting.reflection_probes.is_empty();
        // Views, probes and mirrors blend them in order.
        let oit_order_free = main_oit_capable && one_eye && prep.reflections.is_empty();
        let simulate_particles = self.particles.simulation == ParticleSimulation::Auto
            && self.runs(FramePass::Particles);
        let focal = if one_eye {
            crate::lod::pixel_distance(prep.cam.view_proj, self.height)
        } else {
            f32::INFINITY
        };
        // A fall's water in the air is a fluid where the device simulates them.
        let fall_fluids = self.world.visual_fluids.is_some()
            && scene
                .world
                .fluids_3d
                .iter()
                .any(|f| f.visual.as_ref().is_some_and(|v| v.lip.is_some()));
        let water_spray = match self.world.water.get_mut() {
            Some(w) if !scene_water.is_empty() => w.prepare_spray(
                &self.device,
                &self.queue,
                scene,
                (prep.camera.position, focal),
                fall_fluids,
            ),
            Some(w) => w.no_spray(),
            None => &[],
        };
        let mut internal = water_spray.to_vec();
        self.world
            .dust
            .raise(scene, prep.camera.position, &mut internal);
        let textures = &self.rw.cache.textures;
        let particle_frame = self.particles.gpu.prepare(
            &self.device,
            &self.queue,
            scene,
            simulate_particles,
            self.info.caps.contains(Caps::INDIRECT),
            main_oit_capable,
            oit_order_free,
            textures.len(),
            |i| textures[i].alpha_bounds,
            prep.camera.position,
            prep.cam.forward,
            &crate::particles_gpu::RainView {
                view_proj: prep.cam.view_proj,
                up: prep.cam.view.row(1).truncate(),
                at: prep.camera.position,
                height: self.height as f32,
            },
            &internal,
            &crate::particles::effect_mesh::Posed {
                data: &prep.skinned_data,
                origins: &prep.skinned.origins,
                skins: &self.rw.cache.skins,
            },
        )?;
        for &m in &particle_frame.meshes {
            self.ensure_full(scene, m);
        }
        {
            let textures = &self.rw.cache.textures;
            self.particles.gpu.effects.prepare(
                &self.device,
                &self.queue,
                scene.effect_materials(),
                scene.shaders(),
                |t| textures.get(t.index()).map(|g| &g.view),
            )?;
        }
        let effects = self.decide_effects(DecideEffectsInputs {
            scene,
            cam: &prep.cam,
            batches: &prep.batches,
            skinned_batches: &prep.skinned_batches,
            skinned: &prep.skinned,
            skinned_motion: prep.skinned_motion,
            temporal: prep.temporal,
            taa_on: prep.temporal,
            volumetric_fog: &prep.volumetric_fog,
            particle_frame: &particle_frame,
            scene_water,
            objects_moved: prep.objects_moved,
        });
        plans.ssr = SsrPass::bind(self, &mut frames.ssr, effects.ssr);
        let secondary = !prep.reflections.is_empty()
            || !prep.view_plans.is_empty()
            || !prep.probe_frame.due.is_empty();
        if self.awaiting_display
            && let Some(grass) = self.world.grass.get_mut()
        {
            grass.start_draw(&self.device, effects.prepass);
        }
        // Secondary views draw physical materials with standard PBR. Plain
        // materials with full vertices can use that same shader (pbr_lean.wgsl)
        // instead of compiling another lit and depth pair. Only at 1x, where
        // both materials share the discard state; compact layouts never match.
        let mut standard = Vec::new();
        if Batch::shared_discard(self.samples)
            && !crate::deferred::waits()
            && !scene.frame.prepare_scripted
        {
            let key = |b: &Batch| (b.faces, b.blend, false, b.lit_cut(self.samples, false));
            if self.awaiting_display && secondary {
                for b in &prep.batches {
                    if b.physical
                        && !b.blend
                        && b.shader.is_none()
                        && !b.array
                        && self.lights.lightmaps.group(b.mesh).is_none()
                        && !standard.contains(&key(b))
                    {
                        standard.push(key(b));
                    }
                }
            }
            // A probe need not be due again next frame. Keep using the
            // requested slot then, rather than dropping draws for a new one.
            for b in prep.batches.iter_mut().chain(&mut prep.ahead) {
                if !b.lean
                    || b.compact
                    || self.lit.lean_pipelines.contains_key(&(
                        b.faces,
                        b.lit_discard(self.samples),
                        b.compact,
                    ))
                {
                    continue;
                }
                if standard.contains(&key(b))
                    || self
                        .lit
                        .pbr_pipelines
                        .get(&key(b))
                        .is_some_and(|v| v.each().any(|p| p.asked()))
                {
                    b.lean = false;
                }
            }
        }
        let (face_fluid, face_depth, object_space) =
            self.prepare_frame_pipelines(PrepareFramePipelinesInputs {
                scene,
                ao: effects.ao_array,
                probe_light: effects.probe_light,
                batches: &mut prep.batches,
                ahead: &mut prep.ahead,
                skinned_batches: &mut prep.skinned_batches,
                skinned_visible: &mut prep.skinned_visible,
                view_skinned: &mut prep.view_skinned,
                probe_skinned: &mut prep.probe_skinned,
                particle_frame: &particle_frame,
                view_plans: &prep.view_plans,
                probe_frame: &prep.probe_frame,
                fluids_3d: effects.fluids_3d,
                scene_water,
                prepass: effects.prepass,
                // A probe held back while the world is revealed is captured
                // right after: its pipelines are this frame's to ask for.
                secondary: secondary
                    || (prep.active_probes.iter()).any(|p| p.defer_capture && p.baked.is_none()),
            });
        // Meshlets leave ordinary slots lazy, but the visible skinned meshes
        // still draw with them. Queue those alongside the secondary cameras'
        // PBR variants before terrain and post fill the web queue.
        if self.awaiting_display && self.rw.visibility.meshlet.is_some() {
            for b in &prep.skinned_visible {
                if b.shader.is_some() || b.array {
                    continue;
                }
                let key = (b.faces, b.blend, true, b.lit_cut(self.samples, false));
                let features = b.camera_features(true, self.frame_features);
                self.lit.pbr_pipelines[&key].start(features);
                if effects.prepass && !b.transparent {
                    self.prepass.prepass_pipelines[&(b.faces, true, b.lit_discard(1))]
                        .start(features);
                }
            }
            for key in standard {
                self.lit.pbr_pipelines[&key].start(self.frame_features);
            }
        }
        if let Some(t) = self.world.terrain.get() {
            let mut stamp_views = Vec::new();
            if self.awaiting_display && !scene.world.terrain_stamps.is_empty() {
                stamp_views.push(prep.view_frustum.clone());
                let secondary_views = prep
                    .reflections
                    .iter()
                    .map(|r| r.3)
                    .chain(prep.view_plans.iter().map(|p| p.frame.view_proj))
                    .chain(prep.probe_faces.iter().flatten().map(|f| f.view_proj));
                stamp_views.extend(secondary_views.map(Frustum::from_view_proj));
            }
            t.start_passes(scene, effects.prepass || self.terrain_depth(), &stamp_views);
        }
        {
            use crate::deferred::Start;
            if CloudsPass::runs(scene) {
                if effects.prepass {
                    self.sky.clouds_low.march_depth.start();
                } else {
                    self.sky.clouds_low.march.start();
                }
                self.sky.clouds_low.resolve.start();
                self.sky.sky_look_pipeline.start();
                if !prep.reflections.is_empty() {
                    self.sky.clouds_low.march.start();
                    self.sky.clouds_low.sky.start();
                }
            }
            match scene.lighting.background() {
                Background::Sky
                    if self.sky.ground.maps.is_some() && ground_heights::wanted(scene) =>
                {
                    self.sky.ground.pipeline.start()
                }
                _ if CloudsPass::runs(scene) => self.sky.clouds_low.sky.start(),
                Background::Sky | Background::Color(_) => self.sky.sky_pipeline.start(),
                Background::Procedural => self.sky.sky_look_pipeline.start(),
            }
            if scene.frame.plate.is_some_and(|p| p.active()) {
                self.sprite.sprite_cover_pipeline.start();
                self.sprite.plate_pipeline.start();
            }
            if scene.frame.plate_over.is_some_and(|p| p.active()) {
                self.sprite.sprite_cover_pipeline.start();
                self.sprite.plate_over_pipeline.start();
            }
        }
        self.post.start(self.temporal.history.taa_history.is_some());
        if self.awaiting_display {
            if let Some(resolution) = effects.ao_resolution() {
                self.post.start_ao(
                    resolution,
                    effects.gi.is_some(),
                    effects.bent,
                    effects.gtao(),
                );
            }
            if matches!(prep.camera.exposure, Exposure::Auto { .. }) {
                self.post.start_adapt();
            }
            if effects.motion_blur.is_some() {
                self.post.start_motion();
            }
            if prep.temporal
                && effects.prepass
                && (effects.motion_blur.is_some()
                    || effects.dof.is_some()
                    || effects.screen_blur.is_some())
            {
                self.post.start_resolved_depth();
            }
            if effects.lens_rain.is_some() {
                self.post.lens_rain.start();
            }
            if CloudsPass::runs(scene) && effects.prepass {
                use crate::deferred::Start;
                let over = &self.sky.clouds_low.over_opaque;
                over.cell().start();
                if prep.water_visible && self.marking.attached() {
                    over.extra().start();
                }
            }
        }
        // The offscreen warm-up seeds history before the first surface draw.
        if self.awaiting_display && prep.temporal && self.temporal.history.taa_history.is_none() {
            self.post.start(true);
        }
        if prep.water_visible
            && let Some(w) = self.world.water.get_mut()
        {
            w.start(
                scene_water,
                self.frame_features,
                effects.prepass,
                self.marking.attached(),
                effects.prepass && effects.water_light,
            );
            if !crate::deferred::waits() {
                w.ahead(&self.device, &self.queue, scene);
            }
        }
        let decals =
            !scene.effects.decals.is_empty() && !self.info.without.contains(LitFeatures::DECALS);
        let plain = self.lit.plain_effects;
        let read = (
            self.rw.cache.materials.len(),
            self.rw.cache.meshes.len(),
            self.rw.cache.meshes_ready,
            plain,
            decals,
        );
        if self.rw.loaded.0 != read {
            let (mut loaded, mut skinned) = self.loaded_batches(scene);
            for b in (loaded.iter_mut().chain(&mut skinned)).filter(|_| plain) {
                b.effects = true;
            }
            self.rw.loaded = (read, loaded, skinned);
        }
        let filter_key = (
            scene.id(),
            scene.texture_filter_serial(),
            self.rw.cache.textures.len(),
        );
        if self.rw.phases.texture_filter_key != Some(filter_key) {
            for i in 0..self.rw.cache.textures.len() {
                let f = scene.texture_filter(TextureHandle::from_index(i));
                if self.rw.cache.filters.len() <= i {
                    self.rw.cache.filters.resize(i + 1, TextureFilter::Linear);
                }
                if self.rw.cache.filters[i] != f {
                    self.rw.cache.filters[i] = f;
                    self.rw.cache.sprite_groups[i] = None;
                }
            }
            self.rw.phases.texture_filter_key = Some(filter_key);
        }
        self.particles.gpu.ensure_pipelines(
            &self.device,
            &particle_frame,
            self.samples,
            scene.shaders(),
            oit_order_free,
        );
        if self.marking.attached() {
            self.particles.gpu.ensure_pipelines(
                &self.device,
                &particle_frame,
                self.marking.samples(self.samples),
                scene.shaders(),
                main_oit_capable,
            );
        }
        if (self.has_plate(scene) || self.authored_environment(scene))
            && particle_frame.has_half_res(u32::MAX)
        {
            let marked = self.marking.attached();
            self.particles.gpu.half_res.start_share(marked);
        }
        let arrays = &self.rw.cache.texture_arrays;
        let array_layers = |a: TextureArrayHandle| {
            scene
                .contains_texture_array(a)
                .then(|| arrays.get(a.index()).and_then(Option::as_ref))
                .flatten()
                .map(|g| g.info.layers)
        };
        let kept_key = scene.ui.overlay.as_ref().and_then(|o| {
            Some(overlay::KeptOverlay {
                key: o.key?,
                width: self.out_width,
                height: self.out_height,
                scale: overlay::OverlayRenderer::scale(self.out_height, o).to_bits(),
                revisions: og_core::hash::hash_words(
                    scene.texture_array_revisions().iter().copied(),
                ),
                textures: self.rw.cache.textures.len(),
            })
        });
        let kept_frame = match self.overlay.kept.take() {
            Some((key, frame)) if Some(key) == kept_key => Some(frame),
            _ => None,
        };
        let overlay_fresh = kept_frame.is_none();
        let overlay_frame = match (&scene.ui.overlay, kept_frame) {
            (Some(_), Some(frame)) => Some(frame),
            (Some(o), None) => Some(overlay::build(
                o,
                self.rw.cache.textures.len(),
                array_layers,
                {
                    let atlas = scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
                    og_draw::glyphs::GlyphTier::ALL.map(|t| atlas.pages(t).1.max(1) as f32)
                },
            )?),
            (None, _) => None,
        };
        let paint_reads = self.prepare_frame_overlay(scene, &overlay_frame);
        let color_filter = scene
            .look
            .color_filter
            .filter(|_| self.glass_targets.is_some());
        let routed = paint_reads || color_filter.is_some();
        let line_frame = self.prepare_frame_lines(scene, &prep.cam);
        let arenas = self.build_sprite_arenas(SpriteArenaInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            aspect: prep.aspect,
            view_frustum: &prep.view_frustum,
            view_plans: &prep.view_plans,
            reflections: &prep.reflections,
            particle_frame: &particle_frame,
            probe_frame: &prep.probe_frame,
            probe_faces: &prep.probe_faces,
            active_probes: &prep.active_probes,
            oit_order_free,
        })?;
        for samples in [self.samples, self.marking.samples(self.samples)] {
            self.strips.ensure_hook_pipelines(
                &self.device,
                &arenas.ribbon_frame.runs,
                samples,
                scene.frame.debug != DebugView::None,
                scene.shaders(),
                self.frame_features,
            );
        }
        plans.metaballs = MetaballsPass::bind(self, &mut frames.metaballs, arenas.fluids);
        let oit = self.plan_oit_frame(PlanOitFrameInputs {
            scene,
            batches: &prep.batches,
            skinned_batches: &prep.skinned_batches,
            sprite_frame: &arenas.sprite_frame,
            ribbon_frame: &arenas.ribbon_frame,
            particle_frame: &particle_frame,
        });
        self.prepare_sprite_groups(PrepareSpriteGroupsInputs {
            scene,
            sprite_frame: &arenas.sprite_frame,
            view_sprites: &arenas.view_sprites,
            view_glow_runs: &arenas.view_glow_runs,
            face_sprites: &arenas.face_sprites,
            view_boards: &arenas.view_boards,
            face_boards: &arenas.face_boards,
            gpu_sprites: &arenas.gpu_sprites,
            light_slots: &arenas.light_slots,
            lit_range: arenas.lit_range,
            particle_frame: &particle_frame,
        });
        let lut_index = post_fx.color_grading.map(|g| g.lut.index());
        if let Some(g) = post_fx.color_grading
            && !(scene.contains_lut(g.lut)
                && self
                    .rw
                    .cache
                    .luts
                    .get(g.lut.index())
                    .is_some_and(Option::is_some))
        {
            return Err(RenderError::InvalidHandle(format!(
                "colour grading lut {}",
                g.lut.index()
            )));
        }
        let glow = post_fx.glow.is_some() && !arenas.sprite_frame.glow_runs.is_empty();
        stages.end("effects, pipelines, sprites");

        Ok(EffectsBoard {
            particle_frame,
            effects,
            face_fluid,
            face_depth,
            object_space,
            kept_key,
            overlay_frame,
            overlay_fresh,
            color_filter,
            routed,
            line_frame,
            arenas,
            oit,
            lut_index,
            glow,
        })
    }
}
