//! High-level frame orchestrator (<180 LOC), delegating each rendering phase
//! to cohesive node modules under `crates/og-render/src/graph/nodes/`.

use super::*;

impl Renderer {
    /// Draws one frame of `scene` into `target`.
    pub fn render(
        &mut self,
        scene: &RenderScene,
        target: &RenderTarget,
    ) -> Result<FrameStats, RenderError> {
        if let Some(reason) = self.lost() {
            return Err(RenderError::DeviceLost(reason));
        }
        if let Some(stale) = scene.stale_handle() {
            return Err(RenderError::InvalidHandle(stale));
        }
        // Early COVERED bailout before CPU sync & GPU uploads.
        if matches!(target, RenderTarget::Surface)
            && COVERED.load(std::sync::atomic::Ordering::Relaxed)
        {
            if let Some(gc) = self.visibility.gpu_cull.as_mut() {
                gc.dropped();
            }
            return Ok(FrameStats {
                covered_skipped: true,
                ..Default::default()
            });
        }

        let first = cfg!(not(target_arch = "wasm32")) && self.frame_index == 0;
        let _policy = crate::deferred::FramePolicy::open(
            !scene.frame.display || self.capturing || self.uploads_whole || first,
        );
        crate::pipeline_features::begin_frame();
        let mut stages = Stages::start(self.clock);
        crate::deferred::take_waited_us();
        self.surface_wait_ms.set(0.0);

        // Browser-driven frames and their readbacks share a single binary.
        // Interactive frames still specialise to the active scene.
        let features = if self.capturing
            || (cfg!(target_arch = "wasm32")
                && (!scene.frame.display || scene.frame.prepare_scripted))
        {
            crate::pipeline_features::Features::ALL
        } else {
            super::setup::scene_features(scene)
        }
        .with_filter(self.shadow_filter(scene));
        self.sync_shadow_filter_variants(features);
        self.frame_features = features;
        if let Some(t) = self.world.terrain.get_mut() {
            t.features = self.frame_features;
        }
        if let Some(s) = self.world.scatter.get_mut() {
            s.features = self.frame_features;
        }
        self.reach = super::readback::Reach::of(scene);
        self.particles.gpu.note_loaded(scene);
        // On the web a frame that would wait compiles on the GPU process's
        // main task, where a cold driver cache outlasted Chrome's watchdog.
        // These passes' pipelines are drawn with outside a pass that can skip
        // a draw, so a display frame asks for them ahead, on the browser's
        // asynchronous constructors, and draws nothing until they are made:
        // it counts as skipped, so the play gate (or the harness's prepare
        // frames) draws it again. A frame that waits still makes them at once.
        #[cfg(target_arch = "wasm32")]
        if !crate::deferred::waits() && !self.pass_pipelines_ahead(scene) {
            if let Some(gc) = self.visibility.gpu_cull.as_mut() {
                gc.dropped();
            }
            crate::deferred::skip();
            return Ok(FrameStats::default());
        }

        // Match surface two-frame latency for offscreen submissions.
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(target, RenderTarget::Offscreen) && self.offscreen_submissions.len() == 2 {
            crate::traffic::poll(
                &self.device,
                wgpu::PollType::Wait {
                    submission_index: self.offscreen_submissions.front().cloned(),
                    timeout: Some(crate::capture::BACKLOG_TIMEOUT),
                },
            )
            .map_err(|e| RenderError::Readback(format!("waiting for an offscreen frame: {e}")))?;
            self.offscreen_submissions.pop_front();
        }
        stages.end("wait for frame N-2");
        self.sync(scene)?;
        stages.end("sync");

        // Keep the per-frame upload budget, but don't draw the recovered
        // world into the surface or its temporal histories with stand-ins.
        if self.restoring_slots != 0 {
            let slots = self.restoring_slots.min(self.cache.texture_revisions.len());
            if self.cache.texture_revisions[..slots].contains(&DEFERRED_REVISION) {
                if let Some(gc) = self.visibility.gpu_cull.as_mut() {
                    gc.dropped();
                }
                crate::deferred::skip();
                return Ok(FrameStats::default());
            }
            self.restoring_slots = 0;
        }

        let mut frames = PassFrames::default();
        let mut plans = FramePlans::default();

        // 1. Scene prep: batches, crowds, skinned culling, camera & reflections.
        let (mut prep, _samples_changed) = self.node_prepare_scene(scene, &mut stages)?;
        // 2. Effects, particles, pipeline warming, overlay, lines & sprite arenas.
        let fx =
            self.node_prepare_effects(scene, &mut prep, &mut frames, &mut plans, &mut stages)?;
        // 3. Shadow inputs, GPU/CPU culling plans, world, lights & shadow planning.
        let mut cw = self.node_prepare_cull_world(
            scene,
            &mut prep,
            &fx,
            &mut frames,
            &mut plans,
            &mut stages,
        )?;
        // 4. Uploads, uniforms, data-driven pass list, RenderGraph v2 & surface acquire.
        let ug = self.node_upload_and_graph(
            scene,
            target,
            &mut prep,
            &fx,
            &mut cw,
            &mut frames,
            &mut plans,
            &mut stages,
        )?;
        // 5. Pre-graph compute, bindings, graph execution & frame submission.
        let stats =
            self.node_bind_and_encode(scene, target, prep, fx, cw, ug, frames, plans, &mut stages)?;
        self.stage_ms = stages.done;
        Ok(stats)
    }

    /// Asks for the pipelines of the passes drawn outside a skipping pass
    /// (see `draw_frame`); whether all are made.
    #[cfg(target_arch = "wasm32")]
    fn pass_pipelines_ahead(&mut self, scene: &RenderScene) -> bool {
        // The first culling plan can only ask for meshlet draw pipelines once
        // both compute stages are ready. Start both alongside post processing
        // rather than after the first round of draws has finished compiling.
        if self.visibility.meshlet.is_none()
            && self.meshlets(scene)
            && scene.mesh_clusters_all().iter().any(Option::is_some)
        {
            self.visibility
                .culling(&self.device, &self.queue, self.info.indirect_per_draw)
                .ready();
            self.visibility
                .clusters(&self.device, &self.world.wind_field.lean_view)
                .ready();
        }
        let post = &scene.look.post;
        let quality = &scene.frame.quality;
        let depth_mips = (quality.ambient_occlusion && post.ao.is_some())
            || (quality.global_illumination && quality.ssgi && post.gi.is_some());
        let made = [
            !quality.bloom || post.bloom.is_none() || self.post.bloom_spd.ahead(),
            !matches!(scene.frame.camera.exposure, Exposure::Auto { .. })
                || self.post.exposure_hist.ahead(),
            !quality.contact_shadows || !self.reach.world || self.post.contact.ahead(),
            !depth_mips || self.post.depth_mips.ahead(),
            self.frame_ssr(scene).is_none() || self.ssr.ahead(),
            self.particles.gpu.ahead(),
        ];
        made.iter().all(|&m| m)
    }

    /// Updates shadow filter variant selectors on filter change without
    /// evicting any pipeline cache (3-bucket `Variants`).
    fn sync_shadow_filter_variants(&mut self, features: crate::pipeline_features::Features) {
        let filters = crate::pipeline_features::Features::FILTERS;
        if features & filters == self.frame_features & filters {
            return;
        }
        for p in [
            &self.sky.ground.pipeline,
            &self.sprite.sprite_pipeline,
            &self.sprite.sprite_additive_pipeline,
        ]
        .into_iter()
        .chain(&self.strips.ribbon_pipelines)
        .chain(self.strips.gpu_trails.iter().flat_map(|g| &g.pipelines))
        {
            p.set_variant(features.filter_index());
        }
        self.particles.gpu.set_shadow_filter(features);
    }
}
