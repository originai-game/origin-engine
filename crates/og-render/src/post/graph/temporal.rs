//! The temporal resolves: TAA into its history (FSR 3.1 in its place when
//! the frame's quality asks for it, fsr.rs), and the group SMAA T2x's
//! resolve shares with it (chain.rs).

use super::*;

impl BindCx<'_> {
    /// A temporal resolve's group: this frame's image, the one before and
    /// the mask its history is trusted less under.
    pub fn temporal(
        &self,
        label: &str,
        current: &wgpu::TextureView,
        previous: &wgpu::TextureView,
        reactive: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.group(
            label,
            &self.passes.taa_layout,
            &[
                tex(current),
                tex(previous),
                tex(self.view(GraphTarget::Depth)),
                self.sampler(),
                self.passes.taa_buffer.as_entire_binding(),
                wgpu::BindingResource::Sampler(&self.passes.nearest_sampler),
                // The prepass's velocity and view depth TAA reprojects
                // moving objects with (placeholders without a prepass:
                // `TaaUniform::still.y` 0).
                tex(self.gbuffer()),
                tex(self.depth()),
                tex(reactive),
                tex(self
                    .persistent
                    .taa_depth
                    .as_ref()
                    .map_or(&self.passes.far_depth, |(_, view)| view)),
                tex(self
                    .graph
                    .try_view(GraphTarget::MotionDepth)
                    .unwrap_or(&self.passes.far_depth)),
                tex(&self.passes.exposure.pre.view),
                // TAAU's moving tiles (black, none moving, without them).
                tex(self
                    .graph
                    .try_view(GraphTarget::TaaMoving)
                    .unwrap_or(&self.passes.black)),
            ],
        )
    }

    /// A group of TAAU's moving tiles' passes, reading `tiles` (the first
    /// pass reads none: black).
    fn taa_moving(&self, tiles: &wgpu::TextureView) -> wgpu::BindGroup {
        crate::volumetric::bind_at(
            self.device,
            "taa moving",
            &self.passes.taa_moving_layout,
            &[
                (2, tex(self.view(GraphTarget::Depth))),
                (4, self.passes.taa_buffer.as_entire_binding()),
                (
                    5,
                    wgpu::BindingResource::Sampler(&self.passes.nearest_sampler),
                ),
                (6, tex(self.gbuffer())),
                (7, tex(self.depth())),
                (12, tex(tiles)),
            ],
        )
    }
}

pub(super) struct Temporal {
    taa: Option<Pair>,
    /// TAAU's moving tiles' groups: the tiles', then the near tiles'.
    moving: Option<[wgpu::BindGroup; 2]>,
    /// The view depth's resolve's group (taa.wgsl `fs_resolve_depth`),
    /// when the frame keeps `depth.resolved`.
    depth: Option<wgpu::BindGroup>,
}

impl Temporal {
    pub fn bind(cx: &BindCx) -> Temporal {
        let history = cx.history();
        // The reactive target TAA trusts its history less under
        // (reactive.rs).
        let reactive = cx
            .graph
            .try_view(GraphTarget::Reactive)
            .filter(|_| cx.has(FramePass::Taa))
            .unwrap_or(&cx.passes.black);
        let taa = history.map(|h| {
            cx.pair(|slot| {
                cx.temporal(
                    "temporal resolve",
                    cx.view(cx.targets.main),
                    &h[1 - slot],
                    reactive,
                )
            })
        });
        let moving = cx
            .graph
            .try_view(GraphTarget::TaaMovingTiles)
            .map(|tiles| [cx.taa_moving(&cx.passes.black), cx.taa_moving(tiles)]);
        let depth = cx
            .graph
            .try_view(GraphTarget::DepthResolved)
            .and(cx.persistent.resolved_depth.as_ref())
            .map(|(_, previous)| {
                crate::volumetric::bind_at(
                    cx.device,
                    "taa depth",
                    &cx.passes.taa_depth_layout,
                    &[
                        (4, cx.passes.taa_buffer.as_entire_binding()),
                        (6, tex(cx.gbuffer())),
                        (7, tex(cx.depth())),
                        (13, tex(previous)),
                    ],
                )
            });
        Temporal { taa, moving, depth }
    }

    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        cx: &PostCx,
        pass: FramePass,
    ) -> Option<u32> {
        let passes = cx.passes;
        Some(match pass {
            FramePass::Taa => {
                let draws = if passes.fsr.active() {
                    passes.fsr.encode(encoder)
                } else {
                    match (
                        if cx.taa_blend {
                            &passes.taa
                        } else {
                            &passes.taa_fresh
                        },
                        &cx.persistent.history,
                        &self.taa,
                    ) {
                        (Some(pipeline), Some(history), Some(groups)) => {
                            // Under TAAU, the tiles near what moves on its
                            // own, which the resolve relaxes no clip round.
                            let mut draws = 1;
                            if let (true, Some(moving), Some(pipelines)) =
                                (cx.taa_blend, &self.moving, &passes.taa_moving)
                            {
                                for (k, (label, target)) in [
                                    ("taa.moving.tiles", GraphTarget::TaaMovingTiles),
                                    ("taa.moving", GraphTarget::TaaMoving),
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    fullscreen_pass(
                                        encoder,
                                        label,
                                        cx.graph.view(target),
                                        CLEAR,
                                        pipelines[k].get(),
                                        &moving[k],
                                    );
                                    draws += 1;
                                }
                            }
                            fullscreen_pass(
                                encoder,
                                "taa",
                                &history[cx.slot],
                                CLEAR,
                                pipeline.get(),
                                &groups[cx.slot],
                            );
                            draws
                        }
                        _ => 0,
                    }
                };
                // The view depth resolved beside the colour, which the
                // passes after it read, kept for the next frame's resolve.
                if let (Some(group), Some(pipeline), Some((_, previous))) = (
                    &self.depth,
                    &passes.taa_depth,
                    &cx.persistent.resolved_depth,
                ) {
                    let resolved = cx.graph.view(GraphTarget::DepthResolved);
                    // The sky's depth while its pipeline compiles.
                    let far = wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(FAR_DEPTH),
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    });
                    fullscreen_pass(encoder, "taa depth", resolved, far, pipeline.get(), group);
                    encoder.copy_texture_to_texture(
                        resolved.texture().as_image_copy(),
                        previous.texture().as_image_copy(),
                        resolved.texture().size(),
                    );
                }
                // Keep the depth of precisely the frame written into built-in
                // TAA's colour history. FSR 3.1 keeps its own dilated depth and
                // never reads `taa_depth`, so skip the Depth32Float copy under FSR.
                if !passes.fsr.active()
                    && let Some((_, previous_depth)) = cx.persistent.taa_depth.as_ref()
                {
                    let depth = cx.graph.view(GraphTarget::Depth).texture();
                    encoder.copy_texture_to_texture(
                        depth.as_image_copy(),
                        previous_depth.texture().as_image_copy(),
                        depth.size(),
                    );
                }
                draws
            }
            _ => return None,
        })
    }
}
