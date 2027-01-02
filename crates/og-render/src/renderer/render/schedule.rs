//! The frame's pass list: which passes run, in the order the render graph
//! is declared in (its ties keep that order), and the capabilities each
//! pass needs (`caps.rs`): from the compute before the frame's draws
//! (pre_graph.rs) to the passes over the finished frame (after_graph.rs).
//!
//! [`PASSES`] is the one table of what a pass needs. A pass absent from it
//! needs nothing beyond what every device has. [`frame_passes`] builds the
//! frame's list from what the frame asks for ([`PassDecisions`]) and leaves
//! out every pass the device's capabilities lack; [`Renderer::absent_passes`]
//! names them. The decisions themselves read the capabilities where a pass
//! has a path without them (the CPU particles, the raymarched fog, sorted
//! blending, no screen-space reflections), so what reads a pass's targets
//! is left out with it.

use super::*;

/// What a kind of pass needs of the device.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PassDesc {
    /// A pass of the kind (an instanced kind by its first instance).
    pub pass: FramePass,
    /// The kind's name, as [`Renderer::absent_passes`] reports it.
    pub name: &'static str,
    pub needs: Caps,
}

/// What a pass that reads the prepass's depth and normals needs: the
/// prepass's own, which a device without leaves out with it.
pub(super) const PREPASS: Caps = PrepassPass::DESC.needs;

/// Every kind of graph pass that needs a capability; the rest need none.
pub(crate) const PASSES: &[PassDesc] = &[
    pre_graph::CROWD_CULL,
    pre_graph::WIND,
    pre_graph::WATER_FIELDS,
    pre_graph::TRAILS,
    pre_graph::SKY_LUT,
    pre_graph::CLOUD_SHADOW,
    pre_graph::VISUAL,
    pre_graph::SURFACES,
    pre_graph::TERRAIN_CORNERS,
    pre_graph::COVER_FIELD,
    pre_graph::GRASS,
    pre_graph::SCATTER,
    LiveSkyPass::DESC,
    Light2dPass::DESC,
    MetaballsPass::DESC,
    Fluid3dPass::DESC,
    GiProbesPass::DESC,
    GrassLightPass::DESC,
    CoatLightPass::DESC,
    CascadePass::DESC,
    FarShadowPass::DESC,
    ShelterPass::DESC,
    LeePass::DESC,
    GroundHeightsPass::DESC,
    LocalFacePass::DESC,
    PrepassPass::DESC,
    WaterPrepassPass::DESC,
    PassDesc {
        pass: FramePass::DepthMips,
        name: "depth-mips",
        needs: Caps::COMPUTE.union(PREPASS),
    },
    PassDesc {
        pass: FramePass::Ao,
        name: "ao",
        needs: PREPASS,
    },
    PassDesc {
        pass: FramePass::AoBlur,
        name: "ao-blur",
        needs: PREPASS,
    },
    PassDesc {
        pass: FramePass::GiDenoise,
        name: "gi-denoise",
        needs: Caps::COMPUTE.union(PREPASS),
    },
    PassDesc {
        pass: FramePass::AoUpsample,
        name: "ao-upsample",
        needs: PREPASS,
    },
    PassDesc {
        pass: FramePass::Contact,
        name: "contact",
        needs: Caps::COMPUTE.union(PREPASS),
    },
    PassDesc {
        pass: FramePass::ProbeLight,
        name: "probe-light",
        needs: Caps::COMPUTE.union(PREPASS),
    },
    PassDesc {
        pass: FramePass::WaterLight,
        name: "water-light",
        needs: Caps::COMPUTE
            .union(PREPASS)
            .union(WaterPrepassPass::DESC.needs),
    },
    ParticlesPass::DESC,
    PuffDepthPass::DESC,
    ProbesPass::DESC,
    ReflectionPass::DESC,
    ViewPass::DESC,
    CloudsPass::DESC,
    MainPass::DESC,
    GlowPass::DESC,
    CustomPostPass::DESC,
    VolumetricPass::DESC,
    AerialPass::DESC,
    SsrPass::DESC,
    SeamTilesPass::DESC,
];

impl FramePass {
    /// The capabilities the pass needs ([`PASSES`]).
    pub(crate) fn needs(self) -> Caps {
        let kind = std::mem::discriminant(&self);
        PASSES
            .iter()
            .find(|d| std::mem::discriminant(&d.pass) == kind)
            .map_or(Caps::NONE, |d| d.needs)
    }

    /// Whether the pass is compute before the frame's draws (pre_graph.rs):
    /// the graph's first nodes, encoded before its draws are prepared
    /// (`execute_pre_graph`).
    pub(crate) fn pre_graph(self) -> bool {
        matches!(
            self,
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
        )
    }

    /// How the pass is timed (`Renderer::pass_timings`, `timing.rs`).
    pub(crate) fn timed(self) -> Timed {
        match self {
            _ if self.pre_graph() => Timed::OwnQueries,
            FramePass::ViewportViews | FramePass::Overlay | FramePass::HdrOutput => {
                Timed::WhenDrawn
            }
            _ => Timed::Always,
        }
    }
}

/// How a graph pass's encoding is listed in the frame's timings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Timed {
    /// Every frame it runs: its CPU time and its queries.
    Always,
    /// In a frame where it drew: its CPU time and its queries, so the UI's
    /// budget reads them from `gpuPasses`.
    WhenDrawn,
    /// Only the queries its encode names (the crowds' cull, the water's
    /// fields, the scatter's steps); no CPU time.
    OwnQueries,
}

/// What a frame draws over its finished image (after_graph.rs), each a
/// pass of the graph in a frame that draws it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AfterGraph {
    /// Viewport views (split-screen) over the frame.
    pub viewport_views: bool,
    /// The overlay, the paint and the lines among it.
    pub overlay: bool,
    /// The HDR output's encode.
    pub hdr_output: bool,
}

impl Renderer {
    /// Whether the device has what `pass` needs.
    pub(crate) fn runs(&self, pass: FramePass) -> bool {
        self.info.caps.contains(pass.needs())
    }

    /// The kinds of pass this renderer leaves out, each with the
    /// capabilities its device (under [`RenderDesc::tier`]) lacks for it.
    /// Empty on the full tier.
    pub fn absent_passes(&self) -> impl Iterator<Item = (&'static str, Caps)> + '_ {
        PASSES
            .iter()
            .map(|d| (d.name, d.needs))
            .filter(|&(_, needs)| !self.info.caps.contains(needs))
            .map(|(name, needs)| (name, self.info.caps.missing(needs)))
    }
}

/// What a frame asks of each pass, before the device's capabilities: what
/// `render` decided from the scene, the quality and the renderer's options.
#[derive(Default)]
pub(crate) struct PassDecisions<'a> {
    pub pre_graph: crate::graph::PreGraphPredicates,
    pub live_sky: bool,
    pub gi_probes: bool,
    pub grass_light: bool,
    pub coat_light: bool,
    pub cascades: u32,
    /// The sun's far static view is drawn again (pass_far_shadow.rs).
    pub far_shadow: bool,
    pub shelter: bool,
    /// The map along the wind is drawn again.
    pub lee: bool,
    /// The grounded ground's height map is drawn again (ground_heights.rs).
    pub ground_heights: bool,
    /// The shadowed local lights: a pass per face, from each one's layer.
    pub local_shadows: &'a [frame::LocalShadow],
    pub prepass: bool,
    /// The bodies of water are drawn into the prepass.
    pub water_prepass: bool,
    /// The AO passes' resolution, when they run.
    pub ao: Option<AoResolution>,
    /// The screen-space GI in their place: its denoiser in the blur's.
    pub gi: bool,
    /// The view depth's MIP chain before them (GTAO's far taps; not the
    /// screen GI's in its place).
    pub depth_mips: bool,
    pub contact: bool,
    /// The irradiance field gathered on the screen (`post/probe_light.rs`).
    pub probe_light: bool,
    /// The same on the water's surface, in a frame with its prepass.
    pub water_light: bool,
    pub particles: bool,
    /// The puffs' optical depth towards the sun (pass_puff_depth.rs).
    pub puff_depth: bool,
    pub light_2d: bool,
    pub metaballs: bool,
    pub fluid_3d: bool,
    pub probes: bool,
    pub reflections: u8,
    pub views: u32,
    pub froxels: bool,
    /// The physical sky's air through the frustum (aerial.rs).
    pub aerial: bool,
    pub ssr: bool,
    /// Objects' feet blend into the ground (terrain/seam.rs).
    pub seams: bool,
    /// Objects blend into each other (shading/joins.rs).
    pub joins: bool,
    /// The main camera's clouds at half the frame's size.
    pub clouds: bool,
    pub depth_bands: bool,
    pub depth_bands_fit: bool,
    pub fog_of_war: bool,
    pub glow: bool,
    pub outline: bool,
    /// Lines outside the silhouettes too (the jump flood).
    pub outline_outside: bool,
    /// Lines on folds too: the jump flood draws every line.
    pub outline_folds: bool,
    /// The widest line the frame can draw, in pixels: how far the jump
    /// flood reaches (`post::jfa_jumps`).
    pub outline_widest: f32,
    pub taa: bool,
    pub dof: bool,
    pub motion_blur: bool,
    pub screen_blur: bool,
    pub lens_rain: bool,
    pub custom_posts: u32,
    pub auto_exposure: bool,
    /// The frame may see the day from under a roof (glare.wgsl).
    pub glare: bool,
    /// Development-only one-shot telemetry histogram meter pass when manual
    /// exposure is active (`#[cfg(not(feature = "publish"))]`).
    #[cfg(not(feature = "publish"))]
    pub telemetry_meter: bool,
    pub bloom: bool,
    /// The bloom chain in compute (`bloom_spd.rs`, with Caps::COMPUTE).
    pub compute_bloom: bool,
    /// The bloom chain's levels (`post::bloom_levels`).
    pub bloom_levels: u32,
    pub lens_flare: bool,
    pub flare_sources: bool,
    pub smaa_t2x: bool,
    pub paint: bool,
    pub watercolor: bool,
    pub print_tone: bool,
    pub lines: bool,
    pub lens: bool,
    pub quantize: bool,
    pub fxaa: bool,
    pub smaa: bool,
    pub upscale: bool,
    pub after: AfterGraph,
}

/// The frame's passes in declaration order, less those `caps` lacks what
/// they need for.
pub(crate) fn frame_passes(d: &PassDecisions<'_>, caps: Caps) -> Vec<FramePass> {
    let mut passes: Vec<FramePass> = Vec::new();
    let mut push = |p: FramePass| {
        if caps.contains(p.needs()) {
            passes.push(p);
        }
    };
    // Data-driven pre-graph compute passes: pure 2D scenes activate zero
    // 3D world compute passes (`PreGraphPredicates::active_passes()`).
    for p in d.pre_graph.active_passes() {
        push(p);
    }
    // The live sky's step first: what the frame's passes sample is its
    // last complete capture (sky_capture.rs).
    if d.live_sky {
        push(FramePass::LiveSky);
    }
    // The shell reads only the base geometry's shelter, then casts into
    // the sun and local lights alongside the other dynamic geometry.
    if d.shelter {
        push(FramePass::Shelter);
    }
    if d.lee {
        push(FramePass::Lee);
    }
    for i in 0..d.cascades {
        push(FramePass::Cascade(i));
    }
    if d.far_shadow {
        push(FramePass::FarShadow);
    }
    if d.gi_probes {
        push(FramePass::GiProbes);
    }
    if d.grass_light {
        push(FramePass::GrassLight);
    }
    if d.coat_light {
        push(FramePass::CoatLight);
    }
    if d.ground_heights {
        push(FramePass::GroundHeights);
    }
    for ls in d.local_shadows {
        for slot in ls.faces.iter().filter_map(|f| f.slot) {
            push(FramePass::LocalFace(slot as u32));
        }
    }
    if d.prepass {
        push(FramePass::Prepass);
        // Trace the opaque receivers and casters. The water prepass replaces
        // their depth and normals for reflections; water does not cast an
        // opaque silhouette onto the shore or the ground under the stream.
        if d.contact {
            push(FramePass::Contact);
        }
        if d.probe_light {
            push(FramePass::ProbeLight);
        }
    }
    if let Some(resolution) = d.ao {
        if d.depth_mips {
            push(FramePass::DepthMips);
        }
        push(FramePass::Ao);
        push(if d.gi {
            FramePass::GiDenoise
        } else {
            FramePass::AoBlur
        });
        if resolution == AoResolution::Half {
            push(FramePass::AoUpsample);
        }
    }
    if d.prepass && d.water_prepass {
        push(FramePass::WaterPrepass);
        if d.water_light {
            push(FramePass::WaterLight);
        }
    }
    if d.particles {
        push(FramePass::Particles);
    }
    // The puffs where they were just stepped to, before what they shade.
    if d.puff_depth {
        push(FramePass::PuffDepth);
    }
    if d.light_2d {
        push(FramePass::Light2d);
    }
    if d.metaballs {
        push(FramePass::Metaballs);
    }
    if d.fluid_3d {
        push(FramePass::Fluid3d);
    }
    if d.probes {
        push(FramePass::Probes);
    }
    for k in 0..d.reflections {
        push(FramePass::Reflection(k));
    }
    for i in 0..d.views {
        push(FramePass::View(i));
    }
    if d.froxels {
        push(FramePass::Volumetric);
    }
    if d.aerial {
        push(FramePass::Aerial);
    }
    if d.ssr {
        push(FramePass::Ssr);
    }
    if d.clouds {
        push(FramePass::Clouds);
    }
    if d.prepass && (d.seams || d.joins) {
        push(FramePass::SeamTiles);
    }
    push(FramePass::Main);
    if d.depth_bands {
        if d.depth_bands_fit {
            for i in 0..3 {
                push(FramePass::DepthRange(i));
            }
        }
        push(FramePass::DepthBands);
    }
    if d.fog_of_war {
        push(FramePass::FogOfWar);
    }
    if d.glow {
        push(FramePass::Glow);
    }
    if d.outline {
        // The flood draws the folds' lines and the silhouettes' together.
        if !d.outline_folds {
            push(FramePass::Outline);
        }
        // Lines outside the silhouettes: the jump flood (fxpost.wgsl).
        if d.outline_outside || d.outline_folds {
            push(FramePass::OutlineSeed);
            // A stroke is inked to a pixel past its width, and one centred on its
            // edge (`drawn_stroke`) to half of each.
            let reach = d.outline_widest.max(0.0) + 1.0;
            let reach = if d.outline_folds { 0.5 * reach } else { reach };
            for i in post::jfa_jumps(reach) {
                push(FramePass::OutlineJump(i));
            }
            push(FramePass::OutlineWide);
        }
    }
    if d.taa {
        push(FramePass::Taa);
    }
    if d.dof {
        push(FramePass::DofCoc);
        push(FramePass::DofBlur);
        push(FramePass::DofFill);
        push(FramePass::DofComposite);
    }
    if d.motion_blur {
        push(FramePass::MotionBlur);
    }
    if d.screen_blur {
        push(FramePass::ScreenBlur);
    }
    if d.lens_rain {
        push(FramePass::LensRain);
    }
    for i in 0..d.custom_posts {
        push(FramePass::CustomPost(i));
    }
    if d.auto_exposure {
        push(FramePass::Meter);
        if !caps.contains(Caps::COMPUTE) {
            for i in 0..post::meter_levels() - 1 {
                push(FramePass::Reduce(i));
            }
        }
        // Every auto exposure adapts (at once at speed 0), which the next
        // frame's TAA reads as its pre-exposure.
        push(FramePass::Adapt);
        if d.glare {
            push(FramePass::Glare);
            push(FramePass::GlareSpread);
        }
    } else {
        #[cfg(not(feature = "publish"))]
        if d.telemetry_meter && caps.contains(Caps::COMPUTE) {
            push(FramePass::Meter);
        }
    }
    // The lens flare reads the chain's first level before the upsamples
    // add onto it: with bloom off, the prefilter runs for it alone.
    if d.bloom || d.lens_flare {
        push(FramePass::BloomPrefilter);
    }
    if d.lens_flare {
        if d.flare_sources {
            push(FramePass::FlareOcclusion);
        }
        push(FramePass::Flare);
        push(FramePass::FlareBlurX);
        push(FramePass::FlareBlurY);
    }
    if d.bloom {
        if d.compute_bloom && caps.contains(Caps::COMPUTE) {
            if d.bloom_levels > 1 {
                push(FramePass::BloomUp(0));
            }
        } else {
            for i in 0..d.bloom_levels - 1 {
                push(FramePass::BloomDown(i));
            }
            for i in (0..d.bloom_levels - 1).rev() {
                push(FramePass::BloomUp(i));
            }
        }
    }
    push(FramePass::Tonemap);
    // Temporal resolve precedes distortion: motion and depth remain in
    // scene coordinates. The overlay never enters either history slot.
    if d.smaa_t2x {
        push(FramePass::SmaaEdges);
        push(FramePass::SmaaWeights);
        push(FramePass::SmaaBlend);
        push(FramePass::SmaaResolve);
    }
    // The stylisation chain (post.rs `chain_passes`), then FXAA, then the
    // pixel grid scaled up to the output.
    if d.paint {
        push(FramePass::Paint);
    }
    if d.watercolor {
        push(FramePass::Watercolor);
    }
    if d.print_tone {
        push(FramePass::PrintToneX);
        push(FramePass::PrintToneY);
    }
    if d.lines {
        push(FramePass::Lines);
    }
    if d.lens {
        push(FramePass::Lens);
    }
    if d.quantize {
        push(FramePass::Quantize);
    }
    if d.fxaa {
        push(FramePass::Fxaa);
    }
    if d.smaa {
        push(FramePass::SmaaEdges);
        push(FramePass::SmaaWeights);
        push(FramePass::SmaaBlend);
    }
    // Under TAAU the frame after TAA is already the output's size.
    if d.upscale {
        push(FramePass::Upscale);
    }
    // Over the finished frame (after_graph.rs): the viewport views, the
    // overlay over them, then the HDR output's encode.
    let a = d.after;
    if a.viewport_views {
        push(FramePass::ViewportViews);
    }
    if a.overlay {
        push(FramePass::Overlay);
    }
    if a.hdr_output {
        push(FramePass::HdrOutput);
    }
    passes
}
