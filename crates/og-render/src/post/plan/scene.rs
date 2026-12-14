//! The passes that draw the scene: conditional pre-graph compute passes
//! (declaring their real GPU buffer accesses), shadows, prepass, composed
//! passes, main pass (declaring `OitArena` writable storage when OIT is
//! active), and after-graph overlays.

use super::*;
use crate::graph::{BufferAccess, GraphBuffer, GraphTarget, PassKey, PassKind};

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx, p: FramePass) {
    let (passes, cfg) = (cx.passes, cx.cfg);
    let has = |p| cx.has(p);
    let (prepass, contact) = (cx.prepass, cx.contact);
    let (msaa, gi_copy) = (cx.msaa, cx.gi_copy);
    let fields = cx.fields();
    let key = PassKey::Frame(p);
    match p {
        // Pre-graph compute passes now declare their real GPU buffer writes
        // instead of empty `&[], &[]`, so buffer dependency edges and
        // `touches_transients == false` are derived automatically.
        FramePass::CrowdCull => {
            g.add_pass(key, PassKind::Compute)
                .read_buf(GraphBuffer::GpuCullCommands, BufferAccess::StorageRead)
                .write_buf(GraphBuffer::CrowdVisible, BufferAccess::StorageWrite);
        }
        FramePass::CullCounts => {
            g.add_pass(key, PassKind::Copy)
                .read_buf(GraphBuffer::GpuCullCommands, BufferAccess::CopySrc)
                .read_buf(GraphBuffer::CrowdVisible, BufferAccess::CopySrc)
                .write_buf(GraphBuffer::GpuCullCounts, BufferAccess::CopyDst);
        }
        FramePass::Wind => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::WindField, BufferAccess::StorageReadWrite);
        }
        FramePass::WaterFields => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::WaterFields, BufferAccess::StorageReadWrite);
        }
        FramePass::Trails => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::Trails, BufferAccess::StorageReadWrite);
        }
        FramePass::SkyLut => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::SkyLut, BufferAccess::StorageWrite);
        }
        FramePass::CloudShadow => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::CloudShadow, BufferAccess::StorageWrite);
        }
        FramePass::Visual => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::VisualSim, BufferAccess::StorageReadWrite);
        }
        FramePass::Surfaces => {
            g.add_pass(key, PassKind::Compute)
                .read_buf(GraphBuffer::VisualSim, BufferAccess::StorageRead)
                .write_buf(GraphBuffer::Surfaces, BufferAccess::StorageWrite);
        }
        FramePass::TerrainCorners => {
            g.add_pass(key, PassKind::Compute)
                .write_buf(GraphBuffer::TerrainCorners, BufferAccess::StorageWrite);
        }
        FramePass::CoverField => {
            g.add_pass(key, PassKind::Compute)
                .read_buf(GraphBuffer::TerrainCorners, BufferAccess::StorageRead)
                .write_buf(GraphBuffer::CoverField, BufferAccess::StorageWrite);
        }
        FramePass::Grass => {
            g.add_pass(key, PassKind::Compute)
                .read_buf(GraphBuffer::WindField, BufferAccess::StorageRead)
                .read_buf(GraphBuffer::TerrainCorners, BufferAccess::StorageRead)
                .read_buf(GraphBuffer::CoverField, BufferAccess::StorageRead)
                .write_buf(GraphBuffer::GrassBlades, BufferAccess::StorageWrite);
        }
        FramePass::Scatter => {
            g.add_pass(key, PassKind::Compute)
                .read_buf(GraphBuffer::WindField, BufferAccess::StorageRead)
                .read_buf(GraphBuffer::TerrainCorners, BufferAccess::StorageRead)
                .read_buf(GraphBuffer::CoverField, BufferAccess::StorageRead)
                .write_buf(GraphBuffer::ScatterDraw, BufferAccess::StorageWrite);
        }
        FramePass::ViewportViews | FramePass::Overlay | FramePass::HdrOutput => {
            g.pass(key, PassKind::Raster, &[], &[GraphTarget::Output]);
        }
        FramePass::Cascade(_)
        | FramePass::FarShadow
        | FramePass::Shelter
        | FramePass::GroundHeights => {
            let mut b = g.pass(key, PassKind::Raster, &[], &[GraphTarget::Cascades]);
            if has(FramePass::TerrainCorners) {
                b.read_buf(GraphBuffer::TerrainCorners, BufferAccess::StorageRead);
            }
            if has(FramePass::Grass) {
                b.read_buf(GraphBuffer::GrassBlades, BufferAccess::Indirect);
            }
            if has(FramePass::Scatter) {
                b.read_buf(GraphBuffer::ScatterDraw, BufferAccess::Indirect);
            }
        }
        FramePass::LocalFace(_) => {
            g.pass(key, PassKind::Raster, &[], &[GraphTarget::LocalShadows]);
        }
        FramePass::Prepass => {
            let mut writes = vec![
                prepass_depth(cfg.samples),
                GraphTarget::GBuffer,
                GraphTarget::LinDepth,
                GraphTarget::OutlineId,
                GraphTarget::MotionDepth,
            ];
            if cfg.object_space {
                writes.push(GraphTarget::ObjectSpace);
            }
            let mut b = g.pass(key, PassKind::Raster, &[], &writes);
            if has(FramePass::TerrainCorners) {
                b.read_buf(GraphBuffer::TerrainCorners, BufferAccess::StorageRead);
            }
            if has(FramePass::Grass) {
                b.read_buf(GraphBuffer::GrassBlades, BufferAccess::Indirect);
            }
            if has(FramePass::Scatter) {
                b.read_buf(GraphBuffer::ScatterDraw, BufferAccess::Indirect);
            }
        }
        FramePass::WaterPrepass => {
            let mut b = g.pass(
                key,
                PassKind::Raster,
                &[
                    prepass_depth(cfg.samples),
                    GraphTarget::GBuffer,
                    GraphTarget::LinDepth,
                    GraphTarget::OutlineId,
                    GraphTarget::MotionDepth,
                ],
                &[
                    GraphTarget::UnderDepth,
                    GraphTarget::GBuffer,
                    GraphTarget::LinDepth,
                    GraphTarget::OutlineId,
                    GraphTarget::MotionDepth,
                ],
            );
            if has(FramePass::WaterFields) {
                b.read_buf(GraphBuffer::WaterFields, BufferAccess::StorageRead);
            }
        }
        FramePass::Particles if prepass => {
            g.add_pass(key, PassKind::Compute)
                .read_slice(&[GraphTarget::LinDepth, GraphTarget::GBuffer])
                .write(GraphTarget::Particles)
                .write_buf(GraphBuffer::ParticleState, BufferAccess::StorageReadWrite);
        }
        FramePass::Particles => {
            g.add_pass(key, PassKind::Compute)
                .write(GraphTarget::Particles)
                .write_buf(GraphBuffer::ParticleState, BufferAccess::StorageReadWrite);
        }
        FramePass::Light2d if cfg.lightdir => {
            g.pass(
                key,
                PassKind::Raster,
                &[],
                &[GraphTarget::Lightmap, GraphTarget::Lightdir],
            );
        }
        FramePass::Light2d => {
            g.pass(key, PassKind::Raster, &[], &[GraphTarget::Lightmap]);
        }
        FramePass::Metaballs => {
            g.pass(key, PassKind::Raster, &[], fields);
        }
        FramePass::Fluid3d => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::LinDepth],
                &[
                    GraphTarget::FluidDepth,
                    GraphTarget::FluidZbuf,
                    GraphTarget::FluidThick,
                    GraphTarget::FluidBlur,
                    GraphTarget::FluidSmooth,
                ],
            );
        }
        FramePass::Probes => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Cascades, GraphTarget::LocalShadows],
                &[],
            );
        }
        FramePass::LiveSky => {
            g.pass(key, PassKind::Raster, &[], &[]);
        }
        FramePass::Clouds if prepass && has(FramePass::DepthMips) => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::DepthMips],
                &[
                    GraphTarget::CloudsQuarter,
                    GraphTarget::CloudsQuarterDepth,
                    GraphTarget::Clouds,
                    GraphTarget::CloudsDepth,
                ],
            );
        }
        FramePass::Clouds if prepass => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::LinDepth],
                &[
                    GraphTarget::CloudsQuarter,
                    GraphTarget::CloudsQuarterDepth,
                    GraphTarget::Clouds,
                    GraphTarget::CloudsDepth,
                ],
            );
        }
        FramePass::Clouds => {
            g.pass(
                key,
                PassKind::Raster,
                &[],
                &[
                    GraphTarget::CloudsQuarter,
                    GraphTarget::CloudsQuarterDepth,
                    GraphTarget::Clouds,
                    GraphTarget::CloudsDepth,
                ],
            );
        }
        FramePass::GiProbes => {
            g.add_pass(key, PassKind::Compute)
                .read(GraphTarget::Cascades)
                .write_buf(GraphBuffer::GiProbes, BufferAccess::StorageReadWrite);
        }
        FramePass::Reflection(k) => {
            let mut writes = vec![GraphTarget::Reflection(k), GraphTarget::ReflectionDepth(k)];
            if msaa {
                writes.push(GraphTarget::ReflectionMsaa(k));
            }
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Cascades, GraphTarget::LocalShadows],
                &writes,
            );
        }
        FramePass::View(_) => {
            g.pass(
                key,
                PassKind::Raster,
                &[GraphTarget::Cascades, GraphTarget::LocalShadows],
                &[GraphTarget::Views],
            );
        }
        FramePass::Volumetric => {
            g.pass(
                key,
                PassKind::Compute,
                &[GraphTarget::Cascades, GraphTarget::LocalShadows],
                &[GraphTarget::Froxels],
            );
        }
        FramePass::Aerial => {
            g.pass(key, PassKind::Compute, &[], &[GraphTarget::Air]);
        }
        FramePass::Main => {
            let mut reads = vec![GraphTarget::Cascades, GraphTarget::LocalShadows];
            if passes.iter().any(|p| matches!(p, FramePass::View(_))) {
                reads.push(GraphTarget::Views);
            }
            if has(FramePass::Volumetric) {
                reads.push(GraphTarget::Froxels);
            }
            if has(FramePass::Aerial) {
                reads.push(GraphTarget::Air);
            }
            if has(FramePass::Ao) || contact {
                reads.push(GraphTarget::Ao);
            }
            if prepass {
                reads.push(GraphTarget::LinDepth);
            }
            if has(FramePass::WaterPrepass) {
                reads.push(GraphTarget::UnderDepth);
            }
            if shares_prepass_depth(prepass, cfg.samples) {
                reads.push(GraphTarget::Depth);
            }
            if has(FramePass::Particles) {
                reads.push(GraphTarget::Particles);
            }
            if has(FramePass::Light2d) {
                reads.push(GraphTarget::Lightmap);
                if cfg.lightdir {
                    reads.push(GraphTarget::Lightdir);
                }
            }
            if has(FramePass::Metaballs) {
                reads.extend_from_slice(fields);
            }
            for k in 0..2u8 {
                if has(FramePass::Reflection(k)) {
                    reads.push(GraphTarget::Reflection(k));
                }
            }
            if has(FramePass::Fluid3d) {
                reads.extend([GraphTarget::FluidSmooth, GraphTarget::FluidThick]);
            }
            if has(FramePass::Ssr) {
                reads.push(GraphTarget::Ssr);
            }
            if has(FramePass::Clouds) {
                reads.extend([GraphTarget::Clouds, GraphTarget::CloudsDepth]);
            }
            let mut writes = vec![GraphTarget::Hdr, GraphTarget::Depth];
            if cfg.fog_depth {
                writes.push(GraphTarget::FogDepth);
            }
            if msaa {
                writes.push(GraphTarget::HdrMsaa);
            }
            if cfg.water {
                writes.push(GraphTarget::SceneCopy);
            }
            if cfg.water_bodies && !has(FramePass::WaterPrepass) {
                writes.push(GraphTarget::UnderDepth);
            }
            if gi_copy {
                writes.push(GraphTarget::GiWrite);
            }
            if cfg.oit.is_some() {
                writes.extend([
                    GraphTarget::OitAccum,
                    GraphTarget::OitReveal,
                    GraphTarget::OitFront,
                    GraphTarget::OitEmit,
                ]);
            }
            if cfg.fx_half {
                writes.extend([GraphTarget::FxHalfDepth, GraphTarget::FxHalf]);
            }
            if cfg.taa {
                writes.push(GraphTarget::Reactive);
            }
            let mut b = g.pass(key, PassKind::Raster, &reads, &writes);
            // Declare writable OIT arena storage buffer so the RenderGraph
            // automatically synthesizes `BarrierOp::RasterStorageBuffer`
            // for wgpu-flash home-state transitions.
            if cfg.oit.is_some() {
                b.write_buf(GraphBuffer::OitArena, BufferAccess::StorageReadWrite);
            }
            if has(FramePass::Particles) {
                b.read_buf(GraphBuffer::ParticleState, BufferAccess::StorageRead);
            }
            if has(FramePass::Wind) {
                b.read_buf(GraphBuffer::WindField, BufferAccess::StorageRead);
            }
            if has(FramePass::WaterFields) {
                b.read_buf(GraphBuffer::WaterFields, BufferAccess::StorageRead);
            }
            if has(FramePass::Trails) {
                b.read_buf(GraphBuffer::Trails, BufferAccess::StorageRead);
            }
            if has(FramePass::Grass) {
                b.read_buf(GraphBuffer::GrassBlades, BufferAccess::Indirect);
            }
            if has(FramePass::Scatter) {
                b.read_buf(GraphBuffer::ScatterDraw, BufferAccess::Indirect);
            }
            if has(FramePass::GiProbes) {
                b.read_buf(GraphBuffer::GiProbes, BufferAccess::StorageRead);
            }
        }
        FramePass::Glow => {
            g.pass(key, PassKind::Raster, &[], &[GraphTarget::Glow]);
        }
        FramePass::Ssr => {
            g.pass(
                key,
                PassKind::Compute,
                &[
                    GraphTarget::LinDepth,
                    GraphTarget::GBuffer,
                    if cfg.taa {
                        GraphTarget::HistoryRead
                    } else {
                        GraphTarget::GiRead
                    },
                ],
                &[GraphTarget::Ssr],
            );
        }
        _ => unreachable!("{p:?} is not a scene pass"),
    }
}
