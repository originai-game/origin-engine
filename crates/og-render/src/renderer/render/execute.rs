//! The graph's executor: each pass of the compiled graph in order, its
//! capabilities checked against the device (`Encoder::expect`), encoded
//! from its plan (pass.rs) or by the post chain, and timed (schedule.rs
//! `Timed`). The compute nodes the graph begins with are encoded first,
//! before the frame's draws are bound (`execute_pre_graph`); the rest in
//! one run (`execute_graph`), the passes over the finished frame last.

use super::*;

/// What the graph's passes are encoded with beyond their plans.
pub(super) struct GraphRun<'a, 'f> {
    pub ctx: &'a DrawCtx<'f>,
    pub plans: &'a FramePlans<'f>,
    pub encoder: &'a mut Encoder,
    pub stats: &'a mut FrameStats,
    pub frame_bind_group: &'f wgpu::BindGroup,
    pub scene_depth: &'f wgpu::TextureView,
    pub sky_group: &'f wgpu::BindGroup,
    pub slot: usize,
    /// FSR takes TAA's place (its passes need compute).
    pub fsr: bool,
    /// The frame goes through the glass source.
    pub routed: bool,
    pub output: &'a wgpu::TextureView,
    pub gtao: bool,
    pub pass_ms: &'a mut Vec<PassTiming>,
    pub pass_queries: &'a mut Vec<(String, std::ops::Range<u32>)>,
}

impl Renderer {
    /// With every pass waiting for the one before it
    /// ([`Renderer::set_gpu_serial`]), what was encoded so far runs to its
    /// end before the next pass is encoded.
    pub(super) fn serial_cut(&self, encoder: &mut Encoder) {
        #[cfg(not(feature = "publish"))]
        if super::settings::gpu_serial(self.temporal.frame_index) {
            encoder.cut(&self.device, &self.queue);
        }
        #[cfg(feature = "publish")]
        let _ = encoder;
    }

    /// Encodes the compute nodes the graph begins with (pre_graph.rs), in
    /// its order, each where the device has its needs and checked against
    /// them as it encodes, and against the device alone again after it.
    /// One that names none of the queries it wrote has them under its own
    /// name, so its GPU time is not left out of the frame's.
    pub(super) fn execute_pre_graph(
        &mut self,
        encoder: &mut Encoder,
        inputs: &PreGraphInputs<'_>,
        pass_queries: &mut Vec<(String, std::ops::Range<u32>)>,
    ) {
        let caps = self.info.caps;
        debug_assert!(
            self.graph
                .order()
                .iter()
                .skip_while(|p| p.pre_graph())
                .all(|p| !p.pre_graph()),
            "pre-graph passes must form a contiguous prefix"
        );
        let pre: Vec<FramePass> = self
            .graph
            .order()
            .iter()
            .copied()
            .take_while(|p| p.pre_graph())
            .collect();
        for pass in pre {
            self.serial_cut(encoder);
            encoder.expect(caps, pass.needs());
            let q0 = encoder.used();
            let named = self.encode_pre_graph_pass(pass, encoder, inputs);
            if named.is_empty() && encoder.used() > q0 {
                pass_queries.push((pass.name(), q0..encoder.used()));
            }
            pass_queries.extend(named);
            encoder.expect(caps, caps);
        }
    }

    /// Encodes the graph's passes after its compute nodes, in their order.
    pub(super) fn execute_graph(
        &self,
        GraphRun {
            ctx,
            plans,
            encoder,
            stats,
            frame_bind_group,
            scene_depth,
            sky_group,
            slot,
            fsr,
            routed,
            output,
            gtao,
            pass_ms,
            pass_queries,
        }: GraphRun<'_, '_>,
    ) {
        let clock = self.timing.clock;
        let caps = self.info.caps;
        // The light on visible surfaces (auto exposure's incident meter, through
        // the frame group the lit passes read), then the frame's
        // pre-exposure from it and the exposure the frame before left,
        // before any pass that writes or reads the HDR target: into the
        // main camera's frame uniform, its mirrors', its lines' and the
        // post effects' (frame.wgsl `exposed`).
        let frame_row = std::mem::offset_of!(crate::frame::FrameUniform, exposure) as u64;
        let fx_row = std::mem::offset_of!(post::FxPostUniform, exposure) as u64;
        let prepare_exposure = |encoder: &mut Encoder| {
            if let Some(roof) = self.air_roof(ctx.scene) {
                roof.encode(encoder, frame_bind_group, [(&self.lights.frame_buffer, 0)]);
                roof.keep(encoder, &self.post.exposure.outside);
            }
            if matches!(
                ctx.scene.frame.camera.exposure,
                crate::Exposure::Auto { .. }
            ) {
                self.post.exposure.incident.encode(
                    &self.device,
                    &self.shared.frame_layout,
                    encoder,
                    frame_bind_group,
                    [
                        scene_depth,
                        self.graph
                            .try_view(GraphTarget::GBuffer)
                            .unwrap_or(&self.post.white),
                    ],
                    false,
                );
            }
            self.post.exposure.pre.encode(
                encoder,
                slot,
                std::iter::once(&self.lights.frame_buffer)
                    .chain(&self.reflections.reflection_buffer)
                    .map(|b| (b, frame_row))
                    .chain([
                        self.lines.scene_exposure(),
                        (&self.post.fx_buffer, fx_row),
                        (&self.post.fx_after_buffer, fx_row),
                        self.ssr.exposure_row(),
                        self.post.fsr.exposure_row(),
                    ]),
            );
        };
        // Without a prepass, the incident meter still reads GI probes, shadows, and
        // the live sky; run exposure prep after those passes update (and after
        // `GiProbes::record` clears restarted probe buffers on `render_capture`).
        let exposure_after = exposure_anchor(self.graph.order());
        let mut exposure_prepared = exposure_after.is_none();
        self.post
            .exposure
            .pre
            .encode_weight(encoder, &self.lights.frame_buffer, frame_row);
        if exposure_prepared {
            prepare_exposure(encoder);
        }
        // The passes over the finished frame are drawn again each frame:
        // they may skip a draw whose pipeline is not ready (deferred.rs).
        let mut tail = None;
        #[cfg(not(target_arch = "wasm32"))]
        let mut split_at = 0;
        for &pass in self.graph.order() {
            let timed = pass.timed();
            // Separate the cascades, far shadow, prepass and main when
            // enough draws precede them to pay for another driver buffer.
            #[cfg(not(target_arch = "wasm32"))]
            if matches!(
                pass,
                FramePass::FarShadow | FramePass::Prepass | FramePass::Main
            ) && stats.draw_calls - split_at >= 96
                && !super::settings::gpu_serial(self.temporal.frame_index)
                && og_lanes::threads() > 1
            {
                encoder.split(&self.device);
                split_at = stats.draw_calls;
            }
            if timed != Timed::OwnQueries {
                self.serial_cut(encoder);
            }
            match timed {
                // Encoded before the frame's draws (`execute_pre_graph`).
                Timed::OwnQueries => continue,
                // What the pass needs here: its kind's, and what this
                // frame's instance of it adds (schedule.rs).
                Timed::Always => encoder.expect(
                    caps,
                    pass.needs()
                        | plans.needs(pass)
                        | match pass {
                            FramePass::Taa if fsr => Caps::COMPUTE,
                            FramePass::LensRain => Caps::COMPUTE,
                            FramePass::Meter if caps.contains(Caps::COMPUTE) => Caps::COMPUTE,
                            // One draw writes the clouds' colour and depth where
                            // the device has the targets for it (clouds.rs).
                            FramePass::Clouds | FramePass::Reflection(_)
                                if caps.contains(Caps::MRT) =>
                            {
                                Caps::MRT
                            }
                            FramePass::BloomPrefilter | FramePass::BloomUp(_)
                                if self.graph.bloom_spd().is_some() =>
                            {
                                Caps::COMPUTE
                            }
                            _ => Caps::NONE,
                        },
                ),
                // Over the finished frame: what the device has (the glass
                // source's copies), checked against the device alone.
                Timed::WhenDrawn => {
                    encoder.expect(caps, caps);
                    tail.get_or_insert_with(crate::deferred::Skipping::open);
                }
            }
            let t0 = clock.map(|c| c());
            let q0 = encoder.used();
            let draws = stats.draw_calls;
            // The shadow layers too: the static cache forgets its layers
            // after a frame that skipped a draw (submit_frame.rs), so a
            // caster skipped is drawn again.
            let shadow = matches!(
                pass,
                FramePass::Cascade(_)
                    | FramePass::FarShadow
                    | FramePass::LocalFace(_)
                    | FramePass::Shelter
                    | FramePass::Lee
            );
            // Both scripted warm-up and first presentation retry incomplete
            // secondary cameras in bind_and_encode. Don't synchronously compile
            // the entire scene on the GPU process just to fill a probe.
            let preparing = (ctx.scene.frame.prepare_scripted || self.awaiting_display)
                && matches!(pass, FramePass::Probes | FramePass::View(_));
            let _skipping =
                (pass.redrawn() || shadow || preparing).then(crate::deferred::Skipping::open);
            match pass {
                _ if plans.encode(
                    pass,
                    &mut EncodeCx {
                        ctx,
                        encoder,
                        stats,
                        frame_bind_group,
                        scene_depth,
                        sky_group,
                        slot,
                    },
                ) => {}
                post_pass => {
                    let post_output = match (&self.glass_targets, routed) {
                        (Some(g), true) => &g.source_view,
                        _ => output,
                    };
                    stats.draw_calls += self.graph.encode_post(
                        encoder,
                        &self.post,
                        &self.temporal.persistent,
                        post_pass,
                        slot,
                        post_output,
                        gtao,
                        self.temporal.history.taa_history.is_some(),
                    );
                }
            }
            if exposure_after == Some(pass) {
                prepare_exposure(encoder);
                exposure_prepared = true;
            }
            // Without a prepass the dome predicts the HDR storage scale.
            // Meter the visible surfaces for display once main has drawn them.
            if pass == FramePass::Main
                && !self.graph.order().contains(&FramePass::Prepass)
                && self.graph.order().contains(&FramePass::Meter)
            {
                self.post.exposure.incident.encode(
                    &self.device,
                    &self.shared.frame_layout,
                    encoder,
                    frame_bind_group,
                    [self.graph.view(GraphTarget::Depth), &self.post.white],
                    true,
                );
            }
            // A pass over the finished frame is listed in a frame where it
            // drew, so the UI's budget reads it from
            // `gpuPasses`.
            if timed == Timed::WhenDrawn && stats.draw_calls == draws {
                continue;
            }
            if let (Some(c), Some(t0)) = (clock, t0) {
                pass_ms.push(PassTiming {
                    name: pass.name(),
                    start: t0,
                    ms: (c() - t0).max(0.0),
                });
            }
            if encoder.timed() {
                let parts = encoder.take_parts();
                pass_queries.extend(crate::timing::split_queries(
                    pass.name(),
                    q0..encoder.used(),
                    &parts,
                ));
            }
        }
        debug_assert!(
            exposure_prepared,
            "exposure_anchor must run during execute_graph"
        );
    }
}

/// The pass after which `prepare_exposure` runs: `Prepass` when present,
/// otherwise the last pre-main lighting/shadow/sky/GI pass so the incident
/// meter reads the current frame's updated (or restarted) probes and shadows.
fn exposure_anchor(order: &[FramePass]) -> Option<FramePass> {
    if order.contains(&FramePass::Prepass) {
        return Some(FramePass::Prepass);
    }
    order.iter().copied().rfind(|p| {
        p.timed() != Timed::OwnQueries
            && matches!(
                p,
                FramePass::LiveSky
                    | FramePass::Cascade(_)
                    | FramePass::FarShadow
                    | FramePass::GiProbes
                    | FramePass::Shelter
                    | FramePass::Lee
                    | FramePass::GroundHeights
                    | FramePass::LocalFace(_)
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_anchor_prefers_prepass_when_present() {
        let order = [
            FramePass::Cascade(0),
            FramePass::GiProbes,
            FramePass::Prepass,
            FramePass::Main,
            FramePass::Tonemap,
        ];
        assert_eq!(exposure_anchor(&order), Some(FramePass::Prepass));
    }

    #[test]
    fn exposure_anchor_waits_for_pre_main_lighting_without_prepass() {
        let order = [
            FramePass::CullCounts,
            FramePass::Cascade(0),
            FramePass::GiProbes,
            FramePass::Main,
            FramePass::Tonemap,
        ];
        assert_eq!(exposure_anchor(&order), Some(FramePass::GiProbes));

        let with_local = [
            FramePass::LiveSky,
            FramePass::Cascade(0),
            FramePass::GiProbes,
            FramePass::LocalFace(1),
            FramePass::Main,
        ];
        assert_eq!(exposure_anchor(&with_local), Some(FramePass::LocalFace(1)));
    }

    #[test]
    fn exposure_anchor_none_without_prepass_or_pre_main_lighting() {
        assert_eq!(
            exposure_anchor(&[FramePass::Main, FramePass::Tonemap]),
            None
        );
        assert_eq!(
            exposure_anchor(&[FramePass::CullCounts, FramePass::Main]),
            None
        );
    }
}
