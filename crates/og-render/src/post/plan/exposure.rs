//! The auto-exposure: the meter, its reduction to one texel and the
//! adaptation.

use super::*;
use crate::graph::{BufferAccess, GraphBuffer, GraphTarget, PassKey, PassKind};

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let metering = cx.targets.metering.unwrap_or(GraphTarget::HistoryWrite);
    let metered = cx.metered;
    let key = PassKey::Frame(p);
    match p {
        FramePass::Meter => {
            let compute = !cx.has(FramePass::Reduce(0));
            let kind = if compute {
                PassKind::Compute
            } else {
                PassKind::Raster
            };
            let mut b = g.pass(key, kind, &[metering], &[GraphTarget::Luminance(0)]);
            if compute {
                b.write_buf(
                    GraphBuffer::ExposureHistogram,
                    BufferAccess::StorageReadWrite,
                );
            }
        }
        FramePass::Reduce(i) => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Luminance(i as u8)],
                &[GraphTarget::Luminance(i as u8 + 1)],
            );
        }
        FramePass::Adapt => {
            g.pass(key, PassKind::Raster, &[metered], &[GraphTarget::Exposure]);
        }
        FramePass::Glare => {
            let reads = [cx.lit, cx.lum];
            g.pass(key, PassKind::Raster, &reads, &[GraphTarget::GlareRaw]);
        }
        FramePass::GlareSpread => {
            let reads = [GraphTarget::GlareRaw, cx.lum];
            g.pass(key, PassKind::Raster, &reads, &[GraphTarget::Glare]);
        }
        _ => unreachable!("{p:?} is not an exposure pass"),
    }
}
