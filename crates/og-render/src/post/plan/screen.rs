//! The effects over the lit image, each reading what the one before left:
//! the depth bands and the outlines, TAA and its sharpening, the depth of
//! field, the motion blur, the screen blur, the custom passes, and the god
//! rays the tonemap adds.

use super::*;

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let cfg = cx.cfg;
    let names = &cx.names;
    let prepass = cx.prepass;
    let (aa, after_dof, lit) = (cx.aa, cx.after_dof, cx.lit);
    let sdepth = if cx.front_depth {
        "front-depth"
    } else {
        "lindepth"
    };
    let name = p.name();
    match p {
        FramePass::DepthRange(0) => g.pass(name, &["hdr", sdepth, "gbuffer"], &["depth.range0"]),
        FramePass::DepthRange(1) => g.pass(
            name,
            &["depth.range0", sdepth, "gbuffer"],
            &["depth.range1"],
        ),
        FramePass::DepthRange(2) => g.pass(
            name,
            &["depth.range1", sdepth, "gbuffer"],
            &["depth.range2"],
        ),
        FramePass::DepthBands => {
            let mut reads = vec!["hdr", sdepth, "gbuffer"];
            if cx.has(FramePass::DepthRange(2)) {
                reads.push("depth.range2");
            }
            g.pass(name, &reads, &["hdr.bands"])
        }
        FramePass::FogOfWar => {
            let mut reads = vec![names.banded];
            if prepass {
                reads.push(sdepth);
            }
            g.pass(name, &reads, &["hdr.sight"])
        }
        FramePass::Outline => g.pass(
            name,
            &[names.lit, "gbuffer", "lindepth", "outline-id"],
            &["hdr.outline"],
        ),
        FramePass::OutlineSeed => g.pass(
            name,
            &["lindepth", "gbuffer", "outline-id"],
            &["outline-jfa.a"],
        ),
        FramePass::OutlineJump(i) => {
            let (read, write) = jfa_targets(i);
            g.pass(name, &[read, "gbuffer"], &[write])
        }
        FramePass::OutlineWide => g.pass(
            name,
            &["hdr.outline", "outline-jfa.a", "gbuffer"],
            &["hdr.wide"],
        ),
        // With a prepass TAA binds its velocity and view depth.
        // The OIT revealage is its reactive mask (taa.wgsl).
        FramePass::Taa => {
            let mut reads = vec![names.main, "depth", "history-read", "history-depth-read"];
            if prepass {
                reads.extend(["gbuffer", "lindepth", "motion-depth"]);
            }
            if cfg.oit.is_some() {
                reads.push("oit.reveal");
            } else if cfg.fx_half {
                reads.push("fx.reactive");
            }
            g.pass(name, &reads, &["history-write", "history-depth-write"])
        }
        // Every effect pass binds the prepass's depth and gbuffer
        // (`fx_group`), so each declares them: a target written here may
        // not alias a texture the pass still has bound.
        FramePass::DofCoc => g.pass(name, &[aa, sdepth, "gbuffer"], &["dof.coc"]),
        FramePass::DofBlur => g.pass(name, &["dof.coc", sdepth, "gbuffer"], &["dof.blur"]),
        FramePass::DofComposite => g.pass(name, &[aa, "dof.blur", sdepth, "gbuffer"], &["hdr.dof"]),
        FramePass::MotionBlur => {
            let mut reads = vec![after_dof, "gbuffer", "lindepth"];
            if cx.front_depth {
                reads.push("front-depth");
            }
            g.pass(
                name,
                &reads,
                &["motion.x", "motion.tile", "motion.neighbor", "hdr.mb"],
            )
        }
        // The prepass's targets are bound when the frame has them
        // (`fx_group`); the screen blur alone does not ask for one.
        FramePass::ScreenBlur => {
            let after_mb = names.after_mb.unwrap_or("history-write");
            let outputs: &[&str] = if cfg.zoom_blur {
                &["zoom.0", "zoom.1", "hdr.blur"]
            } else {
                &["hdr.blur"]
            };
            if prepass {
                g.pass(name, &[after_mb, "gbuffer", "lindepth"], outputs)
            } else {
                g.pass(name, &[after_mb], outputs)
            }
        }
        FramePass::CustomPost(i) => {
            let read = match i {
                0 => names.before_custom.unwrap_or("history-write"),
                i => CUSTOM_POST_NAMES[i as usize - 1],
            };
            g.pass(
                name,
                &[read, "lindepth", "gbuffer"],
                &[CUSTOM_POST_NAMES[i as usize]],
            )
        }
        FramePass::GodRaysMask => g.pass(name, &[lit, "lindepth", "gbuffer"], &["god.mask"]),
        FramePass::GodRaysBlur => g.pass(name, &["god.mask", "lindepth", "gbuffer"], &["god.blur"]),
        FramePass::GodRaysResolve => {
            g.pass(name, &["god.blur", "lindepth", "gbuffer"], &["god.resolve"])
        }
        _ => unreachable!("{p:?} is not a screen effect"),
    };
}
