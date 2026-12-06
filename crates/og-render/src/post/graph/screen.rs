//! The effects over the lit image: the depth bands before TAA; after it
//! the depth of field, the motion blur and the screen blur, each reading
//! what the one before left.

use super::*;

pub(super) fn groups(cx: &BindCx, pass: FramePass) -> Option<Pair> {
    let black = &cx.passes.black;
    let targets = &cx.targets;
    Some(match pass {
        FramePass::DepthRange(0) => cx.pair(|_| cx.fx(cx.view(GraphTarget::Hdr), black)),
        FramePass::DepthRange(1) => cx.pair(|_| cx.fx(cx.view(GraphTarget::DepthRange(0)), black)),
        FramePass::DepthRange(2) => cx.pair(|_| cx.fx(cx.view(GraphTarget::DepthRange(1)), black)),
        FramePass::DepthBands => cx.pair(|_| {
            let range = if cx.has(FramePass::DepthRange(2)) {
                cx.view(GraphTarget::DepthRange(2))
            } else {
                black
            };
            cx.fx(cx.view(GraphTarget::Hdr), range)
        }),
        FramePass::FogOfWar => cx.pair(|_| cx.fx(cx.view(targets.banded), &cx.passes.sight.view)),
        FramePass::DofCoc => cx.pair(|slot| {
            cx.fx_after_depth(
                cx.stage(targets.aa, slot),
                cx.after_depth(),
                &cx.passes.far_depth,
                black,
            )
        }),
        FramePass::DofBlur => cx.pair(|_| {
            cx.fx_after_depth(
                cx.view(GraphTarget::DofCoc),
                cx.after_depth(),
                &cx.passes.far_depth,
                black,
            )
        }),
        FramePass::DofFill => cx.pair(|_| {
            cx.fx_after_depth(
                cx.view(GraphTarget::DofGather),
                cx.after_depth(),
                &cx.passes.far_depth,
                cx.view(GraphTarget::DofCoc),
            )
        }),
        FramePass::DofComposite => cx.pair(|slot| {
            cx.fx_after_depth(
                cx.stage(targets.aa, slot),
                cx.after_depth(),
                &cx.passes.far_depth,
                cx.view(GraphTarget::DofBlur),
            )
        }),
        FramePass::ScreenBlur => {
            cx.pair(|slot| cx.fx_after(cx.stage(targets.after_mb, slot), black))
        }
        _ => return None,
    })
}

pub(super) fn draw(pass: FramePass) -> Option<fx::Draw> {
    Some(match pass {
        FramePass::DepthBands => ("fs_depth_bands", GraphTarget::HdrBands),
        FramePass::DepthRange(0) => ("fs_depth_range", GraphTarget::DepthRange(0)),
        FramePass::DepthRange(1) => ("fs_depth_range_reduce", GraphTarget::DepthRange(1)),
        FramePass::DepthRange(2) => ("fs_depth_range_reduce", GraphTarget::DepthRange(2)),
        FramePass::FogOfWar => ("fs_sight", GraphTarget::HdrSight),
        FramePass::DofCoc => ("fs_dof_coc", GraphTarget::DofCoc),
        FramePass::DofBlur => ("fs_dof_blur", GraphTarget::DofGather),
        FramePass::DofFill => ("fs_dof_fill", GraphTarget::DofBlur),
        FramePass::DofComposite => ("fs_dof_composite", GraphTarget::HdrDof),
        FramePass::ScreenBlur => ("fs_screen_blur", GraphTarget::HdrBlur),
        _ => return None,
    })
}
