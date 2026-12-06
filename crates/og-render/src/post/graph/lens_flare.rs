//! The lens flare's passes (`flare.rs`): the sun's visibility from the
//! lit frame, the flare from the bloom, and its two blurs. The tonemap
//! adds the result.

use super::*;

pub(super) struct LensFlare {
    groups: HashMap<FramePass, Pair>,
}

impl LensFlare {
    pub fn bind(cx: &BindCx) -> LensFlare {
        let black = &cx.passes.black;
        // (source, view depth, exposure, visibility) per slot,
        // placeholders where a pass reads none.
        let group = |src: &wgpu::TextureView, vis: &wgpu::TextureView, slot: usize| {
            cx.group(
                "lens flare",
                &cx.passes.flare.layout,
                &[
                    cx.passes.flare.buffer.as_entire_binding(),
                    cx.sampler(),
                    tex(src),
                    tex(cx.depth()),
                    tex(cx.lum(slot)),
                    tex(vis),
                ],
            )
        };
        let mut groups = HashMap::new();
        // The occlusion pass writes the visibility the others read, from
        // the lit frame (the sun's disc as the sky drew it, under clouds).
        if cx.has(FramePass::FlareOcclusion) {
            groups.insert(
                FramePass::FlareOcclusion,
                cx.pair(|slot| group(cx.source(slot), black, slot)),
            );
        }
        let flare_src = cx
            .graph
            .bloom_spd()
            .map(bloom_spd::BloomSpd::prefilter_view);
        for (p, src) in [
            (FramePass::Flare, GraphTarget::Bloom(0)),
            (FramePass::FlareBlurX, GraphTarget::FlareRaw),
            (FramePass::FlareBlurY, GraphTarget::FlareX),
        ] {
            if cx.has(p) {
                let src = if p == FramePass::Flare {
                    flare_src.unwrap_or_else(|| cx.view(src))
                } else {
                    cx.view(src)
                };
                let vis = cx.graph.try_view(GraphTarget::FlareVis).unwrap_or(black);
                groups.insert(p, cx.pair(|slot| group(src, vis, slot)));
            }
        }
        LensFlare { groups }
    }

    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        cx: &PostCx,
        pass: FramePass,
    ) -> Option<u32> {
        let flare = &cx.passes.flare;
        let (pipeline, target) = match pass {
            FramePass::FlareOcclusion => (&flare.occlusion, GraphTarget::FlareVis),
            FramePass::Flare => (&flare.flare, GraphTarget::FlareRaw),
            FramePass::FlareBlurX => (&flare.blur_x, GraphTarget::FlareX),
            FramePass::FlareBlurY => (&flare.blur_y, GraphTarget::Flare),
            _ => return None,
        };
        fullscreen_pass(
            encoder,
            &pass.name(),
            cx.graph.view(target),
            CLEAR,
            pipeline.get(),
            &self.groups[&pass][cx.slot],
        );
        Some(1)
    }
}
