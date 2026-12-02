//! The effects over the lit image: the depth bands before TAA; after it
//! the depth of field, the motion blur and the screen blur, each reading
//! what the one before left; and the god rays' mask and blur, which the
//! tonemap adds.

use super::*;

pub(super) fn groups(cx: &BindCx, pass: FramePass) -> Option<Pair> {
    let black = &cx.passes.black;
    let names = &cx.names;
    Some(match pass {
        FramePass::DepthRange(0) => cx.pair(|_| cx.fx_surface(cx.view("hdr"), black)),
        FramePass::DepthRange(1) => cx.pair(|_| cx.fx_surface(cx.view("depth.range0"), black)),
        FramePass::DepthRange(2) => cx.pair(|_| cx.fx_surface(cx.view("depth.range1"), black)),
        FramePass::DepthBands => cx.pair(|_| {
            let range = if cx.has(FramePass::DepthRange(2)) {
                cx.view("depth.range2")
            } else {
                black
            };
            cx.fx_surface(cx.view("hdr"), range)
        }),
        FramePass::FogOfWar => {
            cx.pair(|_| cx.fx_surface(cx.view(names.banded), &cx.passes.sight.view))
        }
        FramePass::DofCoc => cx.pair(|slot| {
            cx.fx_after_depth(
                cx.stage(names.aa, slot),
                cx.after_depth(),
                &cx.passes.far_depth,
                black,
            )
        }),
        FramePass::DofBlur => cx.pair(|_| {
            cx.fx_after_depth(
                cx.view("dof.coc"),
                cx.after_depth(),
                &cx.passes.far_depth,
                black,
            )
        }),
        FramePass::DofFill => cx.pair(|_| {
            cx.fx_after_depth(
                cx.view("dof.gather"),
                cx.after_depth(),
                &cx.passes.far_depth,
                cx.view("dof.coc"),
            )
        }),
        FramePass::DofComposite => cx.pair(|slot| {
            cx.fx_after_depth(
                cx.stage(names.aa, slot),
                cx.after_depth(),
                &cx.passes.far_depth,
                cx.view("dof.blur"),
            )
        }),
        FramePass::ScreenBlur => cx.pair(|slot| cx.fx_after(cx.stage(names.after_mb, slot), black)),
        FramePass::GodRaysMask => cx.pair(|slot| cx.fx_after(cx.source(slot), black)),
        FramePass::GodRaysBlur => cx.pair(|_| cx.fx_after(black, cx.view("god.mask"))),
        FramePass::GodRaysResolve => cx.pair(|_| cx.fx_after(black, cx.view("god.blur"))),
        _ => return None,
    })
}

pub(super) fn draw(pass: FramePass) -> Option<fx::Draw> {
    Some(match pass {
        FramePass::DepthBands => ("fs_depth_bands", "hdr.bands"),
        FramePass::DepthRange(0) => ("fs_depth_range", "depth.range0"),
        FramePass::DepthRange(1) => ("fs_depth_range_reduce", "depth.range1"),
        FramePass::DepthRange(2) => ("fs_depth_range_reduce", "depth.range2"),
        FramePass::FogOfWar => ("fs_sight", "hdr.sight"),
        FramePass::DofCoc => ("fs_dof_coc", "dof.coc"),
        FramePass::DofBlur => ("fs_dof_blur", "dof.gather"),
        FramePass::DofFill => ("fs_dof_fill", "dof.blur"),
        FramePass::DofComposite => ("fs_dof_composite", "hdr.dof"),
        FramePass::ScreenBlur => ("fs_screen_blur", "hdr.blur"),
        FramePass::GodRaysMask => ("fs_godrays_mask", "god.mask"),
        FramePass::GodRaysBlur => ("fs_godrays_blur", "god.blur"),
        FramePass::GodRaysResolve => ("fs_godrays_resolve", "god.resolve"),
        _ => return None,
    })
}
