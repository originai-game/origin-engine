//! The bloom: a prefilter of the lit image (with the 2D glow), a chain
//! of downsamples, and the upsamples that add each level back onto the
//! one above. The tonemap adds `bloom.0` (tonemap.rs).

use super::*;

struct ComputeBloom {
    prefilter: Pair,
    downs: Vec<crate::post::bloom_spd::LevelDispatch>,
    ups: Vec<crate::post::bloom_spd::LevelDispatch>,
}

pub(super) struct Bloom {
    compute: Option<ComputeBloom>,
    prefilter: Option<Pair>,
    down: Vec<wgpu::BindGroup>,
    up: Vec<wgpu::BindGroup>,
}

impl Bloom {
    pub fn bind(cx: &BindCx) -> Bloom {
        if !cx.has(FramePass::BloomPrefilter) {
            return Bloom {
                compute: None,
                prefilter: None,
                down: Vec::new(),
                up: Vec::new(),
            };
        }
        let glow = cx.view_of(FramePass::Glow, GraphTarget::Glow);
        let glare = cx.view_of(FramePass::Glare, GraphTarget::Glare);
        if let Some(spd) = cx.graph.bloom_spd() {
            let prefilter = cx.pair(|slot| {
                cx.passes.bloom_spd.bind_prefilter(
                    cx.device,
                    &cx.passes.post_buffer,
                    &cx.passes.sampler,
                    cx.source(slot),
                    cx.lum(slot),
                    glow,
                    glare,
                    spd,
                )
            });
            let downs = cx.passes.bloom_spd.bind_downs(
                cx.device,
                &cx.passes.post_buffer,
                &cx.passes.sampler,
                spd,
            );
            let ups = if cx.has(FramePass::BloomUp(0)) {
                cx.passes.bloom_spd.bind_ups(
                    cx.device,
                    &cx.passes.post_buffer,
                    &cx.passes.sampler,
                    spd,
                )
            } else {
                Vec::new()
            };
            return Bloom {
                compute: Some(ComputeBloom {
                    prefilter,
                    downs,
                    ups,
                }),
                prefilter: None,
                down: Vec::new(),
                up: Vec::new(),
            };
        }
        let black = &cx.passes.black;
        let levels = cx
            .frame
            .iter()
            .filter(|p| matches!(p, FramePass::BloomDown(_)))
            .count() as u32
            + 1;
        let level = |label: &str, i: u32| {
            cx.post_group(
                label,
                cx.view(GraphTarget::Bloom(i as u8)),
                black,
                0,
                black,
                black,
            )
        };
        Bloom {
            compute: None,
            prefilter: Some(cx.pair(|slot| {
                cx.post_group("bloom prefilter", cx.source(slot), glow, slot, black, glare)
            })),
            down: (0..levels - 1).map(|i| level("bloom down", i)).collect(),
            up: (1..levels).map(|i| level("bloom up", i)).collect(),
        }
    }

    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        cx: &PostCx,
        pass: FramePass,
    ) -> Option<u32> {
        let passes = cx.passes;
        if let Some(compute) = &self.compute {
            let spd = cx.graph.bloom_spd().expect("bloom spd realized");
            return match pass {
                FramePass::BloomPrefilter => Some(passes.bloom_spd.encode_down(
                    encoder,
                    &compute.prefilter[cx.slot],
                    &compute.downs,
                    spd,
                )),
                FramePass::BloomUp(_) => Some(passes.bloom_spd.encode_up(encoder, &compute.ups)),
                _ => None,
            };
        }
        match pass {
            FramePass::BloomPrefilter => fullscreen_pass(
                encoder,
                "bloom prefilter",
                cx.graph.view(GraphTarget::Bloom(0)),
                CLEAR,
                passes.prefilter.get(),
                &self.prefilter.as_ref().expect("bloom bound")[cx.slot],
            ),
            FramePass::BloomDown(i) => fullscreen_pass(
                encoder,
                "bloom down",
                cx.graph.view(GraphTarget::Bloom(i as u8 + 1)),
                CLEAR,
                passes.down.get(),
                &self.down[i as usize],
            ),
            FramePass::BloomUp(i) => fullscreen_pass(
                encoder,
                "bloom up",
                cx.graph.view(GraphTarget::Bloom(i as u8)),
                wgpu::LoadOp::Load,
                passes.up.get(),
                &self.up[i as usize],
            ),
            _ => return None,
        }
        Some(1)
    }
}
