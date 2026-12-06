//! The effects over the lit image: depth bands, outlines, TAA, depth of field,
//! motion blur, screen blur and custom post passes.

use super::*;
use crate::graph::{GraphTarget, PassKey, PassKind};

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let cfg = cx.cfg;
    let targets = &cx.targets;
    let prepass = cx.prepass;
    let (aa, after_dof) = (cx.aa, cx.after_dof);
    let after = |reads: &[GraphTarget]| {
        let mut reads = reads.to_vec();
        if cx.resolved_depth() {
            reads.push(GraphTarget::DepthResolved);
        }
        reads
    };
    let key = PassKey::Frame(p);
    match p {
        FramePass::DepthRange(0) => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::Hdr,
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ],
                &[GraphTarget::DepthRange(0)],
            );
        }
        FramePass::DepthRange(1) => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::DepthRange(0),
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ],
                &[GraphTarget::DepthRange(1)],
            );
        }
        FramePass::DepthRange(2) => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::DepthRange(1),
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ],
                &[GraphTarget::DepthRange(2)],
            );
        }
        FramePass::DepthBands => {
            let mut reads = vec![
                GraphTarget::Hdr,
                GraphTarget::LinDepth,
                GraphTarget::GBuffer,
            ];
            if cx.has(FramePass::DepthRange(2)) {
                reads.push(GraphTarget::DepthRange(2));
            }
            g.pass(key, PassKind::Raster, &reads, &[GraphTarget::HdrBands]);
        }
        FramePass::FogOfWar => {
            let mut reads = vec![targets.banded];
            if prepass {
                reads.push(GraphTarget::LinDepth);
            }
            g.pass(key, PassKind::Raster, &reads, &[GraphTarget::HdrSight]);
        }
        FramePass::Outline => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    targets.lit,
                    GraphTarget::GBuffer,
                    GraphTarget::LinDepth,
                    GraphTarget::OutlineId,
                ],
                &[GraphTarget::HdrOutline],
            );
        }
        FramePass::OutlineSeed => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                    GraphTarget::OutlineId,
                ],
                &[GraphTarget::OutlineJfaA],
            );
        }
        FramePass::OutlineJump(i) => {
            let (read, write) = jfa_targets(i);
            g.pass(
                key,
                PassKind::Raster,
                &[read, GraphTarget::GBuffer],
                &[write],
            );
        }
        FramePass::OutlineWide => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::HdrOutline,
                    GraphTarget::OutlineJfaA,
                    GraphTarget::GBuffer,
                ],
                &[GraphTarget::HdrWide],
            );
        }
        FramePass::Taa => {
            let mut reads = vec![
                targets.main,
                GraphTarget::Depth,
                GraphTarget::HistoryRead,
                GraphTarget::HistoryDepthRead,
                GraphTarget::Reactive,
            ];
            if prepass {
                reads.extend([
                    GraphTarget::GBuffer,
                    GraphTarget::LinDepth,
                    GraphTarget::MotionDepth,
                ]);
            }
            let mut writes = vec![GraphTarget::HistoryWrite, GraphTarget::HistoryDepthWrite];
            if cx.resolved_depth() {
                writes.push(GraphTarget::DepthResolved);
            }
            if cx.taau_moving() {
                writes.extend([GraphTarget::TaaMovingTiles, GraphTarget::TaaMoving]);
            }
            g.pass(key, PassKind::Raster, &reads, &writes);
        }
        FramePass::DofCoc => {
            g.pass(
                key,
                PassKind::Raster,
                &after(&[aa, GraphTarget::LinDepth, GraphTarget::GBuffer]),
                &[GraphTarget::DofCoc],
            );
        }
        FramePass::DofBlur => {
            g.pass(
                key,
                PassKind::Raster,
                &after(&[
                    GraphTarget::DofCoc,
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ]),
                &[GraphTarget::DofGather],
            );
        }
        FramePass::DofFill => {
            g.pass(
                key,
                PassKind::Raster,
                &after(&[
                    GraphTarget::DofGather,
                    GraphTarget::DofCoc,
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ]),
                &[GraphTarget::DofBlur],
            );
        }
        FramePass::DofComposite => {
            g.pass(
                key,
                PassKind::Raster,
                &after(&[
                    aa,
                    GraphTarget::DofBlur,
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ]),
                &[GraphTarget::HdrDof],
            );
        }
        FramePass::MotionBlur => {
            let reads = after(&[after_dof, GraphTarget::GBuffer, GraphTarget::LinDepth]);
            g.pass(
                key,
                PassKind::Raster,
                &reads,
                &[
                    GraphTarget::MotionX,
                    GraphTarget::MotionTile,
                    GraphTarget::MotionNeighbor,
                    GraphTarget::HdrMb,
                ],
            );
        }
        FramePass::ScreenBlur => {
            let after_mb = targets.after_mb.unwrap_or(GraphTarget::HistoryWrite);
            let outputs: &[GraphTarget] = if cfg.zoom_blur {
                &[
                    GraphTarget::Zoom(0),
                    GraphTarget::Zoom(1),
                    GraphTarget::HdrBlur,
                ]
            } else {
                &[GraphTarget::HdrBlur]
            };
            if prepass {
                g.pass(
                    key,
                    PassKind::Raster,
                    &after(&[after_mb, GraphTarget::GBuffer, GraphTarget::LinDepth]),
                    outputs,
                );
            } else {
                g.pass(key, PassKind::Raster, &[after_mb], outputs);
            }
        }
        FramePass::CustomPost(i) => {
            let read = match i {
                0 => targets.before_custom.unwrap_or(GraphTarget::HistoryWrite),
                i => GraphTarget::CustomPost((i - 1) as u8),
            };
            g.pass(
                key,
                PassKind::Raster,
                &[read, GraphTarget::LinDepth, GraphTarget::GBuffer],
                &[GraphTarget::CustomPost(i as u8)],
            );
        }
        _ => unreachable!("{p:?} is not a screen effect"),
    }
}
