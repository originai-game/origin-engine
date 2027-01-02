//! The passes of a frame, as the render graph names them.

use crate::graph::GraphTarget;

/// The typed [`GraphTarget`]s of the lit image as the effects hand it on:
/// after the main pass (and outlines), after TAA (`None`: the history),
/// after depth of field, motion blur, screen blur and custom post passes.
#[derive(Clone, Copy, Debug)]
pub(in crate::post) struct LitTargets {
    pub(in crate::post) banded: GraphTarget,
    pub(in crate::post) lit: GraphTarget,
    /// What the jump flood's lines are drawn over: the thin outlines where
    /// they are drawn.
    pub(in crate::post) thin_lined: GraphTarget,
    pub(in crate::post) main: GraphTarget,
    /// `None` when TAA writes the history.
    pub(in crate::post) aa: Option<GraphTarget>,
    pub(in crate::post) after_dof: Option<GraphTarget>,
    pub(in crate::post) after_mb: Option<GraphTarget>,
    pub(in crate::post) after_blur: Option<GraphTarget>,
    pub(in crate::post) before_custom: Option<GraphTarget>,
    pub(in crate::post) last: Option<GraphTarget>,
    /// What auto exposure meters: the last, or the scene itself where depth
    /// bands or a fog of war cover it. Theirs are drawn colours, held against
    /// the meter (fxpost.wgsl `drawn`): metered as light, one brighter than
    /// the night would close the exposure further every frame.
    pub(in crate::post) metering: Option<GraphTarget>,
}

pub(in crate::post) fn lit_targets(passes: &[FramePass]) -> LitTargets {
    let has = |p| passes.contains(&p);
    let banded = if has(FramePass::DepthBands) {
        GraphTarget::HdrBands
    } else {
        GraphTarget::Hdr
    };
    let lit = if has(FramePass::FogOfWar) {
        GraphTarget::HdrSight
    } else {
        banded
    };
    let thin_lined = if has(FramePass::Outline) {
        GraphTarget::HdrOutline
    } else {
        lit
    };
    let main = if has(FramePass::OutlineWide) {
        GraphTarget::HdrWide
    } else {
        thin_lined
    };
    let aa = (!has(FramePass::Taa)).then_some(main);
    let after_dof = if has(FramePass::DofComposite) {
        Some(GraphTarget::HdrDof)
    } else {
        aa
    };
    let after_mb = if has(FramePass::MotionBlur) {
        Some(GraphTarget::HdrMb)
    } else {
        after_dof
    };
    let after_blur = if has(FramePass::ScreenBlur) {
        Some(GraphTarget::HdrBlur)
    } else {
        after_mb
    };
    let before_custom = if has(FramePass::LensRain) {
        Some(GraphTarget::HdrLensRain)
    } else {
        after_blur
    };
    let customs = passes
        .iter()
        .filter(|p| matches!(p, FramePass::CustomPost(_)))
        .count();
    let last = match customs {
        0 => before_custom,
        n => Some(GraphTarget::CustomPost((n - 1) as u8)),
    };
    LitTargets {
        banded,
        lit,
        thin_lined,
        main,
        aa,
        after_dof,
        after_mb,
        after_blur,
        before_custom,
        last,
        metering: if lit == GraphTarget::Hdr {
            last
        } else {
            Some(GraphTarget::Hdr)
        },
    }
}

/// The metaball field targets, by field.
pub(crate) const FIELD_TARGETS: [GraphTarget; crate::FIELDS] = [
    GraphTarget::Metaballs(0),
    GraphTarget::Metaballs(1),
    GraphTarget::Metaballs(2),
    GraphTarget::Metaballs(3),
];

/// One pass of a frame, as the render graph knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FramePass {
    /// The compute before the frame's draws, which the passes after it
    /// read (renderer/render/pre_graph.rs): the crowds' cull on the GPU,
    /// the GPU culling's counts copied for their readback, the wind
    /// field's and the trample map's steps, the water's fields (the sea's
    /// spectrum, foam and caustics, the wakes, the ripples), the trails'
    /// histories, the physical Sky-View LUT, the visual bodies' and fluids'
    /// steps, the deforming surfaces' and garments' vertices, the terrain
    /// levels' corners, the grass blades, and the scattered copies placed
    /// and culled. Into their own buffers, not graph targets.
    CrowdCull,
    CullCounts,
    Wind,
    WaterFields,
    Trails,
    SkyLut,
    CloudShadow,
    Visual,
    Surfaces,
    TerrainCorners,
    CoverField,
    Grass,
    Scatter,
    /// Directional light cascade `i`.
    Cascade(u32),
    /// The directional light's far static view past the cascades
    /// (shadow_fit.rs `fit_far`): in the frames it is drawn again, not
    /// every frame.
    FarShadow,
    /// Local light shadow layer (6 per point light, 1 per spot).
    LocalFace(u32),
    /// The weather occlusion map, the cascade array's last layer (weather.rs
    /// `shelter_view`): in the frames it is drawn again, not every frame.
    Shelter,
    /// The weather occlusion map along the wind that blows dust
    /// (weather/shelter.rs `lee`): in the frames it is drawn again.
    Lee,
    /// The grounded ground's height map, a layer of the cascade array
    /// (environment/ground_heights.rs `ground_view`): in the frames it is drawn
    /// again, not every frame.
    GroundHeights,
    /// The depth-normal prepass (normal, velocity, view depth, outline ids).
    Prepass,
    /// The bodies of water drawn into the prepass's targets over its depth
    /// (systems/water/draw.rs `draw_prepass`), after a copy of its view
    /// depth (`under-depth`) the main pass's water reads.
    WaterPrepass,
    /// The view depth's MIP chain (`depth_mips.rs`, compute) the AO's
    /// horizon search reads its far taps from: into the graph's own
    /// texture (the imported `depth-mips`), before the AO.
    DepthMips,
    /// Ambient occlusion (GTAO or SSAO) or the screen-space GI's gather,
    /// then the AO's blur.
    Ao,
    AoBlur,
    /// The screen-space GI's denoiser (`gi_denoise.rs`, compute) in the
    /// blur's place: its temporal accumulation and à-trous filter.
    GiDenoise,
    /// Half-resolution ambient occlusion's depth-aware upsample
    /// ([`crate::AoResolution::Half`]): with it, `ao` and its blur run at
    /// half resolution and this pass writes the full-resolution `ao`.
    AoUpsample,
    /// Screen-space contact shadows for the shadowed local lights
    /// (contact.wgsl, compute): writes the lights' masks (its own buffer,
    /// contact.rs `mask_buffer`), then their masks into layer one of `ao`.
    /// Layer zero keeps AO and bounce lighting independently.
    Contact,
    /// The irradiance field gathered for the prepass's surfaces
    /// (`probe_light.rs`, compute) into layers two and three of `ao`.
    ProbeLight,
    /// The same for the water's surface, after its prepass, into a texture
    /// of its own (`water-light`).
    WaterLight,
    /// The particle simulation (compute).
    Particles,
    /// The puffs drawn from the sun, for the light they take from each
    /// other and from what they shade (particles/puff_depth.rs).
    PuffDepth,
    /// The 2D light map.
    Light2d,
    /// The 2D fluids' metaball field.
    Metaballs,
    /// The 3D fluids' depth, thickness and smoothing (fluid3d.rs).
    Fluid3d,
    /// The live sky's step this frame (`sky_capture.rs`): a slice of its
    /// capture of the per-pixel sky and its filtering.
    LiveSky,
    /// The main camera's clouds, marched at half the frame's size into
    /// `clouds` (pass_clouds.rs): the main pass's sky draws them from there.
    Clouds,
    /// The probe GI's trace and blend this frame (`gi_probes.rs`): into the
    /// irradiance field, which every lit pass after it reads.
    GiProbes,
    /// The irradiance field gathered over the grass's ground
    /// (cover_blades_light.wgsl), which its blades are lit by.
    GrassLight,
    /// The irradiance field gathered in the coats of hair (coat_light.wgsl).
    CoatLight,
    /// The reflection probes' captures due this frame (`probes.rs`).
    Probes,
    /// The scene mirrored in a water surface (its planar reflection): slot 0 the one material shaders read, slot 1 a
    /// second surface's (targets `reflection*`, `reflection.1*`).
    Reflection(u8),
    /// Secondary camera `i` of the frame's views (`views.rs`): its lit
    /// pass and its resolve into a render target (a viewport view resolves
    /// after the post chain).
    View(u32),
    /// Volumetric fog's froxel grid lit and summed (compute).
    Volumetric,
    /// The physical sky's air through the frustum (aerial.rs, compute),
    /// which the main pass blends over its opaque surfaces.
    Aerial,
    /// The tiles where objects' feet blend into the ground
    /// (terrain/seam.rs, compute) and into each other (shading/joins.rs),
    /// which the main pass draws.
    SeamTiles,
    /// Opaque meshes, sky, transparent meshes, particles, strips, sprites
    /// and text into the HDR target.
    Main,
    /// Screen-space reflections (`ssr.rs`): compute passes after the
    /// prepass and the AO into the renderer's own targets (the imported
    /// `ssr`), which the main pass's lit shaders read.
    Ssr,
    /// Glowing sprites into the glow buffer.
    Glow,
    Outline,
    /// The outline jump flood's seeds (fxpost.wgsl `fs_outline_seed`):
    /// with `MaterialStyle::outline_place` outside or both, the
    /// silhouette pixels of outlined objects into `outline-jfa.a`.
    OutlineSeed,
    /// Jump `i` of [`JFA_STEPS`] (`fs_jfa_<step>`), between
    /// `outline-jfa.a` and `outline-jfa.b`.
    OutlineJump(u32),
    /// The lines outside the silhouettes from the flood (`fs_outline_wide`).
    OutlineWide,
    Taa,
    DofCoc,
    DofBlur,
    /// The gather's post-filter (`fs_dof_fill`), filling the holes between its taps.
    DofFill,
    DofComposite,
    MotionBlur,
    /// The zoom, spin or directional blur of the whole frame
    /// (`ScreenBlur`), after motion blur.
    ScreenBlur,
    /// The rain's drops on the lens (`lens_rain.rs`), over what the camera
    /// sees through it.
    LensRain,
    /// Custom post pass `i` of the frame (`post_custom.rs`): a game's WGSL
    /// over the lit image, after motion blur and the screen blur, before
    /// exposure and bloom.
    CustomPost(u32),
    Meter,
    /// Metering level `i` into `i + 1`.
    Reduce(u32),
    /// Temporal exposure adaptation: the metered exposure approached from
    /// the previous frame's (`Exposure::Auto` with adapt speeds).
    Adapt,
    BloomPrefilter,
    /// Bloom level `i` into `i + 1`.
    BloomDown(u32),
    /// Bloom level `i + 1` added onto `i`.
    BloomUp(u32),
    /// The day seen from under a roof (glare.wgsl): the light about each
    /// bright part of the frame (`glare.raw`), then spread (`glare`), which
    /// the bloom and the tonemap read.
    Glare,
    GlareSpread,
    /// Lens flare (`post/flare.rs`): each flaring light's visible fraction
    /// from the prepass depth (`flare.vis`).
    FlareOcclusion,
    /// Its ghosts and halo, from `bloom.0` before the upsamples add onto it
    /// and the lights' discs, into `flare.raw` (a quarter of the frame).
    Flare,
    /// Its 9-tap Gaussian across (`flare.x`), then down (`flare`, which the
    /// tonemap adds).
    FlareBlurX,
    FlareBlurY,
    /// Flat colour bands by depth over the lit image (`stylise.rs`).
    DepthBands,
    /// Full visible depth range, reduced once per view in three levels.
    DepthRange(u32),
    /// Fog of war over the lit image (`sight.rs`), after the bands.
    FogOfWar,
    Tonemap,
    /// The passes after the tonemap ([`chain_passes`]), each from one of
    /// the chain's targets (`PostPasses::chain_format`) into the next, the
    /// last into the output, dithered at 8 bits: painterly
    /// smoothing, hatching/halftone/ink lines, lens distortion (after the
    /// passes that read the depth, so their lines bend with the image),
    /// posterise and palette quantisation, FXAA, and the pixel grid scaled
    /// up to the output.
    Paint,
    /// The watercolour wash over the painted frame (stylise.wgsl
    /// `watercolor`).
    Watercolor,
    /// Separable print-tone smoothing, keeping the source RGB intact.
    PrintToneX,
    PrintToneY,
    Lines,
    Lens,
    Quantize,
    /// FXAA over the tonemapped image (an alternative to TAA and MSAA).
    Fxaa,
    SmaaEdges,
    SmaaWeights,
    SmaaBlend,
    SmaaResolve,
    Upscale,
    /// The passes over the finished frame (renderer/render/after_graph.rs):
    /// the viewport views, the overlay with the paint and the lines drawn
    /// among it, and the HDR output's encode.
    ViewportViews,
    Overlay,
    HdrOutput,
}

/// The outline jump flood's steps in pixels, one pass each (fxpost.wgsl
/// `fs_jfa_<step>`): from half the widest line (31.875 px) down, with a
/// second step of 1 (JFA+1, Rong and Tan 2006) for the last ties.
pub(crate) const JFA_STEPS: [u32; 6] = [16, 8, 4, 2, 1, 1];

/// The first of [`JFA_STEPS`] a frame runs, for the widest line it can
/// draw in pixels: a flood whose first step is k reaches 2k - 1 pixels
/// (and the extra step one more), and `fs_outline_wide` inks a pixel
/// up to `width + 1` from its seed. It drops the steps in pairs, so the
/// last jump still writes `outline-jfa.a` and the first reads the seeds
/// there: from 16 (31.875 px lines), 4 (up to 7 px) or 1 (up to 1 px).
pub(crate) fn jfa_first(widest: f32) -> u32 {
    let reach = (widest.max(0.0) + 1.0).ceil();
    if reach <= 2.0 {
        4
    } else if reach <= 8.0 {
        2
    } else {
        0
    }
}

/// The jump flood target jump `i` reads and the one it writes: from the
/// seeds' `outline-jfa.a`, back and forth, the last (an even count) back
/// in `.a`, which `OutlineWide` reads.
pub(crate) fn jfa_targets(i: u32) -> (GraphTarget, GraphTarget) {
    if i.is_multiple_of(2) {
        (GraphTarget::OutlineJfaA, GraphTarget::OutlineJfaB)
    } else {
        (GraphTarget::OutlineJfaB, GraphTarget::OutlineJfaA)
    }
}

/// The passes after the tonemap that `passes` holds, in the order they run.
pub(crate) fn chain_passes(passes: &[FramePass]) -> Vec<FramePass> {
    let temporal = passes.contains(&FramePass::SmaaResolve);
    [
        FramePass::SmaaResolve,
        FramePass::Paint,
        FramePass::Watercolor,
        FramePass::PrintToneX,
        FramePass::PrintToneY,
        FramePass::Lines,
        FramePass::Lens,
        FramePass::Quantize,
        FramePass::Fxaa,
        FramePass::SmaaBlend,
        FramePass::Upscale,
    ]
    .into_iter()
    .filter(|p| passes.contains(p) && !(temporal && *p == FramePass::SmaaBlend))
    .collect()
}

/// The lit image the tonemap reads (under TAA with nothing after it, the
/// image TAA reads, whose history moves between frame slots): the scene in linear light before
/// exposure and the tone curve, which the quantize and lines passes read
/// beside their source to tell conformed art (`Scene::add_conformed_colors`) by the
/// colour it was drawn in, whatever curve the look draws it through.
pub(crate) fn untoned(passes: &[FramePass]) -> GraphTarget {
    let targets = lit_targets(passes);
    targets.last.unwrap_or(targets.main)
}

impl FramePass {
    /// Whether what the pass draws is drawn again next frame, so a draw it
    /// skips for a pipeline not ready costs that one frame (a display
    /// frame's, gpu/deferred.rs; the shadow layers skip too, and the static
    /// cache forgets them after such a frame).
    /// Not the passes whose output later frames keep: the shadow maps
    /// (their static casters are kept), the weather map, the live sky's
    /// slices, the probe GI, the reflection probes' captures and the
    /// secondary views; nor the compute before the frame's draws, encoded
    /// before its span opens.
    pub fn redrawn(self) -> bool {
        !matches!(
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
                | FramePass::Cascade(_)
                | FramePass::FarShadow
                | FramePass::LocalFace(_)
                | FramePass::Shelter
                | FramePass::Lee
                | FramePass::GroundHeights
                | FramePass::LiveSky
                | FramePass::GiProbes
                | FramePass::GrassLight
                | FramePass::CoatLight
                | FramePass::Probes
                | FramePass::View(_)
        )
    }

    /// Whether the pass runs after TAA, on the frame TAA resolved: at the
    /// output's size under TAAU ([`GraphConfig::post`]).
    pub fn after_taa(self) -> bool {
        matches!(
            self,
            FramePass::DofCoc
                | FramePass::DofBlur
                | FramePass::DofFill
                | FramePass::DofComposite
                | FramePass::MotionBlur
                | FramePass::ScreenBlur
                | FramePass::LensRain
                | FramePass::CustomPost(_)
                | FramePass::Meter
                | FramePass::Reduce(_)
                | FramePass::Adapt
                | FramePass::Glare
                | FramePass::GlareSpread
                | FramePass::BloomPrefilter
                | FramePass::BloomDown(_)
                | FramePass::BloomUp(_)
                | FramePass::FlareOcclusion
                | FramePass::Flare
                | FramePass::FlareBlurX
                | FramePass::FlareBlurY
                | FramePass::Tonemap
                | FramePass::Paint
                | FramePass::Watercolor
                | FramePass::PrintToneX
                | FramePass::PrintToneY
                | FramePass::Lines
                | FramePass::Lens
                | FramePass::Quantize
                | FramePass::Fxaa
                | FramePass::SmaaEdges
                | FramePass::SmaaWeights
                | FramePass::SmaaBlend
                | FramePass::SmaaResolve
                | FramePass::Upscale
        )
    }

    pub fn name(self) -> String {
        match self {
            FramePass::CrowdCull => "cull: crowds".into(),
            FramePass::CullCounts => "cull-counts".into(),
            FramePass::Wind => "wind".into(),
            FramePass::WaterFields => "water fields".into(),
            FramePass::Trails => "trails".into(),
            FramePass::SkyLut => "sky view lut".into(),
            FramePass::CloudShadow => "cloud shadow".into(),
            FramePass::Visual => "visual simulation".into(),
            FramePass::Surfaces => "surfaces".into(),
            FramePass::TerrainCorners => "terrain corners".into(),
            FramePass::CoverField => "cover field".into(),
            FramePass::Grass => "grass".into(),
            FramePass::Scatter => "scatter".into(),
            FramePass::Cascade(i) => format!("cascade.{i}"),
            FramePass::FarShadow => "far-shadow".into(),
            FramePass::LocalFace(i) => format!("local-shadow.{i}"),
            FramePass::Shelter => "shelter".into(),
            FramePass::Lee => "lee".into(),
            FramePass::GroundHeights => "ground-heights".into(),
            FramePass::Prepass => "prepass".into(),
            FramePass::WaterPrepass => "water prepass".into(),
            FramePass::DepthMips => "depth-mips".into(),
            FramePass::Ao => "ao".into(),
            FramePass::AoBlur => "ao-blur".into(),
            FramePass::GiDenoise => "gi-denoise".into(),
            FramePass::AoUpsample => "ao-upsample".into(),
            FramePass::Contact => "contact".into(),
            FramePass::ProbeLight => "probe-light".into(),
            FramePass::WaterLight => "water-light".into(),
            FramePass::Particles => "particles".into(),
            FramePass::PuffDepth => "puff-depth".into(),
            FramePass::Light2d => "lights-2d".into(),
            FramePass::Metaballs => "metaballs".into(),
            FramePass::Fluid3d => "fluid-3d".into(),
            FramePass::LiveSky => "live-sky".into(),
            FramePass::Clouds => "clouds".into(),
            FramePass::GiProbes => "gi-probes".into(),
            FramePass::GrassLight => "grass light".into(),
            FramePass::CoatLight => "coat light".into(),
            FramePass::Probes => "reflection-probes".into(),
            FramePass::Reflection(k) => GraphTarget::Reflection(k).label(),
            FramePass::View(i) => format!("view-{i}"),
            FramePass::Volumetric => "volumetric".into(),
            FramePass::Aerial => "aerial".into(),
            FramePass::SeamTiles => "seam-tiles".into(),
            FramePass::Main => "main".into(),
            FramePass::Ssr => "ssr".into(),
            FramePass::Glow => "glow".into(),
            FramePass::Outline => "outline".into(),
            FramePass::OutlineSeed => "outline-seed".into(),
            FramePass::OutlineJump(i) => format!("outline-jump.{i}"),
            FramePass::OutlineWide => "outline-wide".into(),
            FramePass::Taa => "taa".into(),
            FramePass::DofCoc => "dof-coc".into(),
            FramePass::DofBlur => "dof-blur".into(),
            FramePass::DofFill => "dof-fill".into(),
            FramePass::DofComposite => "dof-composite".into(),
            FramePass::MotionBlur => "motion-blur".into(),
            FramePass::ScreenBlur => "screen-blur".into(),
            FramePass::LensRain => "lens-rain".into(),
            FramePass::CustomPost(i) => format!("custom-post.{i}"),
            FramePass::Meter => "meter".into(),
            FramePass::Reduce(i) => format!("meter-reduce.{i}"),
            FramePass::Adapt => "exposure-adapt".into(),
            FramePass::Glare => "glare".into(),
            FramePass::GlareSpread => "glare-spread".into(),
            FramePass::BloomPrefilter => "bloom-prefilter".into(),
            FramePass::BloomDown(i) => format!("bloom-down.{i}"),
            FramePass::BloomUp(i) => format!("bloom-up.{i}"),
            FramePass::FlareOcclusion => "flare-occlusion".into(),
            FramePass::Flare => "flare".into(),
            FramePass::FlareBlurX => "flare-blur-x".into(),
            FramePass::FlareBlurY => "flare-blur-y".into(),
            FramePass::Tonemap => "tonemap".into(),
            FramePass::DepthBands => "depth-bands".into(),
            FramePass::DepthRange(i) => format!("depth-range.{i}"),
            FramePass::FogOfWar => "fog-of-war".into(),
            FramePass::Paint => "paint".into(),
            FramePass::Watercolor => "watercolor".into(),
            FramePass::PrintToneX => "print-tone-x".into(),
            FramePass::PrintToneY => "print-tone-y".into(),
            FramePass::Lines => "lines".into(),
            FramePass::Lens => "lens".into(),
            FramePass::Quantize => "quantize".into(),
            FramePass::Fxaa => "fxaa".into(),
            FramePass::SmaaEdges => "smaa-edges".into(),
            FramePass::SmaaWeights => "smaa-weights".into(),
            FramePass::SmaaBlend => "smaa-blend".into(),
            FramePass::SmaaResolve => "smaa-resolve".into(),
            FramePass::Upscale => "upscale".into(),
            FramePass::ViewportViews => "views".into(),
            FramePass::Overlay => "overlay".into(),
            FramePass::HdrOutput => "hdr-output".into(),
        }
    }
}
