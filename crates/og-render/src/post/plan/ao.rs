//! The ambient occlusion (or the screen-space GI and its denoiser in its
//! place) and the contact shadows in a separate layer of its final array.

use super::*;
use crate::post::depth_mips::DEPTH_MIPS_TARGET;

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let has = |p| cx.has(p);
    let water = cx.cfg.water_ao && cx.front_depth;
    let depth = if water { "front-depth" } else { "lindepth" };
    let mut ao_reads = vec![depth, "gbuffer"];
    // GTAO's far taps read the chain (depth_mips.rs) in the depth's place.
    if has(FramePass::DepthMips) {
        ao_reads.push(DEPTH_MIPS_TARGET);
    }
    // The GI reads the previous frame's lit image.
    if cx.cfg.gi {
        ao_reads.push(if cx.cfg.taa {
            "history-read"
        } else {
            "gi-read"
        });
    }
    let name = p.name();
    match p {
        FramePass::DepthMips => g.pass(name, &[depth], &[DEPTH_MIPS_TARGET]),
        FramePass::Ao => g.pass(name, &ao_reads, &["ao.raw"]),
        FramePass::AoBlur if has(FramePass::AoUpsample) => {
            g.pass(name, &["ao.raw", "lindepth", "gbuffer"], &["ao.blur"])
        }
        FramePass::AoBlur => g.pass(name, &["ao.raw", "lindepth", "gbuffer"], &["ao"]),
        FramePass::GiDenoise => g.pass(
            name,
            &[ao_reads[0], "ao.raw", "gbuffer"],
            &[if has(FramePass::AoUpsample) {
                "ao.blur"
            } else {
                "ao"
            }],
        ),
        FramePass::AoUpsample => g.pass(name, &["ao.blur", "lindepth"], &["ao"]),
        FramePass::Contact => g.pass(name, &["lindepth", "gbuffer"], &["ao"]),
        _ => unreachable!("{p:?} is not an AO pass"),
    };
}
