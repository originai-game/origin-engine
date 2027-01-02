//! The targets and tracked buffers of a frame's graph, declared with
//! strongly-typed [`GraphTarget`] and [`GraphBuffer`] handles.

use super::*;
use crate::graph::{GraphBuffer, GraphTarget};

const ATTACH_BIND: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TEXTURE_BINDING);

fn desc(
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    samples: u32,
    usage: wgpu::TextureUsages,
) -> TargetDesc {
    TargetDesc {
        width,
        height,
        layers: 1,
        format,
        samples,
        usage,
    }
}

pub(super) fn declare(g: &mut RenderGraph, cx: &PlanCx) {
    buffers(g);
    frame(g, cx);
    ao(g, cx);
    composed(g, cx);
    effects(g, cx);
    under_depth(g, cx);
}

fn buffers(g: &mut RenderGraph) {
    for b in [
        GraphBuffer::OitArena,
        GraphBuffer::GpuCullCommands,
        GraphBuffer::GpuCullCounts,
        GraphBuffer::CrowdVisible,
        GraphBuffer::WindField,
        GraphBuffer::WaterFields,
        GraphBuffer::Trails,
        GraphBuffer::SkyLut,
        GraphBuffer::CloudShadow,
        GraphBuffer::VisualSim,
        GraphBuffer::Surfaces,
        GraphBuffer::TerrainCorners,
        GraphBuffer::CoverField,
        GraphBuffer::GrassBlades,
        GraphBuffer::GrassLight,
        GraphBuffer::CoatLight,
        GraphBuffer::SeamTiles,
        GraphBuffer::ScatterDraw,
        GraphBuffer::ParticleState,
        GraphBuffer::GiProbes,
        GraphBuffer::ExposureHistogram,
    ] {
        g.import_buffer(b);
    }
}

/// The spread light's images at half the size: the light, its blur across and
/// their sum.
pub(crate) const DIFFUSED_HALF: [GraphTarget; 3] = [
    GraphTarget::DiffusedHalfLight,
    GraphTarget::DiffusedHalfAcross,
    GraphTarget::DiffusedHalfSum,
];

/// The spread light's targets resolved into those it is blurred from.
pub(super) const DIFFUSED_MSAA: [GraphTarget; 2] = [
    GraphTarget::DiffusedLightMsaa,
    GraphTarget::DiffusedReachMsaa,
];

fn frame(g: &mut RenderGraph, cx: &PlanCx) {
    let cfg = cx.cfg;
    let has = |p| cx.has(p);
    let (msaa, smaa_t2x, gi_copy) = (cx.msaa, cx.smaa_t2x, cx.gi_copy);
    let (w, h) = (cfg.width, cfg.height);
    g.import(GraphTarget::Cascades)
        .import(GraphTarget::LocalShadows)
        .import(GraphTarget::Views)
        .import(GraphTarget::Output)
        .import(GraphTarget::Particles)
        .import(GraphTarget::Froxels)
        .import(GraphTarget::Air)
        .transient(
            GraphTarget::Hdr,
            desc(
                w,
                h,
                HDR_FORMAT,
                1,
                if cfg.water || cfg.joins || cfg.transmission || ((cfg.gi || cfg.ssr) && !cfg.taa) {
                    ATTACH_BIND | wgpu::TextureUsages::COPY_SRC
                } else {
                    ATTACH_BIND
                },
            ),
        );
    let copy = desc(
        w,
        h,
        HDR_FORMAT,
        1,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    if cfg.water {
        g.transient(GraphTarget::SceneCopy, copy);
    }
    if cfg.joins {
        g.transient(GraphTarget::JoinCopy, copy);
    }
    if cfg.water_bodies && has(FramePass::Fluid3d) {
        g.transient(GraphTarget::WaterCopy, copy);
    }
    if msaa {
        g.transient(
            GraphTarget::HdrMsaa,
            desc(
                w,
                h,
                HDR_FORMAT,
                cfg.samples,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            ),
        );
    }
    let water_reads_depth = cfg.water_bodies && !cx.has(FramePass::WaterPrepass);
    if cfg.fog_depth {
        g.transient(
            GraphTarget::FogDepth,
            desc(w, h, VIEW_DEPTH_FORMAT, 1, ATTACH_BIND),
        );
    }
    let mut depth_usage = if ((cfg.taa || smaa_t2x) && !msaa)
        || cfg.oit == Some(crate::oit::Oit::List)
        || cfg.transmission
        || water_reads_depth
        || cfg.fog_depth
        || (cx.auto && !cx.prepass)
    {
        ATTACH_BIND
    } else {
        wgpu::TextureUsages::RENDER_ATTACHMENT
    };
    if cfg.taa && !cfg.fsr {
        depth_usage |= wgpu::TextureUsages::COPY_SRC;
    }
    if !msaa && has(FramePass::WaterPrepass) {
        depth_usage |= wgpu::TextureUsages::COPY_SRC;
    }
    if cfg.oit.is_some() {
        g.transient(
            GraphTarget::OitAccum,
            desc(w, h, crate::oit::ACCUM_FORMAT, cfg.samples, ATTACH_BIND),
        )
        .transient(
            GraphTarget::OitReveal,
            desc(w, h, crate::oit::REVEAL_FORMAT, cfg.samples, ATTACH_BIND),
        )
        .transient(
            GraphTarget::OitFront,
            desc(w, h, crate::oit::FRONT_FORMAT, cfg.samples, ATTACH_BIND),
        )
        .transient(
            GraphTarget::OitEmit,
            desc(w, h, crate::oit::EMIT_FORMAT, cfg.samples, ATTACH_BIND),
        );
    }
    if cfg.fx_half {
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        g.transient(
            GraphTarget::FxHalfDepth,
            desc(hw, hh, LINDEPTH_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::FxHalf,
            desc(hw, hh, HDR_FORMAT, 1, ATTACH_BIND),
        );
    }
    if cfg.diffusion {
        use crate::diffusion::ALBEDO_FORMAT;
        for (target, format, samples) in [
            (GraphTarget::DiffusedLight, HDR_FORMAT, 1),
            (GraphTarget::DiffusedReach, HDR_FORMAT, 1),
            (GraphTarget::DiffusedAcross, HDR_FORMAT, 1),
            (GraphTarget::DiffusedSum, HDR_FORMAT, 1),
            (GraphTarget::DiffusedAlbedo, ALBEDO_FORMAT, cfg.samples),
        ] {
            g.transient(target, desc(w, h, format, samples, ATTACH_BIND));
        }
        for target in DIFFUSED_HALF {
            let (w, h) = (w.div_ceil(2), h.div_ceil(2));
            g.transient(target, desc(w, h, HDR_FORMAT, 1, ATTACH_BIND));
        }
        if msaa {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            for target in DIFFUSED_MSAA {
                g.transient(target, desc(w, h, HDR_FORMAT, cfg.samples, usage));
            }
        }
    }
    if cfg.taa && cfg.reactive {
        g.transient(
            GraphTarget::Reactive,
            desc(w, h, crate::post::reactive::FORMAT, 1, ATTACH_BIND),
        );
    }
    g.transient(
        GraphTarget::Depth,
        desc(w, h, DEPTH_FORMAT, cfg.samples, depth_usage),
    );
    if cx.resolved_depth() {
        g.transient(
            GraphTarget::DepthResolved,
            desc(
                cfg.post.0,
                cfg.post.1,
                LINDEPTH_FORMAT,
                1,
                ATTACH_BIND | wgpu::TextureUsages::COPY_SRC,
            ),
        );
    }
    if cfg.taa {
        g.import(GraphTarget::HistoryRead)
            .import(GraphTarget::HistoryWrite)
            .import(GraphTarget::HistoryDepthRead)
            .import(GraphTarget::HistoryDepthWrite);
    }
    if cfg.ssr {
        g.import(GraphTarget::Ssr);
    }
    if has(FramePass::DepthMips) {
        g.import(GraphTarget::DepthMips);
    }
    if smaa_t2x {
        g.import(GraphTarget::SmaaRead)
            .import(GraphTarget::SmaaWrite);
    }
    if gi_copy {
        g.import(GraphTarget::GiRead).import(GraphTarget::GiWrite);
    }
    if has(FramePass::Prepass) {
        if msaa {
            g.transient(
                GraphTarget::PreDepth,
                desc(
                    w,
                    h,
                    DEPTH_FORMAT,
                    1,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                ),
            );
        }
        g.transient(
            GraphTarget::GBuffer,
            desc(w, h, GBUFFER_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::LinDepth,
            desc(
                w,
                h,
                LINDEPTH_FORMAT,
                1,
                ATTACH_BIND
                    | wgpu::TextureUsages::COPY_SRC
                    | if cfg.lindepth_storage {
                        wgpu::TextureUsages::STORAGE_BINDING
                    } else {
                        wgpu::TextureUsages::empty()
                    },
            ),
        )
        .transient(
            GraphTarget::OutlineId,
            desc(w, h, OUTLINE_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::MotionDepth,
            desc(w, h, MOTION_DEPTH_FORMAT, 1, ATTACH_BIND),
        );
        if cfg.object_space {
            g.transient(
                GraphTarget::ObjectSpace,
                desc(w, h, OBJECT_FORMAT, 1, ATTACH_BIND),
            );
        }
    }
}

fn ao(g: &mut RenderGraph, cx: &PlanCx) {
    let cfg = cx.cfg;
    let has = |p| cx.has(p);
    let (w, h) = (cfg.width, cfg.height);
    let ao_format = if cfg.gi || cfg.bent {
        crate::ssgi::GI_FORMAT
    } else {
        AO_FORMAT
    };
    let denoised = if has(FramePass::GiDenoise) {
        ATTACH_BIND | wgpu::TextureUsages::STORAGE_BINDING
    } else {
        ATTACH_BIND
    };
    if has(FramePass::AoUpsample) {
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        g.transient(GraphTarget::AoRaw, desc(hw, hh, ao_format, 1, ATTACH_BIND))
            .transient(GraphTarget::AoBlur, desc(hw, hh, ao_format, 1, denoised));
    } else if has(FramePass::Ao) {
        g.transient(GraphTarget::AoRaw, desc(w, h, ao_format, 1, ATTACH_BIND));
    }
    let probe_light = has(FramePass::ProbeLight);
    if has(FramePass::Ao) || cx.contact || probe_light {
        let mut target = desc(w, h, crate::ssgi::GI_FORMAT, 1, denoised);
        target.layers = if probe_light { probe_light::LAYERS } else { 2 };
        if cx.contact || probe_light {
            target.usage |= wgpu::TextureUsages::STORAGE_BINDING;
        }
        g.transient(GraphTarget::Ao, target);
    }
}

fn composed(g: &mut RenderGraph, cx: &PlanCx) {
    let cfg = cx.cfg;
    let has = |p| cx.has(p);
    let msaa = cx.msaa;
    let fields = cx.fields();
    let (w, h) = (cfg.width, cfg.height);
    let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
    if has(FramePass::Light2d) {
        let (lw, lh) = cfg.lightmap;
        g.transient(
            GraphTarget::Lightmap,
            desc(lw, lh, HDR_FORMAT, 1, ATTACH_BIND),
        );
        if cfg.lightdir {
            g.transient(
                GraphTarget::Lightdir,
                desc(lw, lh, HDR_FORMAT, 1, ATTACH_BIND),
            );
        }
    }
    if has(FramePass::Metaballs) {
        for &target in fields {
            g.transient(target, desc(w, h, HDR_FORMAT, 1, ATTACH_BIND));
        }
    }
    if has(FramePass::Fluid3d) {
        g.transient(
            GraphTarget::FluidDepth,
            desc(w, h, LINDEPTH_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::FluidZbuf,
            desc(
                w,
                h,
                DEPTH_FORMAT,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            ),
        )
        .transient(
            GraphTarget::FluidThick,
            desc(w, h, HDR_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::FluidWhite,
            desc(w, h, HDR_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::FluidBlur,
            desc(w, h, LINDEPTH_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::FluidSmooth,
            desc(w, h, LINDEPTH_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::FluidWithin,
            desc(w.div_ceil(2), h.div_ceil(2), HDR_FORMAT, 1, ATTACH_BIND),
        );
    }
    for k in 0..2u8 {
        let Some((rw, rh)) = cfg.reflection[k as usize].filter(|_| has(FramePass::Reflection(k)))
        else {
            continue;
        };
        g.transient(
            GraphTarget::Reflection(k),
            desc(rw, rh, HDR_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::ReflectionDepth(k),
            desc(
                rw,
                rh,
                DEPTH_FORMAT,
                cfg.samples,
                match msaa {
                    true => wgpu::TextureUsages::RENDER_ATTACHMENT,
                    false => ATTACH_BIND,
                },
            ),
        );
        if msaa {
            g.transient(
                GraphTarget::ReflectionMsaa(k),
                desc(
                    rw,
                    rh,
                    HDR_FORMAT,
                    cfg.samples,
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                ),
            );
        }
        if cfg.reflection_depth {
            g.transient(
                GraphTarget::ReflectionViewDepth(k),
                desc(rw, rh, wgpu::TextureFormat::R32Float, 1, ATTACH_BIND),
            );
        }
        if has(FramePass::Clouds) && !msaa {
            let (cw, ch) = crate::clouds::low_size(rw, rh, crate::clouds::MIRROR_TEXEL);
            g.transient(
                GraphTarget::ReflectionClouds(k),
                desc(cw, ch, HDR_FORMAT, 1, ATTACH_BIND),
            )
            .transient(
                GraphTarget::ReflectionCloudsDepth(k),
                desc(
                    cw,
                    ch,
                    cfg.cloud_depth_format,
                    1,
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                ),
            )
            .transient(
                GraphTarget::ReflectionCloudsRead(k),
                desc(cw, ch, wgpu::TextureFormat::R32Float, 1, ATTACH_BIND),
            );
        }
    }
    if has(FramePass::Glow) {
        g.transient(GraphTarget::Glow, desc(hw, hh, HDR_FORMAT, 1, ATTACH_BIND));
    }
    if has(FramePass::Clouds) {
        let (cw, ch) = crate::clouds::low_size(w, h, cfg.cloud_texel);
        g.transient(
            GraphTarget::Clouds,
            desc(
                cw,
                ch,
                HDR_FORMAT,
                1,
                ATTACH_BIND | wgpu::TextureUsages::COPY_SRC,
            ),
        )
        .transient(
            GraphTarget::CloudsDepth,
            desc(
                cw,
                ch,
                cfg.cloud_depth_format,
                1,
                ATTACH_BIND | wgpu::TextureUsages::COPY_SRC,
            ),
        );
        let (qw, qh) = crate::clouds::quarter_size((cw, ch));
        g.transient(
            GraphTarget::CloudsQuarter,
            desc(qw, qh, HDR_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::CloudsQuarterDepth,
            desc(qw, qh, cfg.cloud_depth_format, 1, ATTACH_BIND),
        );
    }
}

fn effects(g: &mut RenderGraph, cx: &PlanCx) {
    let (passes, cfg) = (cx.passes, cx.cfg);
    let has = |p| cx.has(p);
    let chain = &cx.chain;
    let (w, h) = (cfg.width, cfg.height);
    let (pw, ph) = cfg.post;
    let (phw, phh) = ((pw / 2).max(1), (ph / 2).max(1));
    if cx.taau_moving() {
        let tile = crate::post::TAA_MOVING_TILE;
        let (tw, th) = (w.div_ceil(tile), h.div_ceil(tile));
        g.transient(
            GraphTarget::TaaMovingTiles,
            desc(tw, th, wgpu::TextureFormat::R16Float, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::TaaMoving,
            desc(tw, th, wgpu::TextureFormat::R8Unorm, 1, ATTACH_BIND),
        );
    }
    for i in 0..chain.len() {
        g.transient(
            GraphTarget::Ldr(i as u8),
            desc(pw, ph, cfg.chain_format, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::SmaaBlend) {
        g.transient(
            GraphTarget::SmaaEdges,
            desc(pw, ph, wgpu::TextureFormat::Rg8Unorm, 1, ATTACH_BIND),
        );
        g.transient(
            GraphTarget::SmaaWeights,
            desc(pw, ph, wgpu::TextureFormat::Rgba8Unorm, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::DepthBands) {
        g.transient(
            GraphTarget::HdrBands,
            desc(w, h, HDR_FORMAT, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::DepthRange(0)) {
        for (target, size) in [
            (GraphTarget::DepthRange(0), 64),
            (GraphTarget::DepthRange(1), 8),
            (GraphTarget::DepthRange(2), 1),
        ] {
            g.transient(target, desc(size, size, HDR_FORMAT, 1, ATTACH_BIND));
        }
    }
    if has(FramePass::FogOfWar) {
        g.transient(
            GraphTarget::HdrSight,
            desc(w, h, HDR_FORMAT, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::OutlineSeed) {
        g.transient(
            GraphTarget::OutlineJfaA,
            desc(w, h, JFA_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::OutlineJfaB,
            desc(w, h, JFA_FORMAT, 1, ATTACH_BIND),
        );
    }
    for (pass, target) in [
        (FramePass::Outline, GraphTarget::HdrOutline),
        (FramePass::OutlineWide, GraphTarget::HdrWide),
        (FramePass::DofComposite, GraphTarget::HdrDof),
        (FramePass::MotionBlur, GraphTarget::HdrMb),
        (FramePass::ScreenBlur, GraphTarget::HdrBlur),
        (FramePass::LensRain, GraphTarget::HdrLensRain),
    ] {
        if has(pass) {
            let (tw, th) = if pass.after_taa() { (pw, ph) } else { (w, h) };
            g.transient(target, desc(tw, th, HDR_FORMAT, 1, ATTACH_BIND));
        }
    }
    if has(FramePass::ScreenBlur) && cfg.zoom_blur {
        for target in [GraphTarget::Zoom(0), GraphTarget::Zoom(1)] {
            g.transient(target, desc(pw, ph, HDR_FORMAT, 1, ATTACH_BIND));
        }
    }
    if has(FramePass::DofCoc) {
        g.transient(
            GraphTarget::DofCoc,
            desc(phw, phh, HDR_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::DofGather,
            desc(phw, phh, HDR_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::DofBlur,
            desc(phw, phh, HDR_FORMAT, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::MotionBlur) {
        let (mw, mh) = (pw.div_ceil(cfg.motion_tile), ph.div_ceil(cfg.motion_tile));
        g.transient(
            GraphTarget::MotionX,
            desc(mw, ph, MOTION_TILE_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::MotionTile,
            desc(mw, mh, MOTION_TILE_FORMAT, 1, ATTACH_BIND),
        )
        .transient(
            GraphTarget::MotionNeighbor,
            desc(mw, mh, MOTION_TILE_FORMAT, 1, ATTACH_BIND),
        );
    }
    let customs = passes
        .iter()
        .filter(|p| matches!(p, FramePass::CustomPost(_)))
        .count();
    for i in 0..customs {
        g.transient(
            GraphTarget::CustomPost(i as u8),
            desc(pw, ph, HDR_FORMAT, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::Reduce(0)) {
        for (i, (w, h, format)) in [
            (pw.div_ceil(32) * 32, ph.div_ceil(16) * 8, HDR_FORMAT),
            (256, 1, wgpu::TextureFormat::R32Float),
            (1, 1, HDR_FORMAT),
        ]
        .into_iter()
        .enumerate()
        {
            g.transient(
                GraphTarget::Luminance(i as u8),
                desc(w, h, format, 1, ATTACH_BIND),
            );
        }
    } else if has(FramePass::Meter) {
        g.transient(
            GraphTarget::Luminance(0),
            desc(
                1,
                1,
                crate::post::exposure_hist::HIST_METER_FORMAT,
                1,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            ),
        );
    }
    if cfg.compute_bloom {
        if has(FramePass::BloomPrefilter) {
            g.import(GraphTarget::BloomDown);
        }
        if has(FramePass::BloomUp(0)) {
            g.import(GraphTarget::BloomUp);
        }
    } else if cx.bloom {
        for i in 0..bloom_levels(pw, ph) {
            g.transient(
                GraphTarget::Bloom(i as u8),
                desc(
                    (phw >> i).max(1),
                    (phh >> i).max(1),
                    cfg.rgb_hdr_format,
                    1,
                    ATTACH_BIND,
                ),
            );
        }
    }
    if has(FramePass::Glare) {
        let (w, h) = crate::post::glare_size(cfg.post);
        for target in [GraphTarget::GlareRaw, GraphTarget::Glare] {
            g.transient(
                target,
                desc(w, h, crate::post::GLARE_FORMAT, 1, ATTACH_BIND),
            );
        }
    }
    if has(FramePass::Flare) {
        let (fw, fh) = flare_size(cfg.post);
        for target in [
            GraphTarget::FlareRaw,
            GraphTarget::FlareX,
            GraphTarget::Flare,
        ] {
            g.transient(target, desc(fw, fh, FLARE_FORMAT, 1, ATTACH_BIND));
        }
    }
    if has(FramePass::FlareOcclusion) {
        g.transient(
            GraphTarget::FlareVis,
            desc(FLARE_LIGHTS as u32, 1, FLARE_VIS_FORMAT, 1, ATTACH_BIND),
        );
    }
    if has(FramePass::Adapt) {
        g.import(GraphTarget::Exposure);
    }
}

fn under_depth(g: &mut RenderGraph, cx: &PlanCx) {
    let cfg = cx.cfg;
    let (format, usage) = if cx.has(FramePass::WaterPrepass) {
        (LINDEPTH_FORMAT, wgpu::TextureUsages::COPY_DST)
    } else if cfg.water_bodies {
        (VIEW_DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT)
    } else {
        return;
    };
    g.transient(
        GraphTarget::UnderDepth,
        desc(
            cfg.width,
            cfg.height,
            format,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING | usage,
        ),
    );
    if cx.has(FramePass::WaterPrepass) {
        g.transient(
            GraphTarget::WaterDepth,
            desc(
                cfg.width,
                cfg.height,
                DEPTH_FORMAT,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            ),
        );
    }
    if cx.has(FramePass::WaterLight) {
        g.transient(
            GraphTarget::WaterLight,
            desc(
                cfg.width,
                cfg.height,
                crate::ssgi::GI_FORMAT,
                1,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            ),
        );
    }
}
