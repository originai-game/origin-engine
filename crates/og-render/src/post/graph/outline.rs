//! The outlines: the thin one over the object ids, and the wide one's
//! jump flood (its seed, its jumps and the stroke over the field).

use super::*;

pub(super) fn groups(cx: &BindCx, pass: FramePass) -> Option<Pair> {
    let black = &cx.passes.black;
    Some(match pass {
        FramePass::Outline => {
            cx.pair(|_| cx.fx(cx.view(cx.targets.lit), cx.view(GraphTarget::OutlineId)))
        }
        FramePass::OutlineSeed => cx.pair(|_| cx.fx(black, cx.view(GraphTarget::OutlineId))),
        // The flood's field in the depth's slot (unfilterable).
        FramePass::OutlineJump(i) => {
            let (read, _) = jfa_targets(i);
            cx.pair(|_| cx.fx_depth(black, cx.view(read), black))
        }
        FramePass::OutlineWide => cx.pair(|_| {
            cx.fx_depth(
                cx.view(GraphTarget::HdrOutline),
                cx.view(GraphTarget::OutlineJfaA),
                black,
            )
        }),
        _ => return None,
    })
}

pub(super) fn draw(pass: FramePass) -> Option<fx::Draw> {
    Some(match pass {
        FramePass::Outline => ("fs_outline", GraphTarget::HdrOutline),
        FramePass::OutlineSeed => ("fs_outline_seed", GraphTarget::OutlineJfaA),
        FramePass::OutlineJump(i) => (
            match JFA_STEPS[i as usize] {
                16 => "fs_jfa_16",
                8 => "fs_jfa_8",
                4 => "fs_jfa_4",
                2 => "fs_jfa_2",
                _ => "fs_jfa_1",
            },
            jfa_targets(i).1,
        ),
        FramePass::OutlineWide => ("fs_outline_wide", GraphTarget::HdrWide),
        _ => return None,
    })
}
