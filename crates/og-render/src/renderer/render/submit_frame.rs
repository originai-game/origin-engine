//! The frame's end: its pass timings kept, the presented frame kept for
//! capture, the debris, cull and frame command buffers submitted (apart
//! under the bisect knob), what waits on the submission told, the surface
//! presented, and the history the next frame reads (TAA's, GI's, the
//! previous camera, time and wind, what the shadow cache, shelter map and
//! ground height map hold) advanced.

use super::*;

pub(super) struct SubmitFrameInputs<'a> {
    pub scene: &'a RenderScene,
    pub target: &'a RenderTarget<'a>,
    pub cam: &'a frame::CameraFrame,
    pub encoder: Encoder,
    pub surface_frame: Option<(
        wgpu::SurfaceTexture,
        wgpu::TextureView,
        Option<wgpu::TextureView>,
    )>,
    pub debris_commands: Option<wgpu::CommandBuffer>,
    pub cull_commands: Vec<wgpu::CommandBuffer>,
    pub pass_ms: Vec<PassTiming>,
    pub pass_queries: Vec<(String, std::ops::Range<u32>)>,
    pub oit_mode: Option<oit::Oit>,
    pub gpu_cull: bool,
    pub temporal: bool,
    pub gi_copy: bool,
    pub t: [f32; 4],
    pub stats: &'a mut FrameStats,
    /// The sorted instances' revisions and whether every instance was the one
    /// before's ([`instances::Sorted::still`]).
    pub sorted: (instances::InstanceRevisions, bool),
    /// What the shelter map holds this frame, and the lee and the ground
    /// height map's keys (`shadow_inputs.rs`), each with whether the frame
    /// draws it again.
    pub shelter: Option<(weather::Held, bool)>,
    pub lee: Option<(u64, bool)>,
    pub ground: Option<(u64, bool)>,
}

impl Renderer {
    #[cfg(target_arch = "wasm32")]
    pub(super) fn track_submission(&mut self) {
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = done.clone();
        self.queue.on_submitted_work_done(move || {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        self.frames_in_flight();
        self.submitted.push_back(done);
    }

    /// Submits and presents the frame and advances the renderer's history.
    #[allow(clippy::too_many_lines)]
    pub(super) fn submit_frame(
        &mut self,
        SubmitFrameInputs {
            scene,
            target,
            cam,
            mut encoder,
            surface_frame,
            debris_commands,
            cull_commands,
            pass_ms,
            pass_queries,
            oit_mode,
            gpu_cull,
            temporal,
            gi_copy,
            t,
            stats,
            sorted: (revisions, still),
            shelter,
            lee,
            ground,
        }: SubmitFrameInputs<'_>,
    ) {
        let gpu_queries = encoder.used();
        self.timing.pass_ms = pass_ms;
        // HDR already rendered scene + overlay into the float offscreen target.
        // Keep that paper-white-linear frame for capture, not the encoded surface.
        if let Some((frame, ..)) = surface_frame
            .as_ref()
            .filter(|_| self.keep_frame && self.display.is_none())
        {
            self.keep_presented(&mut encoder, &frame.texture);
        }
        // A bisect's knob (dev builds): the debris and cull command buffers
        // in a submit of their own, before the frame's (settings.rs
        // `debug_cull_apart`).
        #[cfg(not(feature = "publish"))]
        let (debris_commands, cull_commands) =
            if super::settings::DEBUG_CULL_APART.load(std::sync::atomic::Ordering::Relaxed) {
                self.queue
                    .submit(debris_commands.into_iter().chain(cull_commands));
                (Vec::new(), Vec::new())
            } else {
                (
                    debris_commands.into_iter().collect::<Vec<_>>(),
                    cull_commands.into_iter().collect::<Vec<_>>(),
                )
            };
        if let (Some(t), Some(_)) = (self.timing.gpu_timer.as_mut(), self.timing.clock) {
            t.encode_resolves(&mut encoder);
        }
        // The per-draw args the frame's draws read (WebKit, indirect_own.rs),
        // copied after the cull and before the draws.
        let draw_copies = self
            .rw
            .visibility
            .gpu_cull
            .as_ref()
            .filter(|_| gpu_cull)
            .and_then(|gc| gc.draw_copies(&self.device));
        #[cfg(feature = "frame-bench")]
        encoder.cuts.push(("End".into(), stats.draw_calls));
        #[cfg(feature = "frame-bench")]
        let start = og_lanes::bench::now();
        let commands = encoder.finish_frame();
        #[cfg(feature = "frame-bench")]
        let finished = og_lanes::bench::now();
        let _submission = self.queue.submit(
            debris_commands
                .into_iter()
                .chain(cull_commands)
                .chain(draw_copies)
                .chain(commands),
        );
        #[cfg(feature = "frame-bench")]
        {
            og_lanes::bench::span("finish_encoders", start, finished);
            og_lanes::bench::span("queue_submit", finished, og_lanes::bench::now());
        }
        // The web cannot wait on the device: each frame's completion is
        // kept for the Worker, whose harness frames the display does not
        // pace (`frames_in_flight`).
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (target, _submission);
            self.track_submission();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(target, RenderTarget::Offscreen)
            && let Some(submission) = _submission
        {
            self.offscreen_submissions.push_back(submission);
        }
        self.shadows.shadow_cache.submitted();
        // Layers drawn in a frame that skipped a draw for a pipeline not
        // ready may have skipped a caster's: none is kept (deferred.rs).
        let skipped = crate::deferred::skipped_now() > 0;
        if skipped {
            self.shadows.shadow_cache.forget_layers();
            // The meter may have seen a partial scene, or the adapt pass
            // never wrote its slot. Meter the next complete frame afresh.
            self.post.forget_exposure();
        }
        // The shelter and ground height maps hold what they were drawn
        // from once the frame that drew them is submitted, and nothing
        // known after a frame that skipped a draw.
        let drawn = |map: Option<(u64, bool)>| {
            map.and_then(|(key, redrawn)| (!(redrawn && skipped)).then_some(key))
        };
        self.shadows.shelter_held = shelter
            .filter(|&(_, redrawn)| !(redrawn && skipped))
            .map(|(held, _)| held);
        self.shadows.lee_key = drawn(lee);
        if let Some(m) = &mut self.sky.ground.maps {
            m.key = drawn(ground);
        }
        if let Some(arena) = self
            .oit
            .arena
            .as_ref()
            .filter(|_| oit_mode == Some(oit::Oit::List))
        {
            arena.after_submit();
        }
        if let Some(gc) = self.rw.visibility.gpu_cull.as_mut().filter(|_| gpu_cull) {
            gc.after_submit();
        }
        if let Some(m) = self.rw.visibility.meshlet.as_mut() {
            m.after_submit();
        }
        if let Some(s) = self.world.scatter.get_mut() {
            s.after_submit();
        }
        self.particles.gpu.after_submit();
        #[cfg(not(feature = "publish"))]
        self.post.exposure_hist.after_submit();
        // A request covers the frame submitted (instances_stage, the
        // scatter's cull), and with it the cull record's GPU words.
        if let Some(records) = self.rw.visibility.records.as_mut() {
            records.submitted(gpu_cull && self.rw.visibility.culling_counts);
        }
        self.rw.visibility.culling_counts = false;
        if let (Some(t), Some(c)) = (self.timing.gpu_timer.as_mut(), self.timing.clock) {
            t.after_submit(
                &self.queue,
                self.temporal.frame_index,
                pass_queries,
                gpu_queries,
                c(),
            );
        }
        if let Some((frame, ..)) = surface_frame {
            let asked = self.timing.clock.map(|c| c());
            self.queue.present(frame);
            if let (Some(c), Some(t0)) = (self.timing.clock, asked) {
                self.timing
                    .surface_wait_ms
                    .set(self.timing.surface_wait_ms.get() + c() - t0);
            }
        }
        if temporal {
            // A history reset since the last frame (a cut, a resize, a
            // look switch) starts the count again.
            self.temporal.history.taa_history_frames = match self.temporal.history.taa_history {
                Some(_) => self.temporal.history.taa_history_frames + 1,
                None => 1,
            };
            self.temporal.history.taa_history = Some(cam.view_proj);
        } else {
            self.temporal.history.taa_history = None;
            self.temporal.history.taa_history_frames = 0;
        }
        // The main pass copied its lit image for the next frame's GI.
        self.temporal.gi_history = gi_copy.then_some(self.temporal.frame_index);
        self.temporal.history.prev_view_proj = Some(cam.view_proj);
        self.temporal.history.previous_time = Some(t[0]);
        // Every instance's sway matches what `previous_sway` already holds:
        // kept even when transforms moved without changing sway.
        let kept = self.rw.instances.sway_serial == Some(revisions.update.wrapping_sub(1))
            && (still || self.rw.instances.sway_rev == Some(revisions.sway))
            && self.rw.instances.previous_sway.len() == scene.objects.instances.len();
        if !kept {
            let kept_inst = scene.objects.kept;
            if self.rw.instances.sway_serial == Some(revisions.update.wrapping_sub(1))
                && self.rw.instances.sway_structure_rev == Some(revisions.structure)
                && self.rw.instances.last_changed_valid
                && self.rw.instances.previous_sway.len() == scene.objects.instances.len()
                && kept_inst.from != 0
                && kept_inst.count >= scene.objects.instances.len()
            {
                for &k in &self.rw.instances.last_changed_scratch {
                    if let Some(sub) = self.rw.instances.sorted.submission_of(k as usize)
                        && let Some(inst) = scene.objects.instances.get(sub as usize)
                    {
                        self.rw.instances.previous_sway[sub as usize] = inst.sway;
                    }
                }
                for &i in &scene.objects.dirty_instances {
                    if let Some(inst) = scene.objects.instances.get(i as usize) {
                        self.rw.instances.previous_sway[i as usize] = inst.sway;
                    }
                }
            } else {
                self.rw.instances.previous_sway.clear();
                self.rw
                    .instances
                    .previous_sway
                    .extend(scene.objects.instances.iter().map(|i| i.sway));
            }
        }
        self.rw.instances.sway_serial = Some(revisions.update);
        self.rw.instances.sway_rev = Some(revisions.sway);
        self.rw.instances.sway_structure_rev = Some(revisions.structure);
        self.temporal.history.previous_wind = Some(crate::wind::WindSample::drawn(
            scene,
            self.temporal.history.previous_wind,
        ));
        self.temporal.history.cloud_drift =
            crate::clouds::CloudDrift::drawn(scene, self.temporal.history.cloud_drift);
        self.temporal.frame_index += 1;
        // The first frame made the scene's pipelines: keep them now, not
        // only when the renderer is dropped (a killed process never is).
        // Later saves would copy the whole cache and write it on the render
        // thread mid-play, a hitch; the drop keeps what compiled since.
        if self.temporal.frame_index == 1
            && let Some(cache) = &mut self.shared.pipeline_disk
        {
            cache.save_async();
        }
        // The full lit variants asked for so far compile from the second
        // frame on (pipeline_features.rs): a renderer dropped after one
        // frame (a test's, a capture tool's) has none running to wait for
        // (deferred.rs `Pending`), and its drop takes them off the queue.
        if self.temporal.frame_index > 1 {
            crate::deferred::release_background();
        }
        let (waited, skippable) = crate::deferred::take_waited_us();
        stats.compile_wait_us = waited.min(u64::from(u32::MAX)) as u32;
        if !scene.frame.display && self.temporal.frame_index > 1 {
            stats.script_wait_us = skippable.min(u64::from(u32::MAX)) as u32;
        }
        stats.present_wait_us =
            (self.timing.surface_wait_ms.get().max(0.0) * 1000.0).min(f64::from(u32::MAX)) as u32;
        stats.compiling_ahead = self.rw.instances.ahead && self.pipelines_compiling();
        stats.traffic = crate::traffic::take_frame();
    }
}
