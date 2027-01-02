//! The render graph of a frame: its passes ([`FramePass`]), its typed
//! targets (`plan/targets.rs`), its tracked GPU buffers, and family by
//! family what each pass reads and writes.

use super::*;
use crate::graph::GraphTarget;

mod ao;
mod bloom;
mod chain;
mod config;
mod cx;
mod exposure;
pub(crate) mod pass;
mod scene;
mod screen;
mod targets;
pub(crate) use config::*;
use cx::PlanCx;
pub(crate) use cx::needs_resolved_depth;
pub(crate) use pass::*;
pub(crate) use targets::DIFFUSED_HALF;

/// Whether the prepass draws into the main pass's `depth`, which the main
/// pass loads instead of clearing.
pub(crate) fn shares_prepass_depth(prepass: bool, samples: u32) -> bool {
    prepass && samples == 1
}

/// The depth target the prepass draws into ([`shares_prepass_depth`]).
pub(crate) fn prepass_depth(samples: u32) -> GraphTarget {
    if samples == 1 {
        GraphTarget::Depth
    } else {
        GraphTarget::PreDepth
    }
}

/// The render graph of a frame made of `passes` (in recording order).
pub(crate) fn build_graph(passes: &[FramePass], cfg: &GraphConfig) -> RenderGraph {
    let cx = PlanCx::new(passes, cfg);
    let mut g = RenderGraph::new();
    targets::declare(&mut g, &cx);
    for &p in passes {
        let family = match p {
            FramePass::CrowdCull
            | FramePass::CullCounts
            | FramePass::Wind
            | FramePass::WaterFields
            | FramePass::Trails
            | FramePass::SkyLut
            | FramePass::CloudShadow
            | FramePass::Visual
            | FramePass::Surfaces
            | FramePass::TerrainCorners
            | FramePass::CoverField
            | FramePass::Grass
            | FramePass::Scatter
            | FramePass::Cascade(_)
            | FramePass::FarShadow
            | FramePass::LocalFace(_)
            | FramePass::Shelter
            | FramePass::Lee
            | FramePass::GroundHeights
            | FramePass::Prepass
            | FramePass::WaterPrepass
            | FramePass::Particles
            | FramePass::PuffDepth
            | FramePass::Light2d
            | FramePass::Metaballs
            | FramePass::Fluid3d
            | FramePass::LiveSky
            | FramePass::Clouds
            | FramePass::GiProbes
            | FramePass::GrassLight
            | FramePass::CoatLight
            | FramePass::Probes
            | FramePass::Reflection(_)
            | FramePass::View(_)
            | FramePass::Volumetric
            | FramePass::Aerial
            | FramePass::SeamTiles
            | FramePass::Main
            | FramePass::Ssr
            | FramePass::Glow
            | FramePass::ViewportViews
            | FramePass::Overlay
            | FramePass::HdrOutput => scene::declare,
            FramePass::DepthMips
            | FramePass::Ao
            | FramePass::AoBlur
            | FramePass::GiDenoise
            | FramePass::AoUpsample
            | FramePass::ProbeLight
            | FramePass::WaterLight
            | FramePass::Contact => ao::declare,
            FramePass::DepthBands
            | FramePass::DepthRange(_)
            | FramePass::FogOfWar
            | FramePass::Outline
            | FramePass::OutlineSeed
            | FramePass::OutlineJump(_)
            | FramePass::OutlineWide
            | FramePass::Taa
            | FramePass::DofCoc
            | FramePass::DofBlur
            | FramePass::DofFill
            | FramePass::DofComposite
            | FramePass::MotionBlur
            | FramePass::ScreenBlur
            | FramePass::LensRain
            | FramePass::CustomPost(_) => screen::declare,
            FramePass::Meter
            | FramePass::Reduce(_)
            | FramePass::Adapt
            | FramePass::Glare
            | FramePass::GlareSpread => exposure::declare,
            FramePass::BloomPrefilter
            | FramePass::BloomDown(_)
            | FramePass::BloomUp(_)
            | FramePass::FlareOcclusion
            | FramePass::Flare
            | FramePass::FlareBlurX
            | FramePass::FlareBlurY => bloom::declare,
            FramePass::Tonemap
            | FramePass::SmaaEdges
            | FramePass::SmaaWeights
            | FramePass::SmaaBlend
            | FramePass::SmaaResolve
            | FramePass::Paint
            | FramePass::Watercolor
            | FramePass::PrintToneX
            | FramePass::PrintToneY
            | FramePass::Lines
            | FramePass::Lens
            | FramePass::Quantize
            | FramePass::Fxaa
            | FramePass::Upscale => chain::declare,
        };
        family(&mut g, &cx, p);
    }
    g
}
