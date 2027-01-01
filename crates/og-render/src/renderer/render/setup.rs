//! Setup stage.

use super::*;

impl Renderer {
    pub(super) fn prepare_frame_resources(
        &mut self,
        scene: &RenderScene,
    ) -> Option<crate::PixelFit> {
        self.apply_quality(&scene.frame.quality);
        // The render origin moved (`origin.rs`): what the renderer keeps
        // from the frames before moves with it, so the move is invisible.
        if scene.frame.origin != self.temporal.history.drawn_origin {
            let d = self.temporal.history.drawn_origin - scene.frame.origin;
            self.temporal.history.prev_view_proj = self
                .temporal
                .history
                .prev_view_proj
                .map(|m| crate::origin::shift_matrix(m, d));
            self.temporal.history.taa_history = self
                .temporal
                .history
                .taa_history
                .map(|m| crate::origin::shift_matrix(m, d));
            self.particles.gpu.shift(d);
            self.strips.trails.shift(d);
            if let Some(g) = &mut self.strips.gpu_trails {
                g.shift(d);
            }
            self.temporal.history.drawn_origin = scene.frame.origin;
            self.temporal.history.revisions.origin =
                self.temporal.history.revisions.origin.wrapping_add(1);
        }
        // A look that switches the stylisation on or off (passes added or
        // removed, the pixel grid, the material style) is a cut: no ghost of
        // the old look in the first frame of the new one.
        // So is a camera cut (`RenderScene::camera_cut`): TAA keeps no
        // ghost of the previous shot. TAA is the only history the renderer
        // reprojects; motion vectors take the cut from `prev_view_proj`.
        // And so is a clock set from the day to the night, a cut in time: there
        // are eighteen stops between them, an eye takes a second for each, and
        // the day's picture would light the night's. One that runs, however
        // fast, turns the sun by less than 5 degrees a frame.
        let sun = scene.lighting.environment.sky.sun_direction;
        let sky = crate::sky_clear::live_light(scene).map(|l| (l, sun.normalize_or_zero()));
        let leapt = self.temporal.sky.zip(sky).is_some_and(|(was, now)| {
            crate::sky_clear::light_changed(Some(was.0), Some(now.0)) && was.1.dot(now.1) < 0.9962
        });
        self.temporal.sky = sky;
        let cut = scene.frame.camera_cut || leapt;
        let chain = scene.look.stylise.chain_bits();
        if cut || self.temporal.stylise_chain.is_some_and(|c| c != chain) {
            self.reset_history();
        }
        if cut {
            self.post.forget_exposure();
            if let Some(c) = &self.sky.sky_capture {
                c.cancel_slice();
            }
        } else if scene.frame.loading {
            self.post.forget_exposure();
        }
        self.temporal.stylise_chain = Some(chain);
        let (grid, pixel) = self.pixel_grid(scene.look.stylise.pixel);
        // The render scale's frame (not a pixel grid) below the
        // output under TAA is resolved to the output by TAA itself (TAAU);
        // above it, it is supersampled and scaled down after TAA.
        let out = (self.out_width, self.out_height);
        let taau = pixel.is_none() && grid != out && grid.0 <= out.0 && grid.1 <= out.1;
        self.scene_size(grid.0, grid.1, taau);
        self.settle_fsr(scene);
        self.warn_without(scene);
        self.fit_shadow_atlas(scene);
        self.sky.ground.fit(&self.device, scene);
        self.keep_loading();
        self.prepare_field(scene);
        self.keep_loading();
        // The reflections' targets (ssr.rs), before the frame groups that
        // bind them: new ones make the groups again.
        if let Some(s) = self.frame_ssr(scene)
            && self
                .ssr
                .ensure_targets(&self.device, &s, (self.width, self.height))
        {
            self.lights.environment = None;
        }
        self.fit_reflection_atlas(scene);
        self.ensure_environment(scene);
        self.write_sky_params(scene);
        pixel
    }

    /// Says once for each lit feature the renderer was made without
    /// (RenderDesc::without) that the scene uses it, so it is not drawn.
    fn warn_without(&mut self, scene: &RenderScene) {
        let off = self.info.without;
        if off.is_empty() {
            return;
        }
        let used = scene_features(scene).with(
            crate::pipeline_features::Features::CARRIED,
            !scene.objects.worn.is_empty(),
        );
        for (feature, name) in LitFeatures::NAMED {
            if off.contains(feature)
                && used.contains(feature.features())
                && !self.lit.warned_without.contains(feature)
            {
                self.lit.warned_without = self.lit.warned_without | feature;
                log::warn!(
                    "og-render: the scene uses {name}, but the renderer was made without it \
                     (RenderOptions.without), so it is not drawn"
                );
            }
        }
    }

    /// Whether `light`'s kind is drawn: a renderer made without rect lights
    /// (RenderDesc::without) keeps none ([`clusters::ClusterBuilder::skip_rects`]).
    pub(crate) fn kept_kind(&self, light: &LightDesc) -> bool {
        !(self.lights.clusters.skip_rects && matches!(light.kind, LightKind::Rect { .. }))
    }

    pub(super) fn prepare_frame_probes(
        &mut self,
        scene: &RenderScene,
    ) -> (probes::ProbeFrame, Vec<ReflectionProbe>) {
        self.lights
            .lightmaps
            .prepare(&self.device, &self.queue, &scene.lighting.baked);
        // Reflection probes: their layers of the reflection atlas, their due
        // captures and the probe table (probes.rs).
        let frame = &scene.frame;
        let plays = !(frame.loading || frame.prepare_scripted)
            && !(self.awaiting_display || self.capturing);
        let probe_frame = self.probes.prepare(
            &self.device,
            &self.queue,
            &self.lights.ibl,
            (&self.lights.reflections, &self.lights.field.buffer),
            scene,
            self.samples,
            |h| {
                self.rw
                    .cache
                    .environment_maps
                    .get(h.index())
                    .and_then(Option::as_ref)
                    .map(|m| &m.view)
            },
            |p| (self.gi_probes.as_ref()).and_then(|g| g.lights(p, scene.frame.camera.position)),
            probes::Shown {
                paced: plays && frame.display,
                plays,
                cut: frame.camera_cut || frame.unseen,
            },
        );
        let active_probes: Vec<ReflectionProbe> = probe_frame.active.iter().map(|a| a.0).collect();
        (probe_frame, active_probes)
    }

    pub(super) fn prepare_full_meshes(&mut self, scene: &RenderScene, batches: &[Batch]) {
        // The f32 vertices of compact meshes drawn without their compact
        // ones, and of scattered meshes drawn otherwise: by a material that
        // is not plain, or skinned.
        let full_key = (
            scene.id(),
            self.rw.instances.sorted.revisions().structure,
            self.rw.phases.batches.revision,
            self.rw.cache.asset_rev,
            self.rw.cache.meshes_ready,
        );
        let check_batches = self.rw.phases.full_meshes_key != Some(full_key);
        let needs_full = |m: usize| {
            self.rw.cache.meshes.get(m).is_some_and(|g| {
                !g.full
                    && g.revision != DEFERRED_REVISION
                    && g.index_count > 0
                    && !scene.meshes()[m].vertices.is_empty()
            })
        };
        let mut full = Vec::new();
        if check_batches {
            for b in batches.iter().filter(|b| !b.compact) {
                if needs_full(b.mesh) {
                    full.push(b.mesh);
                }
            }
        }
        for s in &scene.objects.skinned_instances {
            let m = s.mesh.index();
            if needs_full(m) {
                full.push(m);
            }
        }
        // A lake drawn over its outline's mesh reads its f32 vertices.
        for w in &scene.world.water {
            if let crate::WaterForm::Lake(crate::LakeForm {
                outline: crate::LakeOutline::Mesh { mesh, .. },
                ..
            }) = &w.form
                && needs_full(mesh.index())
            {
                full.push(mesh.index());
            }
        }
        let more = !full.is_empty();
        for mesh in full {
            self.ensure_full(scene, mesh);
        }
        // A scattered mesh drawn another way too takes its clusters.
        if more {
            self.sync_meshlet_pool(scene);
        }
        for mesh in scene.world.scatters.iter().flat_map(|s| s.meshes()) {
            self.ensure_scattered(scene, mesh.index());
        }
        // Non-compact meshes drawn in standard batches (including pooled
        // meshlet meshes falling back to a non-meshlet shadow/occluder pass)
        // need the lean 12 B/vertex `positions` buffer on demand.
        if check_batches {
            let mut pos_needed = Vec::new();
            for b in batches.iter().filter(|b| !b.compact) {
                if self.rw.cache.meshes.get(b.mesh).is_some_and(|g| {
                    !g.has_positions
                        && !g.simulated
                        && g.revision != DEFERRED_REVISION
                        && g.index_count > 0
                        && !scene.meshes()[b.mesh].vertices.is_empty()
                }) {
                    pos_needed.push(b.mesh);
                }
            }
            for mesh in pos_needed {
                self.ensure_positions(scene, mesh);
            }
            self.rw.phases.full_meshes_key = Some((
                scene.id(),
                self.rw.instances.sorted.revisions().structure,
                self.rw.phases.batches.revision,
                self.rw.cache.asset_rev,
                self.rw.cache.meshes_ready,
            ));
        }
    }
}

/// The lit features `scene` draws with: the mechanisms' and the systems'.
pub(crate) fn scene_features(scene: &RenderScene) -> crate::pipeline_features::Features {
    crate::pipeline_features::Features::of(scene) | crate::systems::features(scene)
}
