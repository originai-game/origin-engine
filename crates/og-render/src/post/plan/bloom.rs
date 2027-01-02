//! The bloom pyramid and the lens flare that reads its first level.

use super::*;
use crate::graph::{GraphTarget, PassKey, PassKind};

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let has = |p| cx.has(p);
    let (lit, lum) = (cx.lit, cx.lum);
    let (auto, prepass) = (cx.auto, cx.prepass);
    let compute = cx.cfg.compute_bloom;
    let key = PassKey::Frame(p);
    match p {
        FramePass::BloomPrefilter => {
            let mut reads = vec![lit];
            if auto {
                reads.push(lum);
            }
            if has(FramePass::Glare) {
                reads.push(GraphTarget::Glare);
            }
            if has(FramePass::Glow) {
                reads.push(GraphTarget::Glow);
            }
            let (kind, out) = if compute {
                (PassKind::Compute, GraphTarget::BloomDown)
            } else {
                (PassKind::Raster, GraphTarget::Bloom(0))
            };
            g.pass(key, kind, &reads, &[out]);
        }
        FramePass::BloomDown(i) => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Bloom(i as u8)],
                &[GraphTarget::Bloom(i as u8 + 1)],
            );
        }
        FramePass::BloomUp(_) if compute => {
            g.pass(
                key,
                PassKind::Compute,
                &[GraphTarget::BloomDown],
                &[GraphTarget::BloomUp],
            );
        }
        FramePass::BloomUp(i) => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Bloom(i as u8 + 1)],
                &[GraphTarget::Bloom(i as u8)],
            );
        }
        FramePass::FlareOcclusion => {
            g.pass(
                key,
                PassKind::Raster,
                &[lit, GraphTarget::LinDepth],
                &[GraphTarget::FlareVis],
            );
        }
        FramePass::Flare => {
            let mut reads = vec![if compute {
                GraphTarget::BloomDown
            } else {
                GraphTarget::Bloom(0)
            }];
            if prepass {
                reads.push(GraphTarget::LinDepth);
            }
            if auto {
                reads.push(lum);
            }
            if has(FramePass::FlareOcclusion) {
                reads.push(GraphTarget::FlareVis);
            }
            g.pass(key, PassKind::Raster, &reads, &[GraphTarget::FlareRaw]);
        }
        FramePass::FlareBlurX => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::FlareRaw],
                &[GraphTarget::FlareX],
            );
        }
        FramePass::FlareBlurY => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::FlareX],
                &[GraphTarget::Flare],
            );
        }
        _ => unreachable!("{p:?} is not a bloom or flare pass"),
    }
}
