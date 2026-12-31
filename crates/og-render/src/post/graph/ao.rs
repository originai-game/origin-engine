//! The ambient occlusion's passes, and in their place the screen-space
//! GI's (ssgi.rs; its denoiser, `gi_denoise.rs`, is a compute pass of its
//! own) or GTAO with its bent normals: the trace, its blur and at half
//! resolution its upsample.

use super::*;

pub(super) fn groups(cx: &BindCx, pass: FramePass) -> Option<Pair> {
    let black = &cx.passes.black;
    Some(match pass {
        // The AO reads the depth with the water's surfaces in it when there is one.
        // The GI reads the lit image the previous frame left: the
        // TAA history it wrote, or the main pass's copy.
        // Full-res depth stays in `tex_depth` (level 0); `depth_mips` holds
        // half..sixteenth levels at binding 8 (`tex_depth_mips`).
        FramePass::Ao => {
            let d_mips = cx
                .graph
                .depth_mips()
                .map_or(&cx.passes.far_depth, depth_mips::DepthMips::view);
            let previous = |slot: usize| match (
                cx.cfg.gi,
                cx.graph.color_mips(),
                cx.history(),
                &cx.persistent.gi,
            ) {
                (false, ..) => black,
                (true, Some(cm), ..) => cm.view(),
                (true, None, Some(h), _) => &h[1 - slot],
                (true, None, None, Some((_, g))) => &g[1 - slot],
                (true, None, None, None) => black,
            };
            cx.pair(|slot| cx.fx_ao(previous(slot), cx.depth(), d_mips, black))
        }
        FramePass::AoBlur => cx.pair(|_| cx.fx(black, cx.view(GraphTarget::AoRaw))),
        FramePass::AoUpsample => cx.pair(|_| cx.fx(black, cx.view(GraphTarget::AoBlur))),
        _ => return None,
    })
}

pub(super) fn draw(cx: &PostCx, pass: FramePass) -> Option<fx::Draw> {
    // Screen-space GI in the AO passes' place (ssgi.rs).
    let gi = cx.graph.cfg.is_some_and(|c| c.gi);
    // GTAO with its bent normals: four channels blurred as the GI's.
    let bent = cx.graph.cfg.is_some_and(|c| c.bent);
    let half = cx.graph.try_view(GraphTarget::AoBlur).is_some();
    select(pass, gi, bent, half, cx.gtao)
}

fn select(pass: FramePass, gi: bool, bent: bool, half: bool, gtao: bool) -> Option<fx::Draw> {
    let ao = GraphTarget::AoLayer(0);
    Some(match pass {
        FramePass::Ao if gi => ("fs_ssgi", GraphTarget::AoRaw),
        FramePass::Ao if bent => ("fs_gtao_bent", GraphTarget::AoRaw),
        FramePass::Ao => (if gtao { "fs_gtao" } else { "fs_ssao" }, GraphTarget::AoRaw),
        FramePass::AoBlur if bent => ("fs_gi_blur", if half { GraphTarget::AoBlur } else { ao }),
        // Half resolution: the blur's depth is at twice its texel, which
        // gathers do not read.
        FramePass::AoBlur if half => ("fs_ao_blur", GraphTarget::AoBlur),
        FramePass::AoBlur => (AO_BLUR_GATHER, ao),
        FramePass::AoUpsample if gi || bent => ("fs_gi_upsample", ao),
        FramePass::AoUpsample => ("fs_ao_upsample", ao),
        _ => return None,
    })
}

impl PostPasses {
    /// Asks for the pipelines of these passes together and answers whether
    /// all are made, without waiting.
    pub(crate) fn ao_ahead(
        &self,
        resolution: crate::AoResolution,
        gi: bool,
        bent: bool,
        gtao: bool,
    ) -> bool {
        let half = resolution == crate::AoResolution::Half;
        [
            (FramePass::Ao, true),
            (FramePass::AoBlur, !gi),
            (FramePass::AoUpsample, half),
        ]
        .into_iter()
        .filter(|&(_, drawn)| drawn)
        .fold(true, |made, (pass, _)| {
            let (entry, _) = select(pass, gi, bent, half, gtao).unwrap();
            self.fx[entry].ahead() & made
        })
    }
}
