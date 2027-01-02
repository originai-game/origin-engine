//! The tonemap and the chain after it: SMAA, the painterly and line
//! filters, the lens, the quantize, FXAA and the upscale.

use super::*;
use crate::graph::{GraphTarget, PassKey, PassKind};

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let (passes, cfg) = (cx.passes, cx.cfg);
    let has = |p| cx.has(p);
    let chain = &cx.chain;
    let (lit, lum) = (cx.lit, cx.lum);
    let (auto, bloom) = (cx.auto, cx.bloom);
    let (prepass, smaa_t2x) = (cx.prepass, cx.smaa_t2x);
    let key = PassKey::Frame(p);
    match p {
        FramePass::Tonemap => {
            let mut reads = vec![lit];
            if auto {
                reads.push(lum);
            }
            if bloom {
                reads.push(if cfg.compute_bloom {
                    if has(FramePass::BloomUp(0)) {
                        GraphTarget::BloomUp
                    } else {
                        GraphTarget::BloomDown
                    }
                } else {
                    GraphTarget::Bloom(0)
                });
            }
            if has(FramePass::Glare) {
                reads.push(GraphTarget::Glare);
            }
            if has(FramePass::FlareBlurY) {
                reads.push(GraphTarget::Flare);
            }
            if cfg.ui_depth && prepass {
                reads.push(GraphTarget::LinDepth);
            }
            let target = if chain.is_empty() {
                GraphTarget::Output
            } else {
                GraphTarget::Ldr(0)
            };
            g.pass(key, PassKind::Raster, &reads, &[target]);
        }
        FramePass::SmaaEdges => {
            let i = chain
                .iter()
                .position(|&c| c == FramePass::SmaaBlend || c == FramePass::SmaaResolve)
                .expect("SMAA in chain");
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Ldr(i as u8)],
                &[GraphTarget::SmaaEdges],
            );
        }
        FramePass::SmaaWeights => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::SmaaEdges],
                &[GraphTarget::SmaaWeights],
            );
        }
        FramePass::SmaaBlend if smaa_t2x => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Ldr(0), GraphTarget::SmaaWeights],
                &[GraphTarget::SmaaWrite],
            );
        }
        FramePass::SmaaResolve => {
            let mut reads = vec![
                GraphTarget::SmaaWrite,
                GraphTarget::SmaaRead,
                GraphTarget::Depth,
            ];
            if prepass {
                reads.extend([
                    GraphTarget::GBuffer,
                    GraphTarget::LinDepth,
                    GraphTarget::MotionDepth,
                ]);
            }
            let write = if chain.len() == 1 {
                GraphTarget::Output
            } else {
                GraphTarget::Ldr(1)
            };
            g.pass(key, PassKind::Raster, &reads, &[write]);
        }
        FramePass::Paint
        | FramePass::Watercolor
        | FramePass::PrintToneX
        | FramePass::PrintToneY
        | FramePass::Lines
        | FramePass::Lens
        | FramePass::Quantize
        | FramePass::Fxaa
        | FramePass::SmaaBlend
        | FramePass::Upscale => {
            let i = chain.iter().position(|&c| c == p).expect("in the chain");
            let read = GraphTarget::Ldr(i as u8);
            let write = if i + 1 == chain.len() {
                GraphTarget::Output
            } else {
                GraphTarget::Ldr((i + 1) as u8)
            };
            let mut reads = vec![read];
            if matches!(p, FramePass::Quantize | FramePass::Lines) {
                reads.push(untoned(passes));
            }
            if p == FramePass::SmaaBlend {
                reads.push(GraphTarget::SmaaWeights);
            }
            if matches!(
                p,
                FramePass::Paint | FramePass::Watercolor | FramePass::Lines | FramePass::Quantize
            ) && prepass
            {
                let depth = if cx.resolved_depth() {
                    GraphTarget::DepthResolved
                } else {
                    GraphTarget::LinDepth
                };
                reads.extend([depth, GraphTarget::GBuffer, GraphTarget::OutlineId]);
                if cfg.object_space {
                    reads.push(GraphTarget::ObjectSpace);
                }
            }
            g.pass(key, PassKind::Raster, &reads, &[write]);
        }
        _ => unreachable!("{p:?} is not a tonemap or chain pass"),
    }
}
