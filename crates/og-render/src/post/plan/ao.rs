//! The ambient occlusion (or the screen-space GI and its denoiser in its
//! place) and the contact shadows in a separate layer of its final array.

use super::*;
use crate::graph::{GraphTarget, PassKey, PassKind};

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let has = |p| cx.has(p);
    let mut ao_reads = vec![GraphTarget::LinDepth, GraphTarget::GBuffer];
    if has(FramePass::DepthMips) {
        ao_reads.push(GraphTarget::DepthMips);
    }
    if cx.cfg.gi {
        ao_reads.push(if cx.cfg.taa {
            GraphTarget::HistoryRead
        } else {
            GraphTarget::GiRead
        });
    }
    let key = PassKey::Frame(p);
    match p {
        FramePass::DepthMips => {
            g.pass(
                key,
                PassKind::Compute,
                &[GraphTarget::LinDepth],
                &[GraphTarget::DepthMips],
            );
        }
        FramePass::Ao => {
            g.pass(key, PassKind::Raster, &ao_reads, &[GraphTarget::AoRaw]);
        }
        FramePass::AoBlur if has(FramePass::AoUpsample) => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::AoRaw,
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ],
                &[GraphTarget::AoBlur],
            );
        }
        FramePass::AoBlur => {
            g.pass(
                key,
                PassKind::Raster,
                &[
                    GraphTarget::AoRaw,
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                ],
                &[GraphTarget::Ao],
            );
        }
        FramePass::GiDenoise => {
            g.pass(
                key,
                PassKind::Compute,
                &[ao_reads[0], GraphTarget::AoRaw, GraphTarget::GBuffer],
                &[if has(FramePass::AoUpsample) {
                    GraphTarget::AoBlur
                } else {
                    GraphTarget::Ao
                }],
            );
        }
        FramePass::AoUpsample => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::AoBlur, GraphTarget::LinDepth],
                &[GraphTarget::Ao],
            );
        }
        FramePass::Contact | FramePass::ProbeLight => {
            g.pass(
                key,
                PassKind::Compute,
                &[GraphTarget::LinDepth, GraphTarget::GBuffer],
                &[GraphTarget::Ao],
            );
        }
        FramePass::WaterLight => {
            g.pass(
                key,
                PassKind::Compute,
                &[GraphTarget::LinDepth, GraphTarget::UnderDepth],
                &[GraphTarget::WaterLight],
            );
        }
        _ => unreachable!("{p:?} is not an AO pass"),
    }
}
