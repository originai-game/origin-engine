//! After the main pass: outlines, TAA (and its sharpening), depth of field,
//! motion blur, auto-exposure metering, bloom (and the 2D glow),
//! the tonemap with grading, vignette, chromatic aberration, grain and
//! flash, and FXAA after it; the lens flare after bloom (`flare.rs`); before it, the ambient occlusion over the
//! depth-normal prepass. Also the size-dependent targets they and the main
//! pass draw into, as render graph targets.

pub(crate) mod bloom_spd;
pub(crate) mod color_vision;
pub(crate) mod contact;
pub(crate) mod depth_mips;
pub(crate) mod display;
pub(crate) mod exposure_hist;
mod flare;
pub(crate) mod fsr;
pub(crate) mod gi_denoise;
pub(crate) mod glass;
mod graph;
pub(crate) mod incident;
pub(crate) mod lens_rain;
pub(crate) mod line_colors;
mod passes;
pub(crate) mod plan;
pub(crate) mod post_custom;
pub(crate) mod pre_exposure;
pub(crate) mod probe_light;
pub(crate) mod reactive;
pub(crate) mod sight;
mod smaa;
mod targets;
pub(crate) use flare::*;
pub(crate) use graph::*;
pub(crate) use plan::*;
pub(crate) use targets::*;

use crate::deferred::{AsModule, Deferred};
use crate::graph::{GraphError, GraphPlan, RenderGraph, TargetDesc};
use crate::scene::{Exposure, PostEffects, Tonemap};
use crate::{Antialias, DEPTH_FORMAT, HDR_FORMAT, TemporalResolve, target_texture};
use std::collections::HashMap;

pub(crate) const FULLSCREEN_WGSL: &str = wgsl_library!("fullscreen.wgsl");
/// Exposure, bloom and the tonemap, with the bloom chain's filters (shared
/// with a view's glow, `views_glow.wgsl`).
const POST_WGSL: &str = concat!(
    wgsl!("tonemap.wgsl"),
    wgsl!("glare.wgsl"),
    wgsl!("post.wgsl"),
    wgsl!("bloom_chain.wgsl")
);
const TAA_WGSL: &str = concat!(
    wgsl!("taa_uniform.wgsl"),
    wgsl!("reactive.wgsl"),
    wgsl!("taa.wgsl")
);
const LUMINANCE_WGSL: &str = concat!(wgsl!("exposure_meter.wgsl"), wgsl!("luminance.wgsl"));
const EXPOSURE_WGSL: &str = wgsl!("exposure.wgsl");
// Screen-space global illumination (ssgi.rs) is more effect passes of the
// module.
const FXPOST_WGSL: &str = concat!(
    wgsl!("fxpost_uniform.wgsl"),
    wgsl!("line_geometry.wgsl"),
    wgsl!("fxpost.wgsl"),
    wgsl!("motion_blur.wgsl"),
    wgsl!("gi_common.wgsl"),
    wgsl!("gi_sample.wgsl"),
    wgsl!("light_leap.wgsl"),
    wgsl!("sky_sh.wgsl"),
    wgsl!("gi_seen.wgsl"),
    wgsl!("ssgi.wgsl")
);
/// The full-resolution AO blur by gathers (`fs_ao_blur_gather`), appended
/// to the effect module ([`fx_source`]).
const FX_GATHER_WGSL: &str = wgsl!("fxpost_gather.wgsl");

/// The effect passes' module body.
fn fx_source() -> String {
    format!("{FXPOST_WGSL}{FX_GATHER_WGSL}")
}
const FXAA_WGSL: &str = wgsl!("fxaa.wgsl");
const STYLISE_WGSL: &str = concat!(wgsl!("line_geometry.wgsl"), wgsl!("stylise.wgsl"));

/// The post chain's targets under an exact look at standard range
/// ([`PostPasses::chain_format`]): sRGB-encoded 8 bits, as the output.
pub(crate) const LDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// SMAA T2x's two blended frames (targets.rs `smaa_history`).
pub(crate) const SMAA_HISTORY_FORMAT: wgpu::TextureFormat = HDR_FORMAT;

/// TAA's refinement ([`crate::RenderDesc::taa_sharpen`]).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AaOptions {
    /// 0 (none) to 1.
    pub taa_sharpen: f32,
}

/// The prepass targets: world normal and velocity, view depth, outline ids.
pub(crate) const GBUFFER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// r: view depth; g: the surface's reflectivity for screen-space
/// reflections (`ssr.rs`; the prepass's own, 0 elsewhere).
pub(crate) const LINDEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
/// The view depth a frame without a prepass draws from the main pass's
/// depth (`under-depth` for the water, `fog-depth` for the fog): one
/// 32-bit channel, drawn into.
pub(crate) const VIEW_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
pub(crate) const OUTLINE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The motion sample's previous window depth, before this frame's depth copy.
pub(crate) const MOTION_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The outline jump flood's field (fxpost.wgsl `fs_outline_seed`): the
/// nearest seed's packed offset, its line, its depth and the pixel's own.
pub(crate) const JFA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// Motion blur's TileMax / NeighborMax velocity targets (xy screen-space sweep).
pub(crate) const MOTION_TILE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// Shared format of the AO/GI and contact layers.
pub(crate) const AO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The object pass's target: xyz the position's bits, w the packed normal
/// with bit 0 set (0: no instance).
pub(crate) const OBJECT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;
/// The view depth the prepass clears to (sky).
pub(crate) const FAR_DEPTH: f32 = 1.0e9;

/// The exposures (EV) temporal adaptation writes (exposure.wgsl: the
/// adapted one, what the frame is shown with over its pre-exposure, and
/// that whole): full precision, so a step of a fraction of a stop per tick
/// is not lost to rounding.
const EXPOSURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// An incident sample's linear white diffuse luminance (negative on
/// background rays) and that ray's white or background luminance.
const INCIDENT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
/// A cell's sums of them (exposure_incident_cells.wgsl).
const INCIDENT_CELLS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// Adapted exposures kept for [`PostPasses::save_exposure`] (a ring: the
/// probe keeps 16 snapshots, a sweep one more).
const EXPOSURE_SAVES: u32 = 64;
/// The texels of an adapted exposure ([`ExposureState`]).
const EXPOSURE_TEXELS: u32 = 2;
/// The most bloom levels (the first at half resolution): enough for the
/// smallest level to stay 8 to 16 texels high up to 4K ([`bloom_levels`]),
/// so the widest glow is the same share of the frame at every size.
const MAX_BLOOM_LEVELS: u32 = 8;
/// The weight of the current frame in the TAA blend.
const TAA_CURRENT_WEIGHT: f32 = 0.1;
/// The scene pixels across a tile of TAAU's moving tiles (taa.wgsl
/// `MOVING_TILE`).
pub(crate) const TAA_MOVING_TILE: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniform {
    exposure: [f32; 4],
    bloom: [f32; 4],
    mode: [f32; 4],
    grade: [f32; 4],
    vignette: [f32; 4],
    grain: [f32; 4],
    flash: [f32; 4],
    hdr: [f32; 4],
    /// The lens flare (`flare.rs`): x its intensity (0: off), y 1 with the
    /// starburst, z the starburst's turn with the camera.
    flare: [f32; 4],
    /// AgX's look ([`display::agx`]).
    agx: [f32; 4],
    /// The colour a night fades into, of luminance 1, and how far its shade
    /// sinks ([`crate::NightLook`]).
    night: [f32; 4],
}

/// The light about the frame's bright parts and its weight (glare.wgsl).
const GLARE_FORMAT: wgpu::TextureFormat = HDR_FORMAT;
/// Its tiles down the frame, each a square of it.
const GLARE_ROWS: u32 = 68;

fn glare_size((w, h): (u32, u32)) -> (u32, u32) {
    let tile = (h as f32 / GLARE_ROWS as f32).max(1.0);
    let tiles = |n: u32| ((n as f32 / tile).round() as u32).max(1);
    (tiles(w), tiles(h))
}

/// `struct Adapt` in exposure.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct AdaptUniform {
    speed: [f32; 4],
    meter: [f32; 4],
    /// x: the incident meter's share of the metered luminance
    /// (`incident::weight`; 0: the frame's own alone), y:
    /// [`crate::ExposureMeter::outside`] (0: no glare is taken down).
    incident: [f32; 4],
}

/// What [`PostPasses::save_exposure`] kept: whether the save ring holds
/// the exposures' texels, and the tick it was adapted to (None: the next
/// frame adapts afresh).
#[derive(Clone, Copy, Debug)]
struct ExposureSave {
    id: u64,
    drawn: bool,
    last_tick: Option<u64>,
    manual: Option<f32>,
}

/// The adapted exposure between frames: two textures (frame `n` reads
/// `n % 2`'s other one and writes `n % 2`) of two texels, the exposures and
/// the frame's own glare row (exposure.wgsl `glare`), the tick the latest was adapted
/// to (`None`: the next adapted frame starts at the metered exposure), and
/// the saves of world snapshots.
pub(crate) struct ExposureState {
    textures: [wgpu::Texture; 2],
    pub views: [wgpu::TextureView; 2],
    saves: wgpu::Texture,
    ring: Vec<Option<ExposureSave>>,
    next_id: u64,
    /// The tick the latest adapted exposure belongs to, the texture it is
    /// in, and whether the other one holds it too (after a restore).
    last: Option<(u64, usize, bool)>,
    /// The texture holding the exposures of the last frame drawn, when it
    /// was drawn with auto exposure, and whether the other one holds them
    /// too (after a restore): what the next frame is stored by (`pre`),
    /// whether or not it adapts from it.
    drawn: Option<(usize, bool)>,
    /// The incident light sampled before the frame's HDR passes.
    pub incident: incident::IncidentMeter,
    /// What a roof hides of the sky from the frame's eye and how bright the
    /// day is over it (`crate::media::roof`).
    pub outside: wgpu::Texture,
    outside_view: wgpu::TextureView,
    /// The frame's pre-exposure.
    pub pre: pre_exposure::PreExposure,
}

/// `struct FxPost` in fxpost.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct FxPostUniform {
    pub proj: [[f32; 4]; 4],
    pub inv_proj: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub screen: [f32; 4],
    pub cam: [f32; 4],
    /// w: the environment's intensity.
    pub ao: [f32; 4],
    /// x: the AO radius per metre of depth (0: fixed), y: 1 for the screen method.
    pub ao2: [f32; 4],
    pub outline_color: [f32; 4],
    pub outline: [f32; 4],
    /// The style's lines on folds: x their share of its line's width (0:
    /// none), y its outline distance, z its line's width.
    pub lines: [f32; 4],
    pub dof: [f32; 4],
    pub dof2: [f32; 4],
    pub mb: [f32; 4],
    /// Depth bands (`stylise.rs`): x: count (0: none), y: near, z: far,
    /// w: flatten.
    pub bands: [f32; 4],
    pub bands_near: [f32; 4],
    pub bands_far: [f32; 4],
    /// The screen blur (`ScreenBlur::rows`).
    pub blur: [[f32; 4]; 2],
    /// Screen-space global illumination
    /// (`ScreenSpaceGlobalIllumination::rows`).
    pub gi: [[f32; 4]; 3],
    /// Fog of war (`sight::FogOfWar::rows`; zero: none).
    pub sight: [[f32; 4]; 3],
    /// Screen-space contact shadows (contact.wgsl): rows 0 to 2 the
    /// contact lights' view-space positions (w 1: drawn), row 3 the sun's
    /// (a point far along its direction), row 4 Bend's surface thickness,
    /// bilinear threshold, shadow contrast and sample count.
    pub contact: [[f32; 4]; 5],
    /// Maps current camera view-space points to previous-frame unjittered clip
    /// space (`prev_view_proj * inv_view`) for sky and water camera-pan blur.
    pub prev_from_view: [[f32; 4]; 4],
    /// xy: the jitter the prepass was drawn at (scene pixels, y down) in
    /// the passes after TAA, which read the image it resolved; 0 before it.
    /// z: before it, the frames drawn since the last capture, of 64.
    pub jitter: [f32; 4],
    /// The exposure the lit image holds its radiance in
    /// (`FrameUniform::exposure`), which the frame's pre-exposure pass
    /// copies in.
    pub exposure: [f32; 4],
}

/// `struct Stylise` in stylise.wgsl: the post-tonemap stylisation passes'
/// parameters (`PostPasses::write_stylise`).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct StyliseUniform {
    pub screen: [f32; 4],
    pub output: [f32; 4],
    pub offset: [f32; 4],
    pub background: [f32; 4],
    pub quantize: [f32; 4],
    pub halftone: [f32; 4],
    pub halftone_color: [f32; 4],
    pub hatching: [f32; 4],
    pub hatching_color: [f32; 4],
    pub paint: [f32; 4],
    /// x: the canvas's strength, y: its texels per logical pixel, z: its
    /// mean height and w: its spread (linear red), the units the
    /// watercolour wash reads the paper's relief in.
    pub canvas: [f32; 4],
    pub ink: [f32; 4],
    pub ink_color: [f32; 4],
    /// x: the camera's far plane (the prepass's sky depth), y: the depth
    /// step that is an edge (relative), z: the normal turn that is a crease,
    /// w: how far those edges darken the hatching's tone (`Hatching::depth`).
    pub ink_depth: [f32; 4],
    /// Surface space (`StyliseSpace::Surface`): view space from clip space,
    /// to place a prepass depth.
    pub inv_proj: [[f32; 4]; 4],
    /// The camera's rotation from view to world space (no translation).
    pub view_rotation: [[f32; 4]; 4],
    /// xyz: the camera's position from the surface origin (the 1024 m grid
    /// point under it, [`surface_origin`]), so a pattern far from the
    /// world's origin keeps its precision.
    pub eye: [f32; 4],
    /// Where the canvas (x), the hatching (z) and the halftone (w) lie: 0
    /// over the frame, 1 on the surfaces in world space, 2 in each
    /// instance's space (`StyliseSpace::code`); y: canvas texels per metre
    /// on surfaces.
    pub surface: [f32; 4],
    /// The canvas uv at the surface origin (fractional), so the grain is the
    /// same wherever the origin lies: x along world x (u), y along y (v),
    /// z along z as u, w along z as v.
    pub canvas_origin: [f32; 4],
    /// Lens distortion ([`crate::LensDistortion`]): x the amount, y the
    /// scale that keeps a barrel's farthest corner on the image, zw the
    /// centre.
    pub lens: [f32; 4],
    /// The paint pass's detail awareness: x `Paint::detail`, y
    /// `Paint::character_detail`, z 1 when the prepass is bound (object
    /// ids and the detail byte), w 0.
    pub paint2: [f32; 4],
    /// x: where the dither's cells lie (`StyliseSpace::code`).
    pub dither_space: [f32; 4],
    /// The watercolour wash (`Watercolor`): x edge darkening, y
    /// granulation, z turbulence, w dry brush.
    pub wash: [f32; 4],
    /// xyz: the wash's paper colour (linear), w: the wobble in logical
    /// pixels.
    pub wash_paper: [f32; 4],
    /// x: the halftone's mode (0 one ink, 1 CMYK), y: the plates'
    /// misregistration in logical pixels, z: the region it prints on (0
    /// every tone, 1 shade, 2 highlight), w: 1 when hatching keeps the
    /// colour under its strokes.
    pub print: [f32; 4],
    /// rgb: the paper the hatching lies on (`Hatching::paper`; white
    /// without hatching).
    pub hatching_paper: [f32; 4],
    /// x: the wash's dilution (`Watercolor::dilution`).
    pub wash2: [f32; 4],
    /// x: the brush strokes (`Paint::strokes`).
    pub strokes: [f32; 4],
    /// xy: the jitter the prepass was drawn at (scene pixels, y down;
    /// stylise.wgsl `prepass_px`).
    pub jitter: [f32; 4],
}

/// The grid the surface patterns are measured from (metres): a whole
/// number of every hatching and halftone octave (powers of two to 1024 m).
pub(crate) const SURFACE_GRID: f64 = 1024.0;

/// The surface origin for a camera at `eye`: the [`SURFACE_GRID`] point at
/// or below it on each axis.
pub(crate) fn surface_origin(eye: glam::DVec3) -> glam::DVec3 {
    (eye / SURFACE_GRID).floor() * SURFACE_GRID
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct TaaUniform {
    pub inv_view_proj: [[f32; 4]; 4],
    pub cur_view_proj: [[f32; 4]; 4],
    pub prev_view_proj: [[f32; 4]; 4],
    /// x: the current frame's weight, yz: the scene's (render) size, w:
    /// the sharpening.
    pub params: [f32; 4],
    /// x: 1 when the camera did not move since the history's frame (its
    /// view-projection bit for bit the same): every pixel reads its own
    /// history texel, no reprojection computed on the GPU. y: 1 when the
    /// prepass's velocity is bound (object and skinned motion). zw: this
    /// frame's jitter in scene pixels (x right, y down).
    pub still: [f32; 4],
    /// xy: the history's size (the output's under TAAU, else the scene's),
    /// z: 1 under TAAU (the scene drawn smaller or larger than the output
    /// and resolved up to it here). w: SMAA area layer (0 for 1x, 1/2 for T2x).
    pub upscale: [f32; 4],
    /// xy: the previous frame's scene jitter, for its depth texture. z: 1
    /// when that texture is valid. w: 1 in a capture, whose history is of
    /// the very scene drawn: nothing moved since, whatever the prepass's
    /// velocity (the motion blur's) says.
    pub previous_jitter: [f32; 4],
    /// Inverse projection rows 2 and 3 to convert hardware depth to positive view metres.
    pub device_to_view: [f32; 4],
}

pub(crate) fn layout_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

pub(crate) fn float_texture(filterable: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

pub(crate) const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

/// A pipeline drawing one fullscreen triangle into `format`.
pub(crate) fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    fullscreen_pipeline_with(device, label, module, entry, layout, format, blend, &[])
}

/// How a pass that draws into the frame's output writes it
/// (fullscreen.wgsl `to_output`, its pipeline's override constants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OutputEncode {
    /// The sRGB curve in the shader: an 8-bit target the hardware does not
    /// encode (a web canvas).
    pub encode: bool,
    /// An 8-bit target: dithered by one step where the pass allows it.
    pub dither: bool,
}

impl OutputEncode {
    /// The output of `format`: a float one ([`HDR_FORMAT`], the display
    /// pass after it encodes and dithers) as it is, an sRGB one dithered,
    /// any other 8-bit one encoded and dithered.
    pub fn of(format: wgpu::TextureFormat) -> OutputEncode {
        OutputEncode {
            encode: !(format.has_srgb_suffix() || format == HDR_FORMAT),
            dither: format != HDR_FORMAT,
        }
    }

    /// The output's override constants.
    pub fn constants(self) -> [(&'static str, f64); 2] {
        [
            ("OUTPUT_ENCODE", f64::from(u8::from(self.encode))),
            ("OUTPUT_DITHER", f64::from(u8::from(self.dither))),
        ]
    }
}

/// Owned descriptor for a fullscreen pass writing `encode`'s output
/// (fullscreen.wgsl `to_output`).
pub(crate) fn output_pipeline_desc(
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    encode: OutputEncode,
) -> crate::deferred::OwnedRenderPipelineDesc {
    fullscreen_pipeline_desc(
        label,
        module,
        entry,
        layout,
        format,
        None,
        &encode.constants(),
    )
}

/// [`fullscreen_pipeline`] writing `encode`'s output (fullscreen.wgsl
/// `to_output`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn output_pipeline(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    encode: OutputEncode,
) -> wgpu::RenderPipeline {
    output_pipeline_desc(label, module, entry, layout, format, encode).compile_sync(device)
}

/// Owned descriptor for one fullscreen triangle pass into `format`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fullscreen_pipeline_desc(
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    constants: &[(&str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    use std::borrow::Cow;
    crate::deferred::note(|| {
        if constants.is_empty() {
            format!("{label} vs/{entry}")
        } else {
            format!("{label} vs/{entry} {constants:?}")
        }
    });
    let overrides: Vec<(Cow<'static, str>, f64)> = constants
        .iter()
        .map(|&(k, v)| (Cow::Owned(k.to_string()), v))
        .collect();
    crate::deferred::OwnedRenderPipelineDesc {
        label: Cow::Owned(label.to_string()),
        layout: Some(layout.clone()),
        vertex_module: module.clone(),
        vertex_entry: Cow::Borrowed("vs"),
        vertex_buffers: Vec::new(),
        vertex_overrides: Vec::new(),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(crate::deferred::OwnedFragmentState {
            module: module.clone(),
            entry_point: Cow::Owned(entry.to_string()),
            overrides,
            targets: vec![Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn fullscreen_pipeline_with(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    constants: &[(&str, f64)],
) -> wgpu::RenderPipeline {
    fullscreen_pipeline_desc(label, module, entry, layout, format, blend, constants)
        .compile_sync(device)
}

/// [`fullscreen_pipeline`] made when a pass first sets it (deferred.rs).
pub(crate) fn deferred_fullscreen(
    device: &wgpu::Device,
    label: &'static str,
    module: &(impl AsModule + Clone + crate::deferred::Anywhere + 'static),
    entry: &'static str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> Deferred<wgpu::RenderPipeline> {
    let (module, layout) = (module.clone(), layout.clone());
    Deferred::from_render_desc_lazy(device, move || {
        fullscreen_pipeline_desc(label, module.module(), entry, &layout, format, blend, &[])
    })
}

/// Records one fullscreen pass into `target`.
pub(crate) fn fullscreen_pass(
    encoder: &mut crate::Encoder,
    label: &str,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    pipeline: Option<&wgpu::RenderPipeline>,
    bind_group: &wgpu::BindGroup,
) {
    // Fullscreen triangles overwrite every pixel when the pipeline is ready;
    // avoid redundant framebuffer clears while preserving Clear fallback for
    // deferred pipelines still compiling on frame 0.
    let load = match load {
        wgpu::LoadOp::Clear(_) if pipeline.is_some() => {
            // SAFETY: Pipeline is ready and fullscreen triangle overwrites every pixel of `target`.
            wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() })
        }
        other => other,
    };
    fullscreen_pass_exact(encoder, label, target, load, pipeline, bind_group);
}

/// Records one fullscreen pass into `target` without downgrading `LoadOp::Clear`
/// to `DontCare` (for author-written shaders that may `discard`).
pub(crate) fn fullscreen_pass_exact(
    encoder: &mut crate::Encoder,
    label: &str,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    pipeline: Option<&wgpu::RenderPipeline>,
    bind_group: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    // A pipeline not ready (a display frame, gpu/deferred.rs): the target
    // is only loaded or cleared.
    let Some(pipeline) = pipeline else { return };
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
}

/// The post pipelines and their fixed resources.
pub(crate) struct PostPasses {
    source_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    taa_layout: wgpu::BindGroupLayout,
    meter: Deferred<wgpu::RenderPipeline>,
    /// The raster histogram's source texture and meter parameters.
    meter_layout: wgpu::BindGroupLayout,
    /// The fragment meter's reductions ([`FramePass::Reduce`]): the grid
    /// into its bins, the bins into the metered texel (luminance.wgsl).
    reduce: [Deferred<wgpu::RenderPipeline>; 2],
    adapt_layout: wgpu::BindGroupLayout,
    adapt: Deferred<wgpu::RenderPipeline>,
    adapt_buffer: wgpu::Buffer,
    pub exposure: ExposureState,
    /// The light about each bright part of the frame, then spread
    /// ([`FramePass::Glare`]).
    glare: [Deferred<wgpu::RenderPipeline>; 2],
    prefilter: Deferred<wgpu::RenderPipeline>,
    down: Deferred<wgpu::RenderPipeline>,
    up: Deferred<wgpu::RenderPipeline>,
    tonemap: Deferred<wgpu::RenderPipeline>,
    taa: Option<Deferred<wgpu::RenderPipeline>>,
    /// The current-frame-only resolve when no history is valid yet.
    taa_fresh: Option<Deferred<wgpu::RenderPipeline>>,
    /// TAAU's moving tiles' group and passes: the farthest reach of what
    /// moves on its own in each tile, then the tiles within its reach
    /// (taa.wgsl `fs_moving_tiles`, `fs_moving_near`).
    taa_moving_layout: wgpu::BindGroupLayout,
    taa_moving: Option<[Deferred<wgpu::RenderPipeline>; 2]>,
    /// The view depth's resolve after TAA's (taa.wgsl `fs_resolve_depth`):
    /// its group (the uniform, the velocity, the view depth and the last
    /// resolve) and its pass.
    taa_depth_layout: wgpu::BindGroupLayout,
    taa_depth: Option<Deferred<wgpu::RenderPipeline>>,
    /// TAA/FSR sharpening strength (`RenderDesc::taa_sharpen`), fused into Tonemap CAS.
    pub taa_sharpen: f32,
    /// The tonemap into the chain's first target, for a frame with passes
    /// after it (FXAA, the stylisation chain), by whether the look is exact
    /// ([`PostPasses::chain_format`]); made on first use.
    tonemap_ldr: [Option<wgpu::RenderPipeline>; 2],
    /// The passes after the tonemap ([`chain_passes`]), each as (into the
    /// chain's next target, into the output), by pass and whether the look
    /// is exact; made on first use.
    chain: HashMap<(FramePass, bool), (wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    /// Whether this frame's look keeps exact colours (`ensure_chain`): its
    /// chain's targets are 8-bit and its output undithered.
    chain_exact: bool,
    stylise_layout: wgpu::BindGroupLayout,
    stylise_pl: wgpu::PipelineLayout,
    source_pl: wgpu::PipelineLayout,
    post_pl: wgpu::PipelineLayout,
    post_shader: crate::deferred::Module,
    stylise_shader: Option<wgpu::ShaderModule>,
    fxaa_shader: Option<wgpu::ShaderModule>,
    smaa: Option<smaa::Smaa>,
    output_format: wgpu::TextureFormat,
    /// The chain's targets under an exact look: [`LDR_FORMAT`], or
    /// [`HDR_FORMAT`] at an extended range.
    exact_chain_format: wgpu::TextureFormat,
    /// Format for alpha-free HDR post targets (the bloom chain):
    /// `Rg11b10Ufloat` when `Caps::RG11B10_RENDERABLE`, else `HDR_FORMAT`.
    pub rgb_hdr_format: wgpu::TextureFormat,
    /// `struct Stylise` (stylise.wgsl), written per frame.
    pub stylise_buffer: wgpu::Buffer,
    /// Repeats: the paint pass's canvas texture.
    repeat_sampler: wgpu::Sampler,
    /// The blue-noise dither's thresholds ([`crate::blue_noise`]).
    blue_noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// TAA's depth read: nearest at the pixel's centre, which reads exactly
    /// its texel (taa.wgsl `depth_sampler`).
    nearest_sampler: wgpu::Sampler,
    /// Black and clear: also the 2D light directions' placeholder (none).
    pub(crate) black: wgpu::TextureView,
    /// The fog of war's cells (`sight.rs`).
    pub(crate) sight: sight::SightTexture,
    /// The outlines' colours (`line_colors.rs`).
    pub(crate) line_colors: line_colors::LineColors,
    /// The identity 32³ grading LUT (bound when no grading is set).
    pub identity_lut: wgpu::TextureView,
    /// The table the tonemap samples while [`crate::ColorAdjust`] is on:
    /// the grading table and the adjustments baked together, with what it
    /// was baked from ([`PostPasses::bake_adjusted_lut`]); made on first use.
    adjusted_lut: Option<(AdjustedKey, wgpu::Texture, wgpu::TextureView)>,
    /// 1x1 placeholders: view depth at [`FAR_DEPTH`], white AO.
    pub far_depth: wgpu::TextureView,
    /// The object pass's "no instance" texel, bound where a frame has none.
    pub no_object: wgpu::TextureView,
    pub white: wgpu::TextureView,
    /// Neutral AO/contact array for views without screen-space effects.
    pub white_ao: wgpu::TextureView,
    /// The order-independent pass's mark in the reactive target
    /// (`reactive.rs`).
    pub oit_reactive: reactive::OitStamp,
    post_buffer: wgpu::Buffer,
    pub taa_buffer: wgpu::Buffer,
    fx_layout: wgpu::BindGroupLayout,
    pub fx_buffer: wgpu::Buffer,
    /// The effect passes' uniform after TAA ([`FramePass::after_taa`]): the
    /// same but sized to the post chain's frame, the output's under TAAU.
    pub fx_after_buffer: wgpu::Buffer,
    fx: HashMap<&'static str, Deferred<wgpu::RenderPipeline>>,
    /// The lens flare's passes (`flare.rs`).
    pub flare: FlarePasses,
    /// Rain on the camera's lens (`lens_rain.rs`).
    pub lens_rain: lens_rain::LensRainPasses,
    /// FSR 3.1's upscaler (`fsr.rs`): the `taa` pass's resolve when the
    /// frame's quality asks for it.
    pub fsr: fsr::FsrPasses,
    /// The contact shadows' compute passes (`contact.rs`).
    pub contact: contact::ContactPasses,
    /// The irradiance field gathered on the screen (`probe_light.rs`).
    pub probe_light: probe_light::ProbeLightPass,
    /// The same on the water's surface.
    pub water_light: probe_light::ProbeLightPass,
    /// The view depth's MIP chain's compute pass (`depth_mips.rs`).
    pub depth_mips: depth_mips::DepthMipsPass,
    /// Prefiltered colour MIP pyramid compute pass for SSGI (`depth_mips.rs`).
    pub color_mips: depth_mips::ColorMipsPass,
    /// The screen-space GI's denoiser and its history (`gi_denoise.rs`).
    pub gi_denoise: gi_denoise::GiDenoisePasses,
    /// Compute 256-bin luminance histogram auto-exposure (`exposure_hist.rs`).
    pub exposure_hist: exposure_hist::ExposureHistPass,
    /// The bloom chain in compute (`bloom_spd.rs`).
    pub bloom_spd: bloom_spd::BloomSpdPass,
}

/// A 3D RGBA8 LUT texture from a 32³ table.
pub(crate) fn lut_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    lut: &crate::ColorLut,
) -> wgpu::TextureView {
    let texture = new_lut_texture(device, "grading lut", lut.size);
    write_lut(queue, &texture, lut);
    texture.create_view(&Default::default())
}

/// An empty `size`³ RGBA8 LUT texture.
fn new_lut_texture(device: &wgpu::Device, label: &str, size: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: size,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Writes a table into a LUT texture of its size ([`lut_texture`]).
fn write_lut(queue: &wgpu::Queue, texture: &wgpu::Texture, lut: &crate::ColorLut) {
    crate::traffic::write_texture(
        queue,
        texture.as_image_copy(),
        &lut.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(lut.size * 4),
            rows_per_image: Some(lut.size),
        },
        texture.size(),
    );
}

/// What the adjusted table ([`PostPasses::bake_adjusted_lut`]) was baked
/// from: the adjustments and, with grading, the table's scene, slot and
/// revision and the intensity.
type AdjustedKey = (crate::ColorAdjust, Option<(u64, usize, u64, f32)>);

fn one_texel(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> wgpu::TextureView {
    texture_with_data(device, queue, 1, format, bytes)
}

/// A square `size` × `size` texture of `bytes`, sampled only.
pub(crate) fn texture_with_data(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: u32,
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("post data"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytes,
        )
        .create_view(&Default::default())
}

/// The full-resolution AO blur (fxpost_gather.wgsl): `fs_ao_blur` to the bit.
const AO_BLUR_GATHER: &str = "fs_ao_blur_gather";

/// The fullscreen effect passes of fxpost.wgsl: (entry point, target format).
const FX_PASSES: &[(&str, wgpu::TextureFormat)] = &[
    ("fs_gtao", AO_FORMAT),
    ("fs_ssao", AO_FORMAT),
    ("fs_ao_blur", AO_FORMAT),
    ("fs_ao_upsample", AO_FORMAT),
    ("fs_outline", HDR_FORMAT),
    ("fs_outline_seed", JFA_FORMAT),
    ("fs_jfa_16", JFA_FORMAT),
    ("fs_jfa_8", JFA_FORMAT),
    ("fs_jfa_4", JFA_FORMAT),
    ("fs_jfa_2", JFA_FORMAT),
    ("fs_jfa_1", JFA_FORMAT),
    ("fs_outline_wide", HDR_FORMAT),
    ("fs_dof_coc", HDR_FORMAT),
    ("fs_dof_blur", HDR_FORMAT),
    ("fs_dof_fill", HDR_FORMAT),
    ("fs_dof_composite", HDR_FORMAT),
    ("fs_motion_tile_x", MOTION_TILE_FORMAT),
    ("fs_motion_tile_y", MOTION_TILE_FORMAT),
    ("fs_motion_neighbor", MOTION_TILE_FORMAT),
    ("fs_motion_blur", HDR_FORMAT),
    ("fs_screen_blur", HDR_FORMAT),
    ("fs_zoom_fine", HDR_FORMAT),
    ("fs_zoom_middle", HDR_FORMAT),
    ("fs_zoom_coarse", HDR_FORMAT),
    ("fs_depth_bands", HDR_FORMAT),
    ("fs_depth_range", HDR_FORMAT),
    ("fs_depth_range_reduce", HDR_FORMAT),
    ("fs_sight", HDR_FORMAT),
    ("fs_ssgi", crate::ssgi::GI_FORMAT),
    ("fs_gi_blur", crate::ssgi::GI_FORMAT),
    ("fs_gi_upsample", crate::ssgi::GI_FORMAT),
    ("fs_gtao_bent", crate::ssgi::GI_FORMAT),
];

/// The current frame's weight in the TAA blend: 1 when there is no history.
pub(crate) fn taa_weight(history_valid: bool) -> f32 {
    if history_valid {
        TAA_CURRENT_WEIGHT
    } else {
        1.0
    }
}

/// A post pass's module: the fullscreen vertex stage and `body`.
pub(crate) fn fullscreen_source(body: &str) -> String {
    format!("{FULLSCREEN_WGSL}{body}")
}

/// The post passes' modules by label, as [`PostPasses::new`] compiles them.
pub(crate) fn post_sources() -> Vec<(&'static str, String)> {
    let fx = fx_source();
    [
        ("post", POST_WGSL),
        ("luminance", LUMINANCE_WGSL),
        ("exposure", EXPOSURE_WGSL),
        ("taa", TAA_WGSL),
        ("fxaa", FXAA_WGSL),
        ("smaa edges", smaa::EDGES),
        ("smaa weights", smaa::WEIGHTS),
        ("smaa blend", smaa::BLEND),
        ("display transfer", crate::display::TRANSFER),
        ("stylise", STYLISE_WGSL),
        ("fx post", fx.as_str()),
        ("lens flare", FLARE_WGSL),
        ("lens rain", lens_rain::DRAW_WGSL),
    ]
    .into_iter()
    .map(|(label, body)| (label, fullscreen_source(body)))
    .chain([
        ("contact", contact::source()),
        ("probe light", probe_light::source()),
        ("lens rain step", lens_rain::step_source()),
        ("depth mips", depth_mips::source()),
        ("color mips", depth_mips::color_source()),
        ("gi denoise", gi_denoise::source(false)),
        ("exposure hist", exposure_hist::source()),
        ("bloom spd", bloom_spd::source()),
        ("oit reactive", reactive::oit_source()),
    ])
    .collect()
}
