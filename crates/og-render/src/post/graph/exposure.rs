//! Auto-exposure: the lit image metered into a luminance, reduced to one
//! texel, and adapted towards it over time.

use super::*;

pub(super) struct Exposure {
    hist: Option<(Pair, (u32, u32))>,
    meter: Option<(Pair, u32)>,
    reduce: Vec<wgpu::BindGroup>,
    adapt: Option<Pair>,
    glare: Option<[Pair; 2]>,
}

impl Exposure {
    pub fn bind(cx: &BindCx) -> Exposure {
        let passes = cx.passes;
        let auto = cx.has(FramePass::Meter);
        let fragment_reduce = cx.has(FramePass::Reduce(0));
        let metering = |slot| cx.stage(cx.targets.metering, slot);
        let size = if cx.targets.metering == cx.targets.last {
            cx.cfg.post
        } else {
            (cx.cfg.width, cx.cfg.height)
        };
        let source = |view: &wgpu::TextureView, label: &str| {
            cx.group(
                label,
                &passes.meter_layout,
                &[tex(view), passes.exposure_hist.params().as_entire_binding()],
            )
        };
        let hist = (auto && !fragment_reduce).then(|| {
            let out = cx.view(GraphTarget::Luminance(0));
            (
                cx.pair(|slot| passes.exposure_hist.bind(cx.device, metering(slot), out)),
                size,
            )
        });
        let meter = (auto && fragment_reduce).then(|| {
            (
                cx.pair(|slot| source(metering(slot), "meter")),
                size.0 * size.1,
            )
        });
        let reduce = if auto && fragment_reduce {
            (0..meter_levels() - 1)
                .map(|i| source(cx.view(GraphTarget::Luminance(i as u8)), "reduce"))
                .collect()
        } else {
            Vec::new()
        };
        let adapt = cx.has(FramePass::Adapt).then(|| {
            cx.pair(|slot| {
                cx.group(
                    "exposure adapt",
                    &passes.adapt_layout,
                    &[
                        tex(cx.metered()),
                        tex(&passes.exposure.views[1 - slot]),
                        passes.adapt_buffer.as_entire_binding(),
                        tex(&passes.exposure.incident.view),
                        tex(&passes.exposure.pre.view),
                        tex(&passes.exposure.outside_view),
                    ],
                )
            })
        });
        let black = &passes.black;
        let glare = cx.has(FramePass::Glare).then(|| {
            [
                cx.pair(|slot| cx.post_group("glare", cx.source(slot), black, slot, black, black)),
                cx.pair(|slot| {
                    let raw = cx.view(GraphTarget::GlareRaw);
                    cx.post_group("glare spread", raw, black, slot, black, black)
                }),
            ]
        });
        Exposure {
            hist,
            meter,
            reduce,
            adapt,
            glare,
        }
    }

    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        cx: &PostCx,
        pass: FramePass,
    ) -> Option<u32> {
        let passes = cx.passes;
        match pass {
            FramePass::Meter => {
                if let Some((groups, size)) = &self.hist {
                    return Some(
                        passes
                            .exposure_hist
                            .encode(encoder, &groups[cx.slot], *size),
                    );
                }
                let (groups, pixels) = self.meter.as_ref().expect("metering bound");
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("meter votes"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: cx.graph.view(GraphTarget::Luminance(0)),
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                if let Some(pipeline) = passes.meter.get() {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &groups[cx.slot], &[]);
                    pass.draw(0..*pixels, 0..1);
                }
            }
            FramePass::Reduce(i) => fullscreen_pass(
                encoder,
                "meter reduce",
                cx.graph.view(GraphTarget::Luminance(i as u8 + 1)),
                CLEAR,
                passes.reduce[i as usize].get(),
                &self.reduce[i as usize],
            ),
            FramePass::Adapt => fullscreen_pass(
                encoder,
                "exposure adapt",
                &passes.exposure.views[cx.slot],
                CLEAR,
                passes.adapt.get(),
                &self.adapt.as_ref().expect("adaptation bound")[cx.slot],
            ),
            FramePass::Glare | FramePass::GlareSpread => {
                let n = usize::from(pass == FramePass::GlareSpread);
                fullscreen_pass(
                    encoder,
                    &pass.name(),
                    cx.graph
                        .view([GraphTarget::GlareRaw, GraphTarget::Glare][n]),
                    CLEAR,
                    passes.glare[n].get(),
                    &self.glare.as_ref().expect("glare bound")[n][cx.slot],
                );
            }
            _ => return None,
        }
        Some(1)
    }
}
