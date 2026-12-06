//! Motion's separable TileMax, NeighborMax and reconstruction. All draws
//! belong to the one motion-blur timed pass, including their GPU cost.

use super::*;

pub(super) struct Motion {
    groups: [Pair; 4],
}

impl Motion {
    pub fn bind(cx: &BindCx) -> Option<Self> {
        let surface = cx.after_depth();
        cx.has(FramePass::MotionBlur).then(|| Self {
            groups: [
                cx.pair(|_| {
                    cx.fx_after_depth(
                        &cx.passes.black,
                        surface,
                        &cx.passes.far_depth,
                        &cx.passes.black,
                    )
                }),
                cx.pair(|_| {
                    cx.fx_after_depth(
                        cx.view(GraphTarget::MotionX),
                        surface,
                        &cx.passes.far_depth,
                        &cx.passes.black,
                    )
                }),
                cx.pair(|_| {
                    cx.fx_after_depth(
                        cx.view(GraphTarget::MotionTile),
                        surface,
                        &cx.passes.far_depth,
                        &cx.passes.black,
                    )
                }),
                cx.pair(|slot| {
                    cx.fx_after_depth(
                        cx.stage(cx.targets.after_dof, slot),
                        surface,
                        &cx.passes.far_depth,
                        cx.view(GraphTarget::MotionNeighbor),
                    )
                }),
            ],
        })
    }

    pub fn encode(&self, encoder: &mut crate::Encoder, cx: &PostCx) -> u32 {
        for ((entry, target), groups) in [
            ("fs_motion_tile_x", GraphTarget::MotionX),
            ("fs_motion_tile_y", GraphTarget::MotionTile),
            ("fs_motion_neighbor", GraphTarget::MotionNeighbor),
            ("fs_motion_blur", GraphTarget::HdrMb),
        ]
        .into_iter()
        .zip(&self.groups)
        {
            fullscreen_pass(
                encoder,
                entry,
                cx.graph.view(target),
                CLEAR,
                cx.passes.fx[entry].get(),
                &groups[cx.slot],
            );
        }
        4
    }
}
