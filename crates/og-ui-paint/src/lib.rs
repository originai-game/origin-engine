//! The paint pass: og-ui's paint arena ([`og_draw::paint::Paint`]) drawn
//! with one uber shader (`shaders/ui_paint.wgsl`) and one pipeline, made
//! with the renderer: no UI pipeline is made after boot. The pass blends
//! sRGB-encoded values, as CSS does and as its components are designed
//! against: it draws in the output's plain format ([`encoded_format`]),
//! through the output itself, its plain view, or else a layer of its own
//! drawn over the output once ([`PaintRenderer::composite`]), blended in the
//! shader over a copy of what is behind it where the renderer owns the
//! target. The arena is
//! uploaded only when its generation, the target or a font's pages change;
//! a glyph quad is resolved against its font's pages then (its first page
//! with the glyph), and the quads draw in runs of one page each, in the
//! arena's order, where the UI's layer lies among the overlay's runs
//! (og-render's `OverlayFrame::ui_at`). A paint that only moved
//! transforms and opacities of the uploaded one
//! ([`og_draw::paint::Paint::same_quads_as`]) writes those tables and the
//! quads whose opacity moved, and resolves nothing. A quad's colour is
//! drawn at its entry of [`og_draw::paint::Paint::alphas`].
//!
//! A raster quad ([`PaintKind::Raster`]) reads the glyph atlas
//! ([`og_draw::glyphs::Atlas`]), whose pages are textures here: one made
//! when the atlas makes a page, and only the plots whose pixels changed
//! written each frame.
//!
//! A group ([`og_draw::paint::PaintGroup`]) is drawn offscreen: a filter
//! group's quads draw into a layer of its own (innermost first, a nested
//! group's composite in its parent's), [`FilterRunner`] runs its blur and
//! drop shadows over it, and its composite quad ([`PaintKind::Group`])
//! reads the result where it lands; a filter group whose quads stayed as
//! they were keeps its result across frames
//! ([`PaintRenderer::record_groups`]). A backdrop group ends the pass it is
//! drawn in where it stands: what is under it (the target as drawn so
//! far, or its group's layer) is captured, blurred and colour-filtered,
//! and its composite draws that under the element; a capture over an
//! opaque box of the paint keeps across frames while what is drawn over
//! that box up to it stays as it was ([`PaintRenderer::capture_keys`]).
//! Every layer and
//! filter pass is in the encoded values the paint blends in, as CSS
//! filters them.

/// A file of og-render's `shaders/` as the pass compiles it: the copy
/// og-render-data's build.rs wrote with its `//` comments removed.
macro_rules! wgsl {
    ($file:literal) => {
        include_str!(concat!(env!("OG_RENDER_SHADERS"), "/", $file))
    };
}

/// The files of a module that has no frame group, after the library every
/// shader may call (og-render-data's `LIBRARY_WGSL`), as one `const` text.
macro_rules! wgsl_library {
    ($($file:literal),+) => {
        concat!(wgsl!("hash.wgsl"), wgsl!("common.wgsl"), wgsl!("color.wgsl"), wgsl!("noise.wgsl"), $(wgsl!($file)),+)
    };
}

mod bloom;
pub mod filter;
mod material;
pub use bloom::source as bloom_source;

use bytemuck::{Pod, Zeroable};
use filter::{
    Capture, FilterRunner, Inputs, LayerInput, Source, UiFilter, UiFilterComposite, UiFilterInput,
    UiFilterOp, UiFilterPrimitive,
};
use og_draw::TextureHandle;
use og_draw::glyphs::{Atlas, GlyphTier, PLOT};
use og_draw::paint::{Paint, PaintEffect, PaintKind};
use og_gpu::data_texture::{DataTexture, data_entry};
use std::cell::RefCell;
use std::ops::Range;

/// The format of a group's layer and of every filter pass: linear, half
/// float, premultiplied.
pub const LAYER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The command encoder the pass records in: wgpu's, or a renderer's around
/// it (og-render's writes a frame's timestamps around each pass it begins).
pub trait Passes {
    /// `wgpu::CommandEncoder::begin_render_pass`.
    fn begin_render_pass<'e>(
        &'e mut self,
        desc: &wgpu::RenderPassDescriptor<'_>,
    ) -> wgpu::RenderPass<'e>;
    /// The encoder itself, for what is no pass (a copy).
    fn raw(&mut self) -> &mut wgpu::CommandEncoder;
}

impl Passes for wgpu::CommandEncoder {
    fn begin_render_pass<'e>(
        &'e mut self,
        desc: &wgpu::RenderPassDescriptor<'_>,
    ) -> wgpu::RenderPass<'e> {
        wgpu::CommandEncoder::begin_render_pass(self, desc)
    }
    fn raw(&mut self) -> &mut wgpu::CommandEncoder {
        self
    }
}

/// `struct PaintGpu` in ui_paint.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct PaintGpu {
    rect: [f32; 4],
    clip: [f32; 4],
    color: [f32; 4],
    uv: [f32; 4],
    r: [f32; 4],
    p: [f32; 4],
    k: [u32; 4],
    w: [f32; 4],
    /// x: its colour matrix's first row in `gradients` + 1, y: its
    /// rounded clip's (0 none).
    f: [u32; 4],
}

/// The largest side of a group's layer, device px (WebGPU's least
/// `maxTextureDimension2D`).
const LAYER_SIDE: i32 = 8192;

// ui_paint.wgsl `paint_quad` reads a quad as nine texels.
const _: () = assert!(std::mem::size_of::<PaintGpu>() == 9 * 16);

/// What a run binds as group 1: the white sprite (nothing samples it), a
/// font page, a texture's sprite group, or a page of a tier of the glyph
/// atlas (the paint pass's own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintBind {
    White,
    Texture(TextureHandle),
    Glyphs(u8, u16),
    /// A group's filtered layer or capture, by its index in this upload's
    /// layers (the pass's own).
    Group(u16),
}

/// What a draw list does in order: runs (of [`PaintRenderer::runs`]),
/// batched backdrop captures at a depth boundary, or a programmable blend
/// (`Overlay`, `SoftLight`, `ColorDodge`) over what was drawn so far.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    Runs(Range<usize>),
    /// Non-overlapping backdrop captures hoisted to one depth boundary: each
    /// inner `Vec<usize>` shares a single union half-res blur pyramid capture.
    Backdrops(Vec<Vec<usize>>),
    /// Programmable blend of filter group `usize` over the current target.
    Blend(usize),
}

/// A group this upload ([`og_draw::paint::PaintGroup`]): its rectangle
/// in device px (x0, y0, width, height; a filter group's layer, a
/// backdrop's capture), and for a filter group what draws into it.
struct GroupLayer {
    backdrop: bool,
    material: Option<og_draw::paint::PaintMaterial>,
    /// Programmable blend mode (`Overlay`, `SoftLight`, `ColorDodge`) when
    /// this filter group composites over the target using a shader blend pass.
    prog_blend: Option<og_draw::ui::UiBlend>,
    /// The GPU instance index of this group's composite quad in `self.gpu`,
    /// and the end of the instances it holds (a backdrop's: the next).
    quad_inst: u32,
    end_inst: u32,
    rect: [i32; 4],
    /// Alignment unit (power of two device px) required by the blur pyramid.
    unit: i32,
    /// The level a filter group's layer is drawn at: its rect halved that
    /// many times ([`filter::source_level`]).
    level: u32,
    steps: Vec<Step>,
    /// Its filter over what it filters; a backdrop's also over the pass's
    /// own layer drawn over the copy of the output under it.
    filter: UiFilter,
    filter_over: Option<UiFilter>,
}

/// A filter group's layer target, kept between frames.
struct LayerTarget {
    size: (u32, u32),
    view: wgpu::TextureView,
}

/// The work of a frame's groups: the filter passes, each group's
/// filtered result as group 1 of its composite (`None` while it could
/// not draw), its result texture view (for programmable blend passes),
/// and what binds a result (by its view).
struct Fx {
    filters: FilterRunner,
    materials: material::Materials,
    bloom: bloom::Bloom,
    results: Vec<Option<wgpu::BindGroup>>,
    views: Vec<Option<wgpu::TextureView>>,
    binds: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// Each filter group whose result still shows what it holds: drawn
    /// and filtered since its quads, the tables they read and its target
    /// last changed ([`PaintRenderer::record_groups`] keeps it), and what
    /// each was drawn from ([`PaintRenderer::print`]).
    kept: Vec<bool>,
    prints: Vec<u64>,
    /// The revisions of the images each filter group drew last frame
    /// ([`PaintRenderer::images_drawn`]).
    images: Vec<Option<u64>>,
    /// Pre-material subtree/filter cache per filter group so time-animated
    /// custom materials re-run only `materials.record(...)` instead of
    /// re-rasterizing the subtree and filter chain every frame.
    pre_material_kept: Vec<bool>,
    pre_material_views: Vec<Option<wgpu::TextureView>>,
    /// Each main-list backdrop lead's capture as last made, and whether it
    /// still shows what is under it this frame ([`Fx::kept`]'s rule for a
    /// backdrop: [`PaintRenderer::capture_keys`]).
    captures: Vec<Option<KeptCapture>>,
    capture_kept: Vec<bool>,
}

/// A backdrop's filtered capture kept between frames: what it was made
/// from ([`PaintRenderer::capture_keys`]), what it read (see
/// [`under_tag`]), its target and the binding of its composite.
struct KeptCapture {
    key: u64,
    under: u64,
    images: Vec<u64>,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// What a backdrop's capture is made from ([`PaintRenderer::capture_keys`]):
/// the quads, tables and filter, hashed; the groups drawn under it, whose
/// results it reads; and the textures of the images under it, which may
/// change with no change in the paint.
struct CaptureKey {
    key: u64,
    groups: Vec<usize>,
    images: Vec<TextureHandle>,
}

impl CaptureKey {
    /// Its images' revisions now ([`GroupCx::texture_revision`]); `None`
    /// when one is drawn on the GPU.
    fn images(&self, cx: &GroupCx<'_>) -> Option<Vec<u64>> {
        self.images
            .iter()
            .map(|&t| (cx.texture_revision)(t))
            .collect()
    }
}

/// What a capture reads from, for its kept result: which target, and
/// its size.
fn under_tag(under: &Under<'_>) -> u64 {
    match *under {
        Under::Target(_, (w, h)) => 1 | u64::from(w) << 2 | u64::from(h) << 33,
        Under::Layer(over) => 2 | u64::from(over) << 2,
        Under::None => 0,
    }
}

/// What the main draw's backdrops read: the target itself (its view,
/// readable as a texture, of `size` device px), or the pass's own layer
/// drawn over its copy of the output when it made one ([`Under::Layer`]
/// with `true`), or nothing (a backdrop draws nothing).
pub enum Under<'a> {
    Target(&'a wgpu::TextureView, (u32, u32)),
    Layer(bool),
    None,
}

/// What a group's draw reads from the renderer: a run's group 1 (a font
/// page or texture), and the sprites' layout and sampler that bind a
/// result to a composite.
pub struct GroupCx<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub group1: &'a dyn Fn(PaintBind) -> &'a wgpu::BindGroup,
    pub layout: &'a wgpu::BindGroupLayout,
    pub sampler: &'a wgpu::Sampler,
    pub materials: &'a [og_render_data::ui::UiMaterialShader],
    pub time: f32,
    /// How many times a texture was replaced; `None` for one drawn on the
    /// GPU (a render target, a video), which changes every frame.
    pub texture_revision: &'a dyn Fn(TextureHandle) -> Option<u64>,
    /// Resolves a [`TextureHandle`] to its GPU [`wgpu::TextureView`] for
    /// filter-graph image inputs (e.g. [`PaintEffect::TextureMask`]).
    pub texture_view: &'a dyn Fn(TextureHandle) -> Option<wgpu::TextureView>,
}

/// A page of the glyph atlas on the GPU.
struct GlyphPage {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    /// What binds it for a world or overlay text's glyphs: a field page
    /// with its range and side (the sprite shaders' `msdf`), a colour page
    /// as a plain sprite texture; none for a coverage page.
    drawn: Option<wgpu::BindGroup>,
    /// Each plot's revision as last written.
    written: Vec<u32>,
}

/// Consecutive instances drawn with one group 1 and one blend mode bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintRun {
    pub bind: PaintBind,
    pub blend: u8,
    pub first: u32,
    pub count: u32,
}

/// What an upload was made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Uploaded {
    generation: u64,
    revisions: u64,
    width: u32,
    height: u32,
    /// The glyph atlas's pages on the GPU, by tier.
    glyph_pages: [u32; 3],
}

/// The pass's own target for an output it cannot blend in.
struct Layer {
    size: (u32, u32),
    view: wgpu::TextureView,
    /// The layer as group 1 of the composite.
    group: wgpu::BindGroup,
    /// What the layer is drawn over, copied from the target in the
    /// output's format before the composite, and as its group 2.
    behind: wgpu::Texture,
    behind_view: wgpu::TextureView,
    behind_group: wgpu::BindGroup,
}

/// The format the paint pass draws in for an output in `output`: one whose
/// stored value is the encoded one the shader returns. An sRGB output's
/// plain format, and eight bits for a float output.
pub fn encoded_format(output: wgpu::TextureFormat) -> wgpu::TextureFormat {
    if output == og_gpu::HDR_FORMAT {
        wgpu::TextureFormat::Rgba8Unorm
    } else {
        output.remove_srgb_suffix()
    }
}

/// Programmable blend mode for a non-backdrop UI [`PaintGroup`]: `Multiply`
/// (exact W3C premultiplied multiply over transparent layers and the 3D scene)
/// and all W3C separable & non-separable modes (`Overlay` through `Luminosity`).
fn group_prog_blend(blend_raw: u8) -> Option<og_draw::ui::UiBlend> {
    use og_draw::ui::UiBlend as B;
    match blend_raw {
        3 => Some(B::Multiply),
        4 => Some(B::Overlay),
        5 => Some(B::SoftLight),
        6 => Some(B::ColorDodge),
        7 => Some(B::Darken),
        8 => Some(B::Lighten),
        9 => Some(B::ColorBurn),
        10 => Some(B::HardLight),
        11 => Some(B::Difference),
        12 => Some(B::Exclusion),
        13 => Some(B::Hue),
        14 => Some(B::Saturation),
        15 => Some(B::Color),
        16 => Some(B::Luminosity),
        _ => None,
    }
}

/// The hardware blend state for [`og_draw::paint::PaintBlend`] (`0` normal,
/// `1` add, `2` screen, `3` source-atop hardware multiply for ungrouped
/// particles; UI `mix-blend-multiply` groups use exact programmable
/// [`UiBlend::Multiply`] via [`group_prog_blend`] and `blend_over`). Screen
/// and multiply pair with `fs_paint`'s alpha-weighted output so `a = 0` is a
/// no-op.
fn blend_state(mode: u8) -> wgpu::BlendState {
    let alpha = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    match mode {
        1 => wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha,
        },
        2 => wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrc,
                operation: wgpu::BlendOperation::Add,
            },
            alpha,
        },
        3 => wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        },
        _ => wgpu::BlendState::ALPHA_BLENDING,
    }
}

pub struct PaintRenderer {
    format: wgpu::TextureFormat,
    output_format: wgpu::TextureFormat,
    /// One pipeline per [`og_draw::paint::PaintBlend`] mode (`[0]` started at
    /// boot; `[1..=3]` started on first use).
    pipelines: [og_gpu::deferred::Deferred<wgpu::RenderPipeline>; 4],
    /// Draws the layer over an output that is not in `format`: blended by
    /// the output, and over a copy of what is behind it, in encoded values.
    composite: Option<(
        og_gpu::deferred::Deferred<wgpu::RenderPipeline>,
        og_gpu::deferred::Deferred<wgpu::RenderPipeline>,
    )>,
    layer: Option<Layer>,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    /// Whether the uniform holds the preblend table yet (written once,
    /// behind the frame's floats).
    preblend: bool,
    /// Whether the device supports vertex-stage storage buffers, allowing
    /// `vs_paint` to read `quads_fs` directly and skip uploading `quads`.
    vertex_storage: bool,
    /// Last uploaded frame uniform header (12 floats), avoiding redundant
    /// `write_buffer` on unchanged frames.
    last_uniform: Option<[f32; 12]>,
    /// Shadow copy of uploaded `PaintGpu` quads for dirty-range diffing.
    prev_gpu: Vec<PaintGpu>,
    /// Reusable scratch buffer for glyph plot row packing during uploads.
    glyph_row_scratch: Vec<u8>,
    /// Last uploaded uniform header per layer frame buffer.
    layer_uniforms: Vec<Option<[f32; 12]>>,
    /// The quads and the transforms, data textures (data_texture.rs) the
    /// vertex stage reads; `quads_fs` mirrors `quads` for fragment storage reads.
    quads: DataTexture,
    quads_fs: wgpu::Buffer,
    gradients: wgpu::Buffer,
    stops: wgpu::Buffer,
    transforms: DataTexture,
    group: Option<wgpu::BindGroup>,
    uploaded: Option<Uploaded>,
    /// The serial of the paint whose quads are uploaded
    /// ([`Paint::same_quads_as`]), and the transforms and opacities as
    /// last written.
    quads_of: Option<u64>,
    transform_rows: Vec<[f32; 8]>,
    alphas: Vec<f32>,
    /// The four-colour borders' first stops and opacities, which their
    /// stops' rows are drawn times.
    stop_fades: Vec<(u32, f32)>,
    /// The glyph atlas's pages by tier, what binds one, and the atlas
    /// (its id) and revision they were last written from.
    glyph_pages: [Vec<GlyphPage>; 3],
    glyph_sides: [u32; 3],
    glyph_layout: wgpu::BindGroupLayout,
    glyph_sampler: wgpu::Sampler,
    glyphs_of: Option<(u64, u64)>,
    gpu: Vec<PaintGpu>,
    gradient_rows: Vec<[f32; 4]>,
    stop_rows: Vec<[f32; 4]>,
    /// Every draw list's runs: the main list's and each group's.
    pub runs: Vec<PaintRun>,
    /// Glyphs no page of their font has (yet).
    pub missing: u32,
    /// The pass in a group's layer (in the filter passes' format), per blend
    /// mode, asked for when a paint first has a group using that mode.
    layer_pipelines: [og_gpu::deferred::Deferred<wgpu::RenderPipeline>; 4],
    /// This upload's groups, each group's (by its index in the paint),
    /// the main list, the filter groups' layers in the order they draw
    /// (innermost first), each quad's first instance and each instance's
    /// group 1 (`None`: it samples nothing) and blend mode.
    layers: Vec<GroupLayer>,
    layer_of: Vec<Option<usize>>,
    main: Vec<Step>,
    order: Vec<usize>,
    at: Vec<u32>,
    binds: Vec<Option<PaintBind>>,
    blends: Vec<u8>,
    used_blends: [bool; 4],
    /// A filter group's layer target, frame uniform and group 0, by layer.
    targets: Vec<Option<LayerTarget>>,
    frames: Vec<wgpu::Buffer>,
    layer_groups: Vec<Option<wgpu::BindGroup>>,
    /// What a filter pass binds that it does not read.
    blank: wgpu::TextureView,
    /// 1x1 `R32Float` fallback scene depth (`1e9` = far, never occludes).
    far_depth: wgpu::TextureView,
    far_depth_init: bool,
    /// Active scene linear depth view (`GraphTarget::LinDepth`) when provided.
    scene_depth: Option<wgpu::TextureView>,
    /// Full output target size in device pixels, as last uploaded.
    screen_size: (u32, u32),
    /// Whether the uploaded main list contains any glowing quads (`glow-*`).
    has_glow: bool,
    /// Subset of main-list runs containing only glowing instances.
    glow_runs: Vec<PaintRun>,
    /// Device px a CSS px, as last uploaded.
    scale: f32,
    /// Each main-list backdrop's batch lead, and for a lead whose capture
    /// can be kept ([`Self::capture_keys`]) what it captures, hashed, and
    /// the groups drawn under it whose results it reads.
    lead_of: Vec<Option<usize>>,
    capture_keys: Vec<Option<CaptureKey>>,
    fx: RefCell<Fx>,
}

/// The frame's twelve floats (`output`, `extra`, `screen`), then the preblend table.
const UNIFORM_SIZE: u64 = 48 + PREBLEND_TABLE as u64;

/// Skia's mask gamma tables (third_party/skia-mask-gamma), one row of 256
/// per luminance class.
const PREBLEND_TABLE: usize = 8 * 256;

/// Skia's text preblend with Chrome on Linux's gamma (1.2) and contrast
/// (0.2), ported from `SkTMaskGamma`: for each of eight ink luminances
/// (`sk_t_scale255<3>`), the coverage a glyph is drawn with for each
/// coverage it has, so that blending it as is gives the ink the weight
/// Skia's text has. Row `l >> 5` serves an ink of luminance `l`
/// (`computeLuminance` at gamma 1.2, in 8 bits).
fn preblend_table() -> [u8; PREBLEND_TABLE] {
    // Physically calibrated game-UI gamma (1.75) and light contrast boost (0.12)
    // so white-on-dark HUD text retains natural stroke weight instead of losing
    // 45% linear luminance and dark-on-light text does not bloat.
    const GAMMA: f32 = 1.75;
    const CONTRAST: f32 = 0.12;
    let mut table = [0; PREBLEND_TABLE];
    for (row, lut) in table.chunks_mut(256).enumerate() {
        let base = (row as u32) << 5;
        let src = (base | base >> 3 | base >> 6) as f32 / 255.0;
        let lin_src = src.powf(GAMMA);
        let dst = 1.0 - src;
        let lin_dst = dst.powf(GAMMA);
        // Contrast tapers off to nothing as the ink nears white.
        let contrast = CONTRAST * lin_dst;
        for (i, out) in lut.iter_mut().enumerate() {
            let raw = i as f32 / 255.0;
            let srca = raw + (1.0 - raw) * contrast * raw;
            let result = if (src - dst).abs() < 1.0 / 256.0 {
                srca
            } else {
                let lin_out = lin_src * srca + (1.0 - srca) * lin_dst;
                (lin_out.powf(1.0 / GAMMA) - dst) / (src - dst)
            };
            *out = (255.0 * result + 0.5).floor().clamp(0.0, 255.0) as u8;
        }
    }
    table
}

/// The preblend table row (0..7) for a linear ink colour `rgb`, matching
/// `preblend_table`'s gamma calibration (top 3 bits of 8).
fn preblend_row(rgb: [f32; 3]) -> u32 {
    let s = rgb.map(|v| og_core::color::linear_to_srgb(v).clamp(0.0, 1.0).powf(1.75));
    let luma = s[0] * 0.2126 + s[1] * 0.7152 + s[2] * 0.0722;
    (((luma.powf(1.0 / 1.75) * 255.0).round() as u32) >> 5).min(7)
}

/// Its module: the library every shader may call, then ui_paint.wgsl.
pub fn source() -> String {
    source_with(false)
}

/// Paint shader source tailored to `vertex_storage`: when true, `vs_paint`
/// reads `quads_fs` directly instead of the fallback `quads` data texture.
pub fn source_with(vertex_storage: bool) -> String {
    let base = format!("{}{}", og_render_data::LIBRARY_WGSL, wgsl!("ui_paint.wgsl"));
    if !vertex_storage {
        return base;
    }
    const TEX_LOADS: &str = concat!(
        "fn vs_quad_rect(ii: u32) -> vec4<f32> { return bitcast<vec4<f32>>(textureLoad(quads, data_at(ii * 9u), 0)); }\n",
        "fn vs_quad_uv(ii: u32) -> vec4<f32> { return bitcast<vec4<f32>>(textureLoad(quads, data_at(ii * 9u + 3u), 0)); }\n",
        "fn vs_quad_p(ii: u32) -> vec4<f32> { return bitcast<vec4<f32>>(textureLoad(quads, data_at(ii * 9u + 5u), 0)); }\n",
        "fn vs_quad_k(ii: u32) -> vec4<u32> { return textureLoad(quads, data_at(ii * 9u + 6u), 0); }"
    );
    const STORAGE_LOADS: &str = concat!(
        "fn vs_quad_rect(ii: u32) -> vec4<f32> { return quads_fs[ii].rect; }\n",
        "fn vs_quad_uv(ii: u32) -> vec4<f32> { return quads_fs[ii].uv; }\n",
        "fn vs_quad_p(ii: u32) -> vec4<f32> { return quads_fs[ii].p; }\n",
        "fn vs_quad_k(ii: u32) -> vec4<u32> { return quads_fs[ii].k; }"
    );
    debug_assert!(
        base.contains(TEX_LOADS),
        "ui_paint.wgsl vertex quad load helpers changed"
    );
    base.replacen(TEX_LOADS, STORAGE_LOADS, 1)
}

fn buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    og_gpu::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some(label),
            size: size.max(256),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

/// Whether `q` paints every pixel of `area` (x0, y0, x1, y1, CSS px)
/// opaque: a solid box, or a gradient's whose stops are all opaque,
/// untransformed, cut by nothing but its clip, at full opacity and normal
/// blend (its corners left out, whatever their shape).
fn covers(paint: &Paint, q: &og_draw::paint::PaintQuad, area: [f32; 4]) -> bool {
    let fade = paint.alphas.get(q.alpha as usize).copied().unwrap_or(1.0);
    let plain = q.xf == 0
        || paint
            .transforms
            .get(q.xf as usize)
            .is_some_and(|t| *t == og_draw::paint::IDENTITY);
    let filled = match q.kind {
        k if k == PaintKind::Solid as u32 => true,
        k if k == PaintKind::Gradient as u32 => {
            paint.gradients.get(q.a as usize).is_some_and(|g| {
                let stops = g.first as usize..(g.first + g.count) as usize;
                g.count > 0
                    && paint
                        .stops
                        .get(stops)
                        .is_some_and(|s| s.iter().all(|s| s.color[3] >= 1.0))
            })
        }
        _ => false,
    };
    if !(filled
        && plain
        && q.color[3] >= 1.0
        && fade >= 1.0
        && q.mask == 0
        && q.filter == 0
        && q.round == 0
        && q.blend == 0
        && q.wipe[0] == 0.0)
    {
        return false;
    }
    let corner = q.radius.iter().fold(0.0f32, |a, &r| a.max(r));
    let [x, y, w, h] = q.rect;
    let [cx0, cy0, cx1, cy1] = q.clip;
    (x + corner).max(cx0) <= area[0]
        && (y + corner).max(cy0) <= area[1]
        && (x + w - corner).min(cx1) >= area[2]
        && (y + h - corner).min(cy1) >= area[3]
}

/// Group `g`'s rectangle in device px at `scale` (x0, y0, width, height),
/// its composite being `q`: a filter group's layer, its composite's rect
/// rounded out; a backdrop's capture, its box on the screen (through its
/// transform) inside its clip, grown by its blur's reach (what the blur
/// at its edge reads), rounded out. `None` when it shows nothing.
fn group_rect(
    paint: &Paint,
    g: &og_draw::paint::PaintGroup,
    q: &og_draw::paint::PaintQuad,
    scale: f32,
) -> Option<[i32; 4]> {
    let [x, y, w, h] = q.rect;
    let [x0, y0, x1, y1] = if g.backdrop {
        let at = |xf: u32| {
            paint
                .transforms
                .get(xf as usize)
                .copied()
                .unwrap_or(og_draw::paint::IDENTITY)
        };
        let m = at(q.xf);
        let bound = og_draw::paint::transform_bounds(&m, [x, y, x + w, y + h])?;
        let clip = q.clip;
        let [ga, gb, gc, gd, ..] = at(g.xf);
        let axis = ga.hypot(gb).max(gc.hypot(gd));
        let reach: f32 = paint.effects[g.first as usize..(g.first + g.count) as usize]
            .iter()
            .map(|f| match *f {
                PaintEffect::Blur(sigma) => 3.0 * sigma * axis,
                _ => 0.0,
            })
            .sum();
        [
            bound[0].max(clip[0]).max(0.0) - reach,
            bound[1].max(clip[1]).max(0.0) - reach,
            bound[2].min(clip[2]).min(paint.width) + reach,
            bound[3].min(clip[3]).min(paint.height) + reach,
        ]
    } else {
        [x, y, x + w, y + h]
    };
    let (dx0, dy0) = ((x0 * scale).floor(), (y0 * scale).floor());
    let (dx1, dy1) = ((x1 * scale).ceil(), (y1 * scale).ceil());
    if !(dx0 < dx1 && dy0 < dy1) {
        return None;
    }
    let (dw, dh) = (dx1 - dx0, dy1 - dy0);
    Some([
        dx0 as i32,
        dy0 as i32,
        (dw as i32).min(LAYER_SIDE),
        (dh as i32).min(LAYER_SIDE),
    ])
}

/// The filter that does `effects` in the space `space` (an element's
/// transform), on encoded, premultiplied values as the paint blends:
/// each step reads the last one's result (the first reads `from`); a
/// drop shadow is its input's alpha blurred, moved and flooded, under
/// its input. `matrices` are the paint's colour matrices.
fn filter_of(
    effects: &[PaintEffect],
    matrices: &[og_draw::paint::ColorMatrix],
    space: [f32; 8],
    mut primitives: Vec<UiFilterPrimitive>,
    from: UiFilterInput,
) -> UiFilter {
    let everywhere = [-1.0e9, -1.0e9, 2.0e9, 2.0e9];
    let mut input = from;
    let push = |primitives: &mut Vec<UiFilterPrimitive>, op, inputs| {
        primitives.push(UiFilterPrimitive {
            op,
            inputs,
            subregion: everywhere,
            srgb: false,
        });
        UiFilterInput::Result(primitives.len() as u32 - 1)
    };
    let source = UiFilterInput::Source;
    for f in effects {
        input = match *f {
            PaintEffect::Blur(sigma) => push(
                &mut primitives,
                UiFilterOp::Blur {
                    std_dev: [sigma; 2],
                },
                [input, source],
            ),
            PaintEffect::DropShadow {
                offset,
                sigma,
                color,
            } => {
                let [r, g, b, a] = color;
                let encoded = [r, g, b].map(og_core::color::linear_to_srgb);
                push(
                    &mut primitives,
                    UiFilterOp::DropShadow {
                        std_dev: [sigma; 2],
                        d: offset,
                        color: [encoded[0], encoded[1], encoded[2], a],
                    },
                    [input, input],
                )
            }
            PaintEffect::Matrix(k) => {
                let Some(m) = matrices.get(k as usize) else {
                    continue;
                };
                let mut rows = [0.0; 20];
                for r in 0..4 {
                    rows[r * 5..r * 5 + 4].copy_from_slice(&m[r]);
                    rows[r * 5 + 4] = m[4][r];
                }
                push(
                    &mut primitives,
                    UiFilterOp::ColorMatrix(rows),
                    [input, source],
                )
            }
            PaintEffect::TextureMask { texture, uv, rect } => {
                let img = push(
                    &mut primitives,
                    UiFilterOp::Image { texture, uv, rect },
                    [source, source],
                );
                push(
                    &mut primitives,
                    UiFilterOp::Composite {
                        op: UiFilterComposite::In,
                        k: [0.0; 4],
                    },
                    [input, img],
                )
            }
        };
    }
    let [a, b, c, d, e, f, _, _] = space;
    UiFilter {
        primitives,
        space: [a, b, c, d, e, f],
    }
}

// Premultiplied interpolation preserves a single visible colour. Keep short
// linear fades in the quad so full-screen scrims need no stop-buffer reads.
fn pack_fade(g: &mut PaintGpu, paint: &Paint) {
    g.k[2] = 0;
    let Some(ramp) = paint.gradients.get(g.k[1] as usize) else {
        return;
    };
    if ramp.shape != og_draw::paint::GRADIENT_LINEAR || !(2..=3).contains(&ramp.count) {
        return;
    }
    let start = ramp.first as usize;
    let Some(stops) = paint.stops.get(start..start + ramp.count as usize) else {
        return;
    };
    let first = stops[0];
    let mid = stops[1];
    let last = stops[stops.len() - 1];
    if first.offset != 0.0
        || last.offset != 1.0
        || !(1e-6..=1.0).contains(&mid.offset)
        || (stops.len() == 3 && mid.offset > 1.0 - 1e-6)
    {
        return;
    }
    let Some(ink) = stops.iter().find(|s| s.color[3] != 0.0) else {
        return;
    };
    let [red, green, blue, _] = ink.color;
    let rgb = [red, green, blue];
    if !rgb.iter().all(|c| (0.0..=1.0).contains(c))
        || stops
            .iter()
            .any(|s| s.color[3] != 0.0 && s.color[..3] != rgb)
    {
        return;
    }
    g.color[..3].copy_from_slice(&rgb.map(og_core::color::linear_to_srgb));
    g.k[2] = mid.offset.to_bits();
    g.p = [ramp.angle, first.color[3], mid.color[3], last.color[3]];
}

/// Instance `g` of quad `q` at the opacity `fade` of its entry of
/// [`Paint::alphas`]: its colour's alpha, and a border's side colour's.
fn faded(g: &mut PaintGpu, q: &og_draw::paint::PaintQuad, fade: f32) {
    g.color[3] = q.color[3] * fade;
    if q.kind == PaintKind::Border as u32 || q.kind == PaintKind::Path as u32 {
        g.uv[3] = q.uv[3] * fade;
    }
}

/// Writes `rows` to `buffer`, growing it (to the next power of two)
/// when they do not fit; whether it grew.
fn write<T: Pod>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &mut wgpu::Buffer,
    label: &str,
    rows: &[T],
) -> bool {
    let bytes: &[u8] = bytemuck::cast_slice(rows);
    let grew = bytes.len() as u64 > buffer.size();
    if grew {
        *buffer = self::buffer(device, label, (bytes.len() as u64).next_power_of_two());
    }
    if !bytes.is_empty() {
        og_gpu::traffic::write_buffer(queue, buffer, 0, bytes);
    }
    grew
}

impl PaintRenderer {
    /// Its pipelines, made now, and its buffers.
    pub fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        sprite_layout: &wgpu::BindGroupLayout,
    ) -> PaintRenderer {
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let vertex_storage = device.limits().max_storage_buffers_in_vertex_stage > 0;
        let storage = wgpu::BufferBindingType::Storage { read_only: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui paint"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    wgpu::BufferBindingType::Uniform,
                ),
                data_entry(1, wgpu::ShaderStages::VERTEX, true),
                entry(2, wgpu::ShaderStages::FRAGMENT, storage),
                entry(3, wgpu::ShaderStages::FRAGMENT, storage),
                data_entry(4, wgpu::ShaderStages::VERTEX, false),
                entry(
                    5,
                    if vertex_storage {
                        wgpu::ShaderStages::VERTEX_FRAGMENT
                    } else {
                        wgpu::ShaderStages::FRAGMENT
                    },
                    storage,
                ),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui paint"),
            bind_group_layouts: &[Some(&layout), Some(sprite_layout)],
            immediate_size: 0,
        });
        let module = og_gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ui paint"),
                source: wgpu::ShaderSource::Wgsl(source_with(vertex_storage).into()),
            },
        );
        // Entries of the pipeline cache (gpu/deferred.rs), asked for now.
        let pipeline = |format,
                        pl: &wgpu::PipelineLayout,
                        blend,
                        vertex: &'static str,
                        fragment: &'static str| {
            let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
            og_gpu::deferred::Deferred::anywhere(move || {
                let device = &device;
                og_gpu::traffic::create_render_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("ui paint"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some(vertex),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some(fragment),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: og_gpu::pipeline_cache::of(device).as_ref(),
                    },
                )
            })
        };
        let format = encoded_format(output_format);
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        // The composite over a copy of what is behind it: the same groups,
        // and the copy as group 2.
        let over_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui paint over"),
            bind_group_layouts: &[Some(&layout), Some(sprite_layout), Some(sprite_layout)],
            immediate_size: 0,
        });
        let pipelines = std::array::from_fn(|m| {
            pipeline(
                format,
                &pl,
                Some(blend_state(m as u8)),
                "vs_paint",
                "fs_paint",
            )
        });
        let composite = (format != output_format).then(|| {
            (
                pipeline(output_format, &pl, blend, "vs_layer", "fs_layer"),
                pipeline(output_format, &over_pl, None, "vs_layer", "fs_layer_over"),
            )
        });
        // A layer stores premultiplied values: what it draws over is
        // transparent, so blending as alpha leaves them so.
        let layer_pipelines = std::array::from_fn(|m| {
            pipeline(
                LAYER_FORMAT,
                &pl,
                Some(blend_state(m as u8)),
                "vs_paint",
                "fs_paint",
            )
        });
        let filters = FilterRunner::new(device);
        // Only the native pool holds background jobs until the second
        // frame. On WebGPU they block the play gate; upload and upload_layers
        // start just the blends and filters present in the paint list.
        #[cfg(not(target_arch = "wasm32"))]
        {
            for p in pipelines[1..].iter().chain(&layer_pipelines) {
                p.start_at(og_gpu::deferred::Priority::Background);
            }
            filters.warm_in_background();
        }
        let blank = og_gpu::target_texture(
            device,
            "ui paint blank",
            1,
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let far_depth = og_gpu::target_texture(
            device,
            "ui paint far depth",
            1,
            1,
            wgpu::TextureFormat::R32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        )
        .create_view(&Default::default());
        let bloom = bloom::Bloom::new(device, &module, &pl, format);
        PaintRenderer {
            format,
            output_format,
            pipelines,
            composite,
            layer: None,
            layout,
            uniform: og_gpu::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("ui paint frame"),
                    size: UNIFORM_SIZE,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            preblend: false,
            vertex_storage,
            last_uniform: None,
            prev_gpu: Vec::new(),
            glyph_row_scratch: Vec::new(),
            layer_uniforms: Vec::new(),
            quads: DataTexture::new(
                device,
                "ui paint quads",
                wgpu::TextureFormat::Rgba32Uint,
                1,
                wgpu::TextureUsages::COPY_DST,
            ),
            quads_fs: buffer(device, "ui paint quads fs", 0),
            gradients: buffer(device, "ui paint gradients", 0),
            stops: buffer(device, "ui paint stops", 0),
            transforms: DataTexture::new(
                device,
                "ui paint transforms",
                wgpu::TextureFormat::Rgba32Float,
                1,
                wgpu::TextureUsages::COPY_DST,
            ),
            group: None,
            uploaded: None,
            quads_of: None,
            transform_rows: Vec::new(),
            alphas: Vec::new(),
            stop_fades: Vec::new(),
            glyph_pages: Default::default(),
            glyph_sides: [0; 3],
            glyph_layout: sprite_layout.clone(),
            // A raster drawn at its own size on whole pixels samples its
            // texels' centres, so filtering changes nothing there; a
            // distance field is filtered.
            glyph_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ui paint glyphs"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            glyphs_of: None,
            gpu: Vec::new(),
            gradient_rows: Vec::new(),
            stop_rows: Vec::new(),
            runs: Vec::new(),
            missing: 0,
            layer_pipelines,
            layers: Vec::new(),
            layer_of: Vec::new(),
            lead_of: Vec::new(),
            capture_keys: Vec::new(),
            main: Vec::new(),
            order: Vec::new(),
            at: Vec::new(),
            binds: Vec::new(),
            blends: Vec::new(),
            used_blends: [true, false, false, false],
            targets: Vec::new(),
            frames: Vec::new(),
            layer_groups: Vec::new(),
            blank,
            far_depth,
            far_depth_init: false,
            scene_depth: None,
            screen_size: (0, 0),
            has_glow: false,
            glow_runs: Vec::new(),
            scale: 1.0,
            fx: RefCell::new(Fx {
                filters,
                materials: material::Materials::default(),
                bloom,
                results: Vec::new(),
                views: Vec::new(),
                binds: Vec::new(),
                kept: Vec::new(),
                prints: Vec::new(),
                images: Vec::new(),
                pre_material_kept: Vec::new(),
                pre_material_views: Vec::new(),
                captures: Vec::new(),
                capture_kept: Vec::new(),
            }),
        }
    }

    /// Start the common paint pipeline before uploading assets can queue
    /// unrelated work on the browser's compiler.
    pub fn start_paint(&self) {
        og_gpu::deferred::Start::start(&self.pipelines[0]);
        if let Some((blended, behind)) = &self.composite {
            og_gpu::deferred::Start::start(blended);
            og_gpu::deferred::Start::start(behind);
        }
    }

    /// Start what a group that fades is drawn with, before one does.
    pub fn start_fade(&self) {
        og_gpu::deferred::Start::start(&self.layer_pipelines[0]);
        self.fx.borrow().filters.warm();
    }

    /// Asks for the pipelines of `materials` (the scene's UI materials) it
    /// has not made, in the background: a pack loads its materials before
    /// a page draws through them. A material is drawn over a layer, so the
    /// layers' paint pipeline is asked for with them.
    pub fn warm_materials(
        &self,
        device: &wgpu::Device,
        materials: &[og_render_data::ui::UiMaterialShader],
    ) {
        if !materials.is_empty() {
            og_gpu::deferred::Start::start(&self.layer_pipelines[0]);
        }
        self.fx.borrow_mut().materials.warm(device, materials);
    }

    /// Sets the scene linear depth view (`R32Float`, view-space distance in
    /// world units) sampled by `ROUND_DEPTH` clips for per-pixel diegetic UI
    /// occlusion. Rebuilds group 0 only when the view changes.
    pub fn set_scene_depth(&mut self, device: &wgpu::Device, view: Option<&wgpu::TextureView>) {
        if self.scene_depth.as_ref() == view {
            return;
        }
        self.scene_depth = view.cloned();
        self.fx.get_mut().bloom.invalidate_group0();
        if self.group.is_some() {
            self.group = Some(self.group0(device, &self.uniform));
            for k in 0..self.layer_groups.len() {
                if self.layer_groups[k].is_some()
                    && let Some(buf) = self.frames.get(k)
                {
                    let g = self.group0(device, buf);
                    self.layer_groups[k] = Some(g);
                }
            }
        }
    }

    /// Uploads `paint` for an output of `width`×`height` device pixels
    /// and the plots of `glyphs` whose pixels changed, when it or the
    /// target changed since the last upload (only its transforms,
    /// opacities and the quads they fade when it shares the uploaded
    /// one's quads), and the frame uniform.
    #[allow(clippy::too_many_arguments)]
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        paint: &Paint,
        glyphs: &Atlas,
        texture: impl Fn(TextureHandle) -> bool,
        revisions: u64,
        (width, height): (u32, u32),
    ) {
        if !self.far_depth_init {
            self.far_depth_init = true;
            let far: [f32; 1] = [1.0e9];
            og_gpu::traffic::write_texture(
                queue,
                self.far_depth.texture().as_image_copy(),
                bytemuck::cast_slice(&far),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
        }
        let scale = if paint.height > 0.0 {
            height as f32 / paint.height
        } else {
            1.0
        };
        let u: [f32; 12] = [
            width as f32,
            height as f32,
            scale,
            0.0,
            og_gpu::dither_step(self.format),
            0.0,
            0.0,
            0.0,
            width as f32,
            height as f32,
            0.0,
            0.0,
        ];
        if self.last_uniform != Some(u) {
            self.last_uniform = Some(u);
            og_gpu::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::cast_slice(&u));
        }
        self.scale = scale;
        self.screen_size = (width, height);
        if !self.preblend {
            self.preblend = true;
            og_gpu::traffic::write_buffer(queue, &self.uniform, 48, &preblend_table());
        }
        self.upload_glyphs(device, queue, glyphs);
        let now = Uploaded {
            generation: paint.generation,
            revisions,
            width,
            height,
            glyph_pages: [0, 1, 2].map(|t: usize| self.glyph_pages[t].len() as u32),
        };
        if self.uploaded == Some(now) {
            return;
        }
        // The same target and quads as uploaded, only its transforms and
        // opacities moved: those tables and the quads they fade.
        let same_quads = self.uploaded.is_some_and(|u| {
            Uploaded {
                generation: now.generation,
                ..u
            } == now
        }) && paint.same_quads_as.is_some()
            && paint.same_quads_as == self.quads_of;
        self.uploaded = Some(now);
        if same_quads && self.retable(device, queue, paint) {
            (self.lead_of, self.capture_keys) = self.capture_keys(paint);
            return;
        }
        self.quads_of = (paint.serial != 0).then(|| paint.same_quads_as.unwrap_or(paint.serial));
        self.resolve(paint, texture, scale);
        // An empty UI needs no paint or output conversion pipelines.
        if !paint.quads.is_empty() {
            self.start_paint();
        }
        for m in 1..4 {
            if self.used_blends[m] {
                og_gpu::deferred::Start::start(&self.pipelines[m]);
            }
        }
        let mut grew = self.group.is_none();
        grew |= self.write_quads(device, queue);
        grew |= self.write_tables(device, queue, paint);
        if grew {
            self.group = Some(self.group0(device, &self.uniform));
            self.fx.get_mut().bloom.invalidate_group0();
        }
        self.upload_layers(device, queue, scale, grew);
        self.targets.truncate(self.layers.len());
        // A filter group keeps its drawn result when it is drawn from what
        // the last one was: the same layer and filter, the same instances
        // and the same tables they read. Every other is drawn again.
        let prints: Vec<u64> = (0..self.layers.len()).map(|k| self.print(k)).collect();
        let fx = self.fx.get_mut();
        fx.materials.prune(self.layers.len());
        if self.layers.iter().any(|l| {
            l.material
                .is_some_and(|m| m.builtin != og_draw::ui::UiBuiltin::None)
        }) {
            fx.materials.warm_builtin(device);
        }
        let kept: Vec<bool> = (0..prints.len())
            .map(|k| fx.kept.get(k) == Some(&true) && fx.prints.get(k) == Some(&prints[k]))
            .collect();
        let pre_kept: Vec<bool> = (0..prints.len())
            .map(|k| {
                fx.pre_material_kept.get(k) == Some(&true) && fx.prints.get(k) == Some(&prints[k])
            })
            .collect();
        fx.pre_material_views.resize(prints.len(), None);
        for (k, &keep) in pre_kept.iter().enumerate() {
            if !keep {
                fx.pre_material_views[k] = None;
            }
        }
        fx.kept = kept;
        fx.pre_material_kept = pre_kept;
        fx.prints = prints;
        (self.lead_of, self.capture_keys) = self.capture_keys(paint);
    }

    /// What filter group `k`'s drawn result is made from, hashed without
    /// allocating: its layer, filter and material, its instances and what they
    /// bind, and only the table entries they reference.
    fn print(&self, k: usize) -> u64 {
        print_layer(
            &self.layers[k],
            self.scale,
            &self.gpu,
            &self.binds,
            &self.blends,
            &self.gradient_rows,
            &self.stop_rows,
            &self.transform_rows,
        )
    }

    /// The revisions of the images filter group `k` draws and its filter
    /// reads, hashed ([`GroupCx::texture_revision`]): they may change with
    /// no change in the paint. `None` when one is drawn on the GPU.
    fn images_drawn(&self, k: usize, cx: &GroupCx<'_>) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let l = &self.layers[k];
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in &l.filter.primitives {
            if let UiFilterOp::Image { texture, .. } = p.op {
                (cx.texture_revision)(texture)?.hash(&mut h);
            }
        }
        let quads = &self.binds[l.quad_inst as usize + 1..l.end_inst as usize];
        for bind in quads.iter().flatten() {
            if let PaintBind::Texture(texture) = *bind {
                (cx.texture_revision)(texture)?.hash(&mut h);
            }
        }
        Some(h.finish())
    }

    /// Each main-list backdrop's batch lead ([`Step::Backdrops`]), and
    /// for each lead whose capture can be kept between frames what it is
    /// made from, hashed, with the groups drawn under it whose results it
    /// reads ([`PaintRenderer::record_groups`] keeps it while they keep).
    ///
    /// A capture reads the target as drawn so far: the frame under the UI
    /// (the scene, drawn anew every frame, and the overlay's runs) and the
    /// main list's quads before it. Only the quads are known here, so a
    /// capture is kept only where an opaque quad covers all it reads (its
    /// rect, which holds its blur's reach, on the screen): it is then made
    /// from that quad and the main list's quads after it up to its own
    /// (a hoisted capture reads the same: hoisting passes no quad over its
    /// rect), and the textures those draw. Over the scene showing through,
    /// nothing is kept, nor over a programmable blend (it reads what is
    /// under it too).
    fn capture_keys(&self, paint: &Paint) -> (Vec<Option<usize>>, Vec<Option<CaptureKey>>) {
        use std::hash::{Hash, Hasher};
        let n = self.layers.len();
        let mut lead_of = vec![None; n];
        let mut keys: Vec<Option<CaptureKey>> = (0..n).map(|_| None).collect();
        for step in &self.main {
            if let Step::Backdrops(groups) = step {
                for batch in groups {
                    for &m in batch {
                        lead_of[m] = Some(batch[0]);
                    }
                }
            }
        }
        if lead_of.iter().all(Option::is_none) {
            return (lead_of, keys);
        }
        // The main list in drawing order, a group's composite standing for
        // what it holds, and where each group's composite is in it.
        let mut order = Vec::new();
        let mut at_of = vec![None; n];
        let mut i = 0;
        while i < paint.quads.len() {
            let q = &paint.quads[i];
            let mut next = i + 1;
            if q.kind == PaintKind::Group as u32 {
                if let Some(k) = self.layer_of.get(q.a as usize).copied().flatten() {
                    at_of[k] = Some(order.len());
                }
                if let Some(g) = paint.groups.get(q.a as usize) {
                    next = (g.end as usize).max(next);
                }
            }
            order.push(i);
            i = next;
        }
        for k in 0..n {
            let Some(end) = at_of[k].filter(|_| lead_of[k] == Some(k)) else {
                continue;
            };
            let l = &self.layers[k];
            // What it reads, CSS px, with a margin for the pyramid's taps.
            let margin = (2 * l.unit.max(2)) as f32;
            let [x, y, w, h] = l.rect.map(|v| v as f32);
            let reads = [
                ((x - margin) / self.scale).max(0.0),
                ((y - margin) / self.scale).max(0.0),
                ((x + w + margin) / self.scale).min(paint.width),
                ((y + h + margin) / self.scale).min(paint.height),
            ];
            if !(reads[0] < reads[2] && reads[1] < reads[3]) {
                continue;
            }
            let Some(from) = (0..end)
                .rev()
                .find(|&j| covers(paint, &paint.quads[order[j]], reads))
            else {
                continue;
            };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            l.rect.hash(&mut h);
            (l.level, l.unit, self.scale.to_bits()).hash(&mut h);
            (paint.width.to_bits(), paint.height.to_bits()).hash(&mut h);
            hash_filter(&l.filter, &mut h);
            l.filter_over.is_some().hash(&mut h);
            if let Some(over) = &l.filter_over {
                hash_filter(over, &mut h);
            }
            let (mut groups, mut images) = (Vec::new(), Vec::new());
            for p in &l.filter.primitives {
                if let UiFilterOp::Image { texture, .. } = p.op
                    && !images.contains(&texture)
                {
                    images.push(texture);
                }
            }
            let mut known = true;
            for &qi in &order[from..end] {
                let q = &paint.quads[qi];
                if q.kind == PaintKind::Group as u32
                    && let Some(j) = self.layer_of.get(q.a as usize).copied().flatten()
                {
                    if self.layers[j].prog_blend.is_some() {
                        known = false;
                        break;
                    }
                    groups.push(j);
                }
                let span = self.at[qi] as usize..self.at[qi + 1] as usize;
                for bind in self.binds[span.clone()].iter().flatten() {
                    if let PaintBind::Texture(t) = *bind
                        && !images.contains(&t)
                    {
                        images.push(t);
                    }
                }
                bytemuck::cast_slice::<PaintGpu, u8>(&self.gpu[span.clone()]).hash(&mut h);
                for b in &self.binds[span.clone()] {
                    hash_bind(*b, &mut h);
                }
                self.blends[span.clone()].hash(&mut h);
                for gq in &self.gpu[span] {
                    hash_quad_tables(
                        gq,
                        &self.gradient_rows,
                        &self.stop_rows,
                        &self.transform_rows,
                        &mut h,
                    );
                }
            }
            if !known {
                continue;
            }
            keys[k] = Some(CaptureKey {
                key: h.finish(),
                groups,
                images,
            });
        }
        (lead_of, keys)
    }

    /// Writes what `paint`'s quads read beside them: its gradients, colour
    /// matrices and rounded clips (with their transforms' inverses), its
    /// stops (a four-colour border's at its opacity) and its transforms.
    /// Whether a buffer was made again.
    fn write_tables(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, paint: &Paint) -> bool {
        let mut grew = false;
        self.gradient_rows.clear();
        let inverse = |xf: u32| -> ([f32; 8], f32) {
            let m = paint
                .transforms
                .get(xf as usize)
                .copied()
                .unwrap_or(og_draw::paint::IDENTITY);
            og_draw::paint::transform_inverse(&m)
                .unwrap_or(([0.0, 0.0, 0.0, 0.0, f32::MAX, f32::MAX, 0.0, 0.0], 0.0))
        };
        // Five rows a gradient: shape, centre, box and the mask owner's inverse homography.
        for g in &paint.gradients {
            let ([ia, ib, ic, id, ie, iff, ig, ih], _) = inverse(g.xf);
            self.gradient_rows.extend([
                [g.angle, g.first as f32, g.count as f32, g.shape as f32],
                [g.center[0], g.center[1], g.radii[0], g.radii[1]],
                g.area,
                [ia, ib, ic, id],
                [ie, iff, ig, ih],
            ]);
        }
        // Then five rows a colour matrix (`PaintGpu::f`), then five rows a
        // rounded clip: its box, its radii, and the inverse of its
        // homography (linear part, translation + flags/parent, projective
        // terms + det_inv), which takes a fragment's place on screen into it.
        for m in &paint.filters {
            self.gradient_rows.extend(m);
        }
        let round_base = self.gradient_rows.len() as u32;
        for r in &paint.rounds {
            let parent = if r.parent == 0 {
                0.0
            } else {
                (round_base + (r.parent - 1) * 5 + 1) as f32
            };
            if r.invert == og_draw::paint::ROUND_DEPTH {
                self.gradient_rows.extend([
                    r.rect,
                    r.radius,
                    [0.0; 4],
                    [0.0, 0.0, 512.0, parent],
                    [0.0; 4],
                ]);
            } else {
                // A transform with no inverse leaves nothing of what it clips.
                let ([ia, ib, ic, id, ie, iff, ig, ih], det_inv) = inverse(r.xf);
                let flags = (r.invert & 1) | ((r.corner & 0xff) << 1);
                self.gradient_rows.extend([
                    r.rect,
                    r.radius,
                    [ia, ib, ic, id],
                    [ie, iff, flags as f32, parent],
                    [ig, ih, det_inv, 0.0],
                ]);
            }
        }
        if !paint.path_data.is_empty() {
            let path_base = self.gradient_rows.len();
            self.gradient_rows.extend_from_slice(&paint.path_data);
            // Relocate each path's band-head list indices from path_data-relative
            // to absolute `gradients[]` storage indices.
            let mut headers: Vec<(usize, usize)> = paint
                .quads
                .iter()
                .filter(|q| q.kind == PaintKind::Path as u32 && q.p[2] >= 1.0)
                .map(|q| (q.p[1].max(0.0) as usize, q.p[2].max(0.0) as usize))
                .collect();
            headers.sort_unstable();
            headers.dedup();
            for (header, nb) in headers {
                for b in 0..nb {
                    if let Some(row) = self.gradient_rows.get_mut(path_base + header + 2 + b) {
                        row[0] += path_base as f32;
                    }
                }
            }
        }
        grew |= write(
            device,
            queue,
            &mut self.gradients,
            "ui paint gradients",
            &self.gradient_rows,
        );
        self.stop_rows.clear();
        for s in &paint.stops {
            self.stop_rows.push(s.color);
            self.stop_rows.push([s.offset, 0.0, 0.0, 0.0]);
        }
        for &(first, fade) in &self.stop_fades {
            for side in 0..4 {
                if let Some(row) = self.stop_rows.get_mut(2 * (first + side) as usize) {
                    row[3] *= fade;
                }
            }
        }
        grew |= write(
            device,
            queue,
            &mut self.stops,
            "ui paint stops",
            &self.stop_rows,
        );
        let identity = [og_draw::paint::IDENTITY];
        let transforms = if paint.transforms.is_empty() {
            &identity[..]
        } else {
            &paint.transforms[..]
        };
        grew |= self.transforms.grow_and_write(
            device,
            queue,
            "ui paint transforms",
            bytemuck::cast_slice(transforms),
        );
        self.transform_rows.clone_from(&paint.transforms);
        self.alphas.clone_from(&paint.alphas);
        grew
    }

    /// Uploads a paint whose quads are the uploaded ones' and whose
    /// transforms and opacities alone moved ([`Paint::same_quads_as`]):
    /// those tables, and the quads whose opacity moved. A group whose
    /// layer that leaves where it was keeps its drawn result unless what
    /// it holds faded. False, writing nothing, when a moved transform
    /// places a group's layer or a backdrop (the whole paint is resolved
    /// again).
    fn retable(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, paint: &Paint) -> bool {
        if paint.quads.len() + 1 != self.at.len()
            || paint.transforms.len() != self.transform_rows.len()
            || paint.alphas.len() != self.alphas.len()
        {
            return false;
        }
        let moved: Vec<bool> = paint
            .transforms
            .iter()
            .zip(&self.transform_rows)
            .map(|(a, b)| a != b)
            .collect();
        if retable_bails(paint, &moved, &self.main) {
            return false;
        }
        // The quads whose opacity moved, as runs of instances.
        let mut dirty: Vec<Range<u32>> = Vec::new();
        let mut stops = false;
        for (i, q) in paint.quads.iter().enumerate() {
            let k = q.alpha as usize;
            let fade = paint.alphas.get(k).copied().unwrap_or(1.0);
            if self.alphas.get(k).is_none_or(|&was| was == fade) {
                continue;
            }
            let (a, b) = (self.at[i], self.at[i + 1]);
            for g in &mut self.gpu[a as usize..b as usize] {
                faded(g, q, fade);
            }
            if q.kind == PaintKind::Border as u32 && q.b & og_draw::paint::BORDER_FOUR_COLORS != 0 {
                stops = true;
            }
            match dirty.last_mut() {
                Some(r) if r.end == a => r.end = b,
                _ if a < b => dirty.push(a..b),
                _ => {}
            }
        }
        if stops {
            self.stop_fades.clear();
            for q in &paint.quads {
                if q.kind == PaintKind::Border as u32
                    && q.b & og_draw::paint::BORDER_FOUR_COLORS != 0
                {
                    let fade = paint.alphas.get(q.alpha as usize).copied().unwrap_or(1.0);
                    self.stop_fades.push((q.a, fade));
                }
            }
        }
        // A filter group whose quads faded draws its layer again; nothing
        // in one moved (checked above).
        {
            let fx = self.fx.get_mut();
            for (k, l) in self.layers.iter().enumerate() {
                if l.backdrop {
                    continue;
                }
                let end = l.end_inst;
                if dirty
                    .iter()
                    .any(|r| r.start < end && l.quad_inst + 1 < r.end)
                {
                    if let Some(kept) = fx.kept.get_mut(k) {
                        *kept = false;
                    }
                    if let Some(pre) = fx.pre_material_kept.get_mut(k) {
                        *pre = false;
                    }
                    if let Some(view) = fx.pre_material_views.get_mut(k) {
                        *view = None;
                    }
                }
            }
        }
        let texel = std::mem::size_of::<PaintGpu>();
        for r in &dirty {
            let rows = &self.gpu[r.start as usize..r.end as usize];
            if r.end as usize <= self.prev_gpu.len() {
                self.prev_gpu[r.start as usize..r.end as usize].copy_from_slice(rows);
            }
            let bytes: &[u8] = bytemuck::cast_slice(rows);
            if !self.vertex_storage {
                self.quads
                    .write(queue, r.start * (texel / 16) as u32, bytes);
            }
            og_gpu::traffic::write_buffer(
                queue,
                &self.quads_fs,
                u64::from(r.start) * texel as u64,
                bytes,
            );
        }
        if self.write_tables(device, queue, paint) {
            self.group = Some(self.group0(device, &self.uniform));
            self.fx.get_mut().bloom.invalidate_group0();
            self.upload_layers(device, queue, self.scale, true);
        }
        true
    }

    /// Uploads `self.gpu` to `quads_fs` (and fallback `quads` when `!vertex_storage`),
    /// coalescing dirty ranges against `prev_gpu` when backing buffers do not grow.
    fn write_quads(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let bytes: &[u8] = bytemuck::cast_slice(&self.gpu);
        let mut grew = false;
        let need_fs = bytes.len() as u64 > self.quads_fs.size();
        if need_fs {
            self.quads_fs = buffer(
                device,
                "ui paint quads fs",
                (bytes.len() as u64).next_power_of_two(),
            );
            grew = true;
        }
        if !self.vertex_storage {
            if self.group.is_none() || need_fs || self.prev_gpu.is_empty() {
                grew |= self
                    .quads
                    .grow_and_write(device, queue, "ui paint quads", bytes);
            } else {
                // Grow DataTexture if needed; if it grows, its entire contents were written.
                let tex_grew = self
                    .quads
                    .grow_and_write(device, queue, "ui paint quads", bytes);
                grew |= tex_grew;
            }
        }
        if grew || self.group.is_none() || self.prev_gpu.is_empty() {
            if !bytes.is_empty() {
                og_gpu::traffic::write_buffer(queue, &self.quads_fs, 0, bytes);
            }
            self.prev_gpu.clone_from(&self.gpu);
            return grew;
        }
        // Coalesce dirty ranges (merging tiny gaps <= 4 quads) so a single
        // label edit uploads only the changed quads instead of the full arena.
        const MERGE_GAP: usize = 4;
        let stride = std::mem::size_of::<PaintGpu>();
        let n = self.gpu.len();
        let prev_n = self.prev_gpu.len();
        let mut i = 0;
        while i < n {
            let changed = i >= prev_n || self.gpu[i] != self.prev_gpu[i];
            if !changed {
                i += 1;
                continue;
            }
            let start = i;
            let mut end = i + 1;
            let mut gap = 0;
            i += 1;
            while i < n {
                let c = i >= prev_n || self.gpu[i] != self.prev_gpu[i];
                if c {
                    end = i + 1;
                    gap = 0;
                } else {
                    gap += 1;
                    if gap > MERGE_GAP {
                        break;
                    }
                }
                i += 1;
            }
            let slice: &[u8] = bytemuck::cast_slice(&self.gpu[start..end]);
            og_gpu::traffic::write_buffer(queue, &self.quads_fs, (start * stride) as u64, slice);
        }
        self.prev_gpu.clone_from(&self.gpu);
        false
    }

    /// Group 0 of a pass whose frame uniform is `uniform`.
    fn group0(&self, device: &wgpu::Device, uniform: &wgpu::Buffer) -> wgpu::BindGroup {
        let depth_view = self.scene_depth.as_ref().unwrap_or(&self.far_depth);
        og_gpu::bind_group(
            device,
            "ui paint",
            &self.layout,
            &[
                uniform.as_entire_binding(),
                wgpu::BindingResource::TextureView(&self.quads.view),
                self.gradients.as_entire_binding(),
                self.stops.as_entire_binding(),
                wgpu::BindingResource::TextureView(&self.transforms.view),
                self.quads_fs.as_entire_binding(),
                wgpu::BindingResource::TextureView(depth_view),
            ],
        )
    }

    /// Each filter group's layer target (kept while its size holds), and
    /// the frame its pass draws in: the layer's size and its top left on
    /// the output, device px.
    fn upload_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scale: f32,
        grew: bool,
    ) {
        // A layer's group 0 binds the quads and tables as they were when it
        // was made: none outlives one of them being made again, whether or
        // not this upload has a layer (a later upload's layer would draw the
        // old quads otherwise).
        if grew {
            self.layer_groups.clear();
        }
        if self.layers.is_empty() {
            return;
        }
        for m in 0..4 {
            if self.used_blends[m] {
                og_gpu::deferred::Start::start(&self.layer_pipelines[m]);
            }
        }
        self.fx.borrow().filters.warm();
        let n = self.layers.len();
        self.targets.resize_with(n.max(self.targets.len()), || None);
        self.layer_groups.resize_with(n, || None);
        self.layer_uniforms
            .resize_with(n.max(self.layer_uniforms.len()), || None);
        for k in 0..n {
            let l = &self.layers[k];
            if l.backdrop {
                self.layer_groups[k] = None;
                continue;
            }
            // At its level: its rect's size and top left, and the scale,
            // halved that many times.
            let half = (1u32 << l.level) as f32;
            let [x, y, w, h] = l.rect;
            let size = (w as u32 >> l.level, h as u32 >> l.level);
            if self.targets[k].as_ref().is_none_or(|t| t.size != size) {
                let view = og_gpu::target_texture(
                    device,
                    "ui paint group",
                    size.0,
                    size.1,
                    LAYER_FORMAT,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                )
                .create_view(&Default::default());
                self.targets[k] = Some(LayerTarget { size, view });
            }
            while self.frames.len() <= k {
                let b = og_gpu::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("ui paint group frame"),
                        size: UNIFORM_SIZE,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                );
                og_gpu::traffic::write_buffer(queue, &b, 48, &preblend_table());
                self.frames.push(b);
            }
            let u: [f32; 12] = [
                size.0 as f32,
                size.1 as f32,
                scale / half,
                0.0,
                og_gpu::dither_step(self.format),
                0.0,
                x as f32 / half,
                y as f32 / half,
                self.screen_size.0 as f32 / half,
                self.screen_size.1 as f32 / half,
                0.0,
                0.0,
            ];
            if self.layer_uniforms[k] != Some(u) {
                self.layer_uniforms[k] = Some(u);
                og_gpu::traffic::write_buffer(queue, &self.frames[k], 0, bytemuck::cast_slice(&u));
            }
            if self.layer_groups[k].is_none() {
                self.layer_groups[k] = Some(self.group0(device, &self.frames[k]));
            }
        }
    }

    /// Makes a texture for each page `atlas` has and this has not, and
    /// writes the plots whose pixels changed since they were last written.
    pub fn upload_glyphs(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, atlas: &Atlas) {
        let now = (atlas.id(), atlas.revision());
        if self.glyphs_of == Some(now) {
            return;
        }
        // Another atlas (another scene): its pages replace these.
        if self.glyphs_of.is_some_and(|(of, _)| of != now.0) {
            self.glyph_pages = Default::default();
        }
        self.glyphs_of = Some(now);
        for tier in GlyphTier::ALL {
            let (pages, side) = atlas.pages(tier);
            let (t, bytes) = (tier as usize, tier.bytes());
            self.glyph_sides[t] = side;
            let per_row = side / PLOT;
            for (k, page) in pages.iter().enumerate() {
                if self.glyph_pages[t].len() <= k {
                    let texture = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("ui paint glyphs"),
                        size: wgpu::Extent3d {
                            width: side,
                            height: side,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        // A colour glyph's bytes are premultiplied sRGB:
                        // the shader decodes them after it divides.
                        format: match tier {
                            GlyphTier::Coverage => wgpu::TextureFormat::R8Unorm,
                            GlyphTier::Color | GlyphTier::Field => wgpu::TextureFormat::Rgba8Unorm,
                        },
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    });
                    let view = texture.create_view(&Default::default());
                    let group = og_gpu::sprite_bind_group(
                        device,
                        queue,
                        &self.glyph_layout,
                        &view,
                        &self.glyph_sampler,
                        [0.0; 4],
                    );
                    // sprite.wgsl's params: a colour page's w of -1 decodes
                    // its premultiplied sRGB texels (`color_glyph`).
                    let params = match tier {
                        GlyphTier::Coverage => None,
                        GlyphTier::Color => Some([0.0, side as f32, side as f32, -1.0]),
                        GlyphTier::Field => {
                            Some([og_draw::glyphs::FIELD_RANGE, side as f32, side as f32, 0.0])
                        }
                    };
                    let drawn = params.map(|p| {
                        og_gpu::sprite_bind_group(
                            device,
                            queue,
                            &self.glyph_layout,
                            &view,
                            &self.glyph_sampler,
                            p,
                        )
                    });
                    // A new texture is clear, as a plot never written is.
                    self.glyph_pages[t].push(GlyphPage {
                        texture,
                        group,
                        drawn,
                        written: vec![0; (per_row * per_row) as usize],
                    });
                }
                let gpu = &mut self.glyph_pages[t][k];
                for (plot, revision) in page.revisions().enumerate() {
                    if gpu.written[plot] == revision {
                        continue;
                    }
                    gpu.written[plot] = revision;
                    let (x, y) = (plot as u32 % per_row * PLOT, plot as u32 / per_row * PLOT);
                    // The plot's rows alone: what lies between them in the
                    // page is other plots', and a web queue copies every
                    // byte it is given.
                    let row = (PLOT * bytes) as usize;
                    self.glyph_row_scratch.clear();
                    self.glyph_row_scratch.reserve(row * PLOT as usize);
                    for r in 0..PLOT {
                        let first = (((y + r) * side + x) * bytes) as usize;
                        self.glyph_row_scratch
                            .extend_from_slice(&page.pixels[first..first + row]);
                    }
                    og_gpu::traffic::write_texture(
                        queue,
                        wgpu::TexelCopyTextureInfo {
                            texture: &gpu.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d { x, y, z: 0 },
                            aspect: wgpu::TextureAspect::All,
                        },
                        &self.glyph_row_scratch,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(PLOT * bytes),
                            rows_per_image: Some(PLOT),
                        },
                        wgpu::Extent3d {
                            width: PLOT,
                            height: PLOT,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
        }
    }

    /// The arena's quads as instances, each image of a loaded `texture`,
    /// each group's layer (its rectangle at `scale` device px a CSS px),
    /// and the draw lists' runs.
    fn resolve(&mut self, paint: &Paint, texture: impl Fn(TextureHandle) -> bool, scale: f32) {
        self.gpu.clear();
        self.binds.clear();
        self.blends.clear();
        self.used_blends = [true, false, false, false];
        self.runs.clear();
        self.at.clear();
        self.layers.clear();
        self.layer_of.clear();
        self.layer_of.resize(paint.groups.len(), None);
        self.order.clear();
        self.stop_fades.clear();
        self.missing = 0;
        let path_base =
            (5 * paint.gradients.len() + 5 * paint.filters.len() + 5 * paint.rounds.len()) as f32;
        for (i, q) in paint.quads.iter().enumerate() {
            self.at.push(self.gpu.len() as u32);
            let fade = paint.alphas.get(q.alpha as usize).copied().unwrap_or(1.0);
            if q.kind == PaintKind::Border as u32 && q.b & og_draw::paint::BORDER_FOUR_COLORS != 0 {
                self.stop_fades.push((q.a, fade));
            }
            let blend_raw = og_draw::paint::unpack_blend(q.blend);
            let fx_flags = og_draw::paint::unpack_fx(q.blend);
            let group_is_prog = q.kind == PaintKind::Group as u32
                && paint
                    .groups
                    .get(q.a as usize)
                    .is_some_and(|grp| !grp.backdrop && group_prog_blend(blend_raw).is_some());
            let blend = if group_is_prog || og_draw::paint::PaintBlend::is_programmable(blend_raw) {
                0
            } else {
                blend_raw.min(3)
            };
            self.used_blends[blend as usize] = true;
            let has_uv = q.kind == PaintKind::Solid as u32
                || q.kind == PaintKind::Gradient as u32
                || q.kind == PaintKind::Border as u32
                || q.kind == PaintKind::InsetShadow as u32
                || q.kind == PaintKind::Path as u32;
            let has_wipe = has_uv
                || q.kind == PaintKind::Shadow as u32
                || (q.kind == PaintKind::Group as u32 && (q.b & og_draw::paint::GROUP_SHAPED) != 0);
            let mut g = PaintGpu {
                // Border secondary side colour, or solid/gradient surface-mark tint hint
                // (images and rasters overwrite `uv` below).
                uv: if has_uv { q.uv } else { [0.0; 4] },
                rect: q.rect,
                clip: q.clip,
                color: q.color,
                r: q.radius,
                p: q.p,
                k: [q.kind, q.a, q.b, q.xf],
                // Radial wipe (xyz) on solid/gradient/border/shadow/shaped-group/image quads,
                // or bg-clip-text (x) on rasters; mask gradient index + 1 in w.
                w: if has_wipe {
                    [q.wipe[0], q.wipe[1], q.wipe[2], q.mask as f32]
                } else {
                    [0.0, 0.0, 0.0, q.mask as f32]
                },
                // Its colour matrix's five rows follow the gradients'; z carries hardware blend mode;
                // w carries packed corner shape, corner mask, and surface shading flags.
                f: [
                    match q.filter {
                        0 => 0,
                        k => 5 * paint.gradients.len() as u32 + 5 * (k - 1) + 1,
                    },
                    match q.round {
                        0 => 0,
                        k => {
                            5 * paint.gradients.len() as u32
                                + 5 * paint.filters.len() as u32
                                + 5 * (k - 1)
                                + 1
                        }
                    },
                    u32::from(blend),
                    fx_flags,
                ],
            };
            faded(&mut g, q, fade);
            if q.kind == PaintKind::Gradient as u32 {
                pack_fade(&mut g, paint);
            }
            if q.kind == PaintKind::Path as u32 {
                g.p[0] += path_base;
                g.p[1] += path_base;
            }
            if q.kind == PaintKind::Line as u32 {
                let from = self.gpu.len();
                self.segments_of(q, &paint.points, g);
                let added = self.gpu.len() - from;
                self.binds.resize(self.binds.len() + added, None);
                self.blends.resize(self.blends.len() + added, blend);
                continue;
            }
            // What the quad samples; a quad that samples nothing draws with
            // whatever is bound.
            let mut wants = None;
            if q.kind == PaintKind::Image as u32 {
                let t = TextureHandle::from_bits(q.a);
                if !texture(t) {
                    self.missing += 1;
                    continue;
                }
                g.uv = q.uv;
                g.w = [q.wipe[0], q.wipe[1], q.wipe[2], g.w[3]];
                wants = Some(PaintBind::Texture(t));
            } else if q.kind == PaintKind::Raster as u32 {
                // A page the atlas has not made (a paint older than its
                // atlas) draws nothing.
                let side = self.glyph_sides.get(q.a as usize).copied().unwrap_or(0);
                let made = self
                    .glyph_pages
                    .get(q.a as usize)
                    .is_some_and(|p| (q.b as usize) < p.len());
                if !made || side == 0 {
                    self.missing += 1;
                    continue;
                }
                let s = side as f32;
                g.uv = [q.uv[0] / s, q.uv[1] / s, q.uv[2] / s, q.uv[3] / s];
                // Carry `bg-clip-text` gradient index + 1 in `w[0]`.
                g.w[0] = q.wipe[0];
                if q.a != GlyphTier::Color as u32 {
                    // Bits 0..2: preblend luminance row; bit 3 (8): skip preblend
                    // for text shadows/glows; bit 4 (16): snap UVs for pixelated text.
                    let mut flags = preblend_row([q.color[0], q.color[1], q.color[2]]);
                    if q.wipe[1] > 0.5 {
                        flags |= 8;
                    }
                    if q.wipe[2] > 0.5 {
                        flags |= 16;
                    }
                    g.k[2] = flags;
                }
                wants = Some(PaintBind::Glyphs(q.a as u8, q.b as u16));
            } else if q.kind == PaintKind::Group as u32 {
                // Its layer, or none when it shows nothing (and what it
                // holds draws nowhere).
                let Some(group) = paint.groups.get(q.a as usize) else {
                    continue;
                };
                let Some(rect) = group_rect(paint, group, q, scale) else {
                    continue;
                };
                let k = self.layers.len();
                self.layer_of[q.a as usize] = Some(k);
                let effects = paint
                    .effects
                    .get(group.first as usize..(group.first + group.count) as usize)
                    .unwrap_or(&[]);
                let space = paint
                    .transforms
                    .get(group.xf as usize)
                    .copied()
                    .unwrap_or(og_draw::paint::IDENTITY);
                let filter = filter_of(
                    effects,
                    &paint.filters,
                    space,
                    Vec::new(),
                    UiFilterInput::Source,
                );
                // The pass's own layer as drawn so far (result 0) over the
                // copy of the output under it (the source), then the rest.
                let filter_over = group.backdrop.then(|| {
                    let drawn = UiFilterPrimitive {
                        op: UiFilterOp::Layer { layer: 0 },
                        inputs: [UiFilterInput::Source; 2],
                        subregion: [-1.0e9, -1.0e9, 2.0e9, 2.0e9],
                        srgb: false,
                    };
                    let over = UiFilterPrimitive {
                        op: UiFilterOp::Composite {
                            op: UiFilterComposite::Over,
                            k: [0.0; 4],
                        },
                        inputs: [UiFilterInput::Result(0), UiFilterInput::Source],
                        ..drawn.clone()
                    };
                    filter_of(
                        effects,
                        &paint.filters,
                        space,
                        vec![drawn, over],
                        UiFilterInput::Result(1),
                    )
                });
                let prog_blend = if group.backdrop {
                    None
                } else {
                    group_prog_blend(blend_raw)
                };
                let nested = paint.quads[i + 1..(group.end as usize).min(paint.quads.len())]
                    .iter()
                    .any(|q| q.kind == PaintKind::Group as u32);
                let level =
                    if group.backdrop || nested || group.material.is_some() || prog_blend.is_some()
                    {
                        0
                    } else {
                        filter::source_level(&filter, scale)
                    };
                let unit = 1i32 << filter::result_level(&filter, scale).max(level);
                let mut rect = rect;
                for side in &mut rect[2..] {
                    *side = (*side + unit - 1) / unit * unit;
                }
                let quad_inst = self.gpu.len() as u32;
                self.layers.push(GroupLayer {
                    backdrop: group.backdrop,
                    material: group.material,
                    prog_blend,
                    quad_inst,
                    // Its quads' end, once they are resolved.
                    end_inst: quad_inst + 1,
                    rect,
                    unit,
                    level,
                    steps: Vec::new(),
                    filter,
                    filter_over,
                });
                // Where it reads its result: the rectangle's top left and
                // size, device px.
                g.uv = rect.map(|v| v as f32);
                wants = Some(PaintBind::Group(k as u16));
            }
            self.gpu.push(g);
            self.binds.push(wants);
            self.blends.push(blend);
        }
        self.at.push(self.gpu.len() as u32);
        for (g, k) in paint.groups.iter().zip(&self.layer_of) {
            if let Some(k) = *k {
                let end = (g.end as usize).min(paint.quads.len());
                self.layers[k].end_inst = self.at[end].max(self.layers[k].quad_inst + 1);
            }
        }
        self.main = self.steps(paint, 0..paint.quads.len());
        self.glow_runs.clear();
        for step in &self.main {
            if let Step::Runs(range) = step {
                for r in &self.runs[range.clone()] {
                    let mut start: Option<u32> = None;
                    for inst in r.first..r.first + r.count {
                        let glows = (self.gpu[inst as usize].f[3] >> 20) != 0;
                        match (start, glows) {
                            (None, true) => start = Some(inst),
                            (Some(s), false) => {
                                self.glow_runs.push(PaintRun {
                                    bind: r.bind,
                                    blend: 0,
                                    first: s,
                                    count: inst - s,
                                });
                                start = None;
                            }
                            _ => {}
                        }
                    }
                    if let Some(s) = start {
                        self.glow_runs.push(PaintRun {
                            bind: r.bind,
                            blend: 0,
                            first: s,
                            count: r.first + r.count - s,
                        });
                    }
                }
            }
        }
        self.has_glow = !self.glow_runs.is_empty();
    }

    /// The draw list of quads `span`: each run of instances that one
    /// group 1 and one blend mode draw; a filter group's composite, its quads
    /// drawn into its layer's own list; non-overlapping backdrops hoisted into
    /// a shared half-resolution depth-boundary batch (`Step::Backdrops`); and
    /// programmable blend composites (`Step::Blend`).
    fn steps(&mut self, paint: &Paint, span: Range<usize>) -> Vec<Step> {
        fn rects_overlap(a: [i32; 4], b: [i32; 4]) -> bool {
            a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
        }
        fn quad_dev_rect(paint: &Paint, q: &og_draw::paint::PaintQuad, scale: f32) -> [i32; 4] {
            let [x, y, w, h] = q.rect;
            let reach = if q.kind == PaintKind::Shadow as u32 {
                q.p[0].abs().max(q.p[1].abs()) + q.p[3].max(0.0) + 1.5 * q.p[2] + 1.0
            } else {
                1.0
            };
            let m = paint
                .transforms
                .get(q.xf as usize)
                .copied()
                .unwrap_or(og_draw::paint::IDENTITY);
            let Some(bound) = og_draw::paint::transform_bounds(
                &m,
                [x - reach, y - reach, x + w + reach, y + h + reach],
            ) else {
                return [0; 4];
            };
            let x0 = (bound[0].max(q.clip[0]) * scale).floor() as i32;
            let y0 = (bound[1].max(q.clip[1]) * scale).floor() as i32;
            let x1 = (bound[2].min(q.clip[2]) * scale).ceil() as i32;
            let y1 = (bound[3].min(q.clip[3]) * scale).ceil() as i32;
            [x0, y0, (x1 - x0).max(0), (y1 - y0).max(0)]
        }

        let mut steps = Vec::new();
        let mut list: Vec<PaintRun> = Vec::new();
        let mut run: Option<(Option<PaintBind>, u8, u32, u32)> = None;
        let mut last_bd: Option<usize> = None;
        let mut dirty: Vec<[i32; 4]> = Vec::new();
        let close = |list: &mut Vec<PaintRun>,
                     run: &mut Option<(Option<PaintBind>, u8, u32, u32)>| {
            if let Some((bind, blend, first, count)) = run.take() {
                list.push(PaintRun {
                    bind: bind.unwrap_or(PaintBind::White),
                    blend,
                    first,
                    count,
                });
            }
        };
        let mut i = span.start;
        while i < span.end {
            let q = &paint.quads[i];
            let (a, b) = (self.at[i], self.at[i + 1]);
            if q.kind == PaintKind::Group as u32 {
                let gi = q.a as usize;
                let end = paint
                    .groups
                    .get(gi)
                    .map_or(i + 1, |g| (g.end as usize).clamp(i + 1, span.end));
                if let Some(k) = self.layer_of.get(gi).copied().flatten() {
                    close(&mut list, &mut run);
                    let blend_raw = og_draw::paint::unpack_blend(q.blend);
                    let hw_blend = if self.layers[k].prog_blend.is_some()
                        || og_draw::paint::PaintBlend::is_programmable(blend_raw)
                    {
                        0
                    } else {
                        blend_raw.min(3)
                    };
                    if self.layers[k].backdrop {
                        let krect = self.layers[k].rect;
                        let hoisted = if let Some(bi) = last_bd
                            && !dirty.iter().any(|&d| rects_overlap(d, krect))
                            && let Some(Step::Backdrops(groups)) = steps.get_mut(bi)
                        {
                            // Merge into a shared half-res pyramid capture when filters
                            // match and the union stays area-efficient.
                            let mut merged = false;
                            for batch in groups.iter_mut() {
                                let lead = batch[0];
                                if self.layers[lead].filter == self.layers[k].filter {
                                    let r0 = self.layers[lead].rect;
                                    let ux0 = r0[0].min(krect[0]);
                                    let uy0 = r0[1].min(krect[1]);
                                    let ux1 = (r0[0] + r0[2]).max(krect[0] + krect[2]);
                                    let uy1 = (r0[1] + r0[3]).max(krect[1] + krect[3]);
                                    let unit = self.layers[lead].unit.max(self.layers[k].unit);
                                    let uw = (ux1 - ux0 + unit - 1) / unit * unit;
                                    let uh = (uy1 - uy0 + unit - 1) / unit * unit;
                                    let a0 = i64::from(r0[2]) * i64::from(r0[3]);
                                    let ak = i64::from(krect[2]) * i64::from(krect[3]);
                                    let au = i64::from(uw) * i64::from(uh);
                                    if uw <= LAYER_SIDE && uh <= LAYER_SIDE && au <= 2 * (a0 + ak) {
                                        let union = [ux0, uy0, uw, uh];
                                        self.layers[lead].rect = union;
                                        self.layers[lead].unit = unit;
                                        batch.push(k);
                                        let uv = union.map(|v| v as f32);
                                        for &m in batch.iter() {
                                            self.gpu[self.layers[m].quad_inst as usize].uv = uv;
                                        }
                                        merged = true;
                                        break;
                                    }
                                }
                            }
                            if !merged {
                                groups.push(vec![k]);
                            }
                            true
                        } else {
                            false
                        };
                        if !hoisted {
                            if !list.is_empty() || steps.is_empty() {
                                let from = self.runs.len();
                                self.runs.append(&mut list);
                                steps.push(Step::Runs(from..self.runs.len()));
                            }
                            steps.push(Step::Backdrops(vec![vec![k]]));
                            last_bd = Some(steps.len() - 1);
                            dirty.clear();
                        }
                        dirty.push(krect);
                    } else {
                        let inner = self.steps(paint, i + 1..end);
                        self.layers[k].steps = inner;
                        self.order.push(k);
                        if self.layers[k].prog_blend.is_some() {
                            if !list.is_empty() || steps.is_empty() {
                                let from = self.runs.len();
                                self.runs.append(&mut list);
                                steps.push(Step::Runs(from..self.runs.len()));
                            }
                            steps.push(Step::Blend(k));
                            last_bd = None;
                            dirty.clear();
                        } else if last_bd.is_some() {
                            dirty.push(self.layers[k].rect);
                        }
                    }
                    // Its composite in a run of its own: its result may
                    // not draw this frame.
                    list.push(PaintRun {
                        bind: PaintBind::Group(k as u16),
                        blend: hw_blend,
                        first: a,
                        count: b - a,
                    });
                }
                i = end;
                continue;
            }
            if last_bd.is_some() {
                let dr = quad_dev_rect(paint, q, self.scale);
                if dr[2] > 0 && dr[3] > 0 {
                    dirty.push(dr);
                }
            }
            for inst in a..b {
                let want = self.binds[inst as usize];
                let blend = self.blends[inst as usize];
                match &mut run {
                    Some((bind, rblend, first, count))
                        if *first + *count == inst
                            && *rblend == blend
                            && (want.is_none() || bind.is_none() || *bind == want) =>
                    {
                        *count += 1;
                        *bind = bind.or(want);
                    }
                    _ => {
                        close(&mut list, &mut run);
                        run = Some((want, blend, inst, 1));
                    }
                }
            }
            i += 1;
        }
        close(&mut list, &mut run);
        if !list.is_empty() || steps.is_empty() {
            let from = self.runs.len();
            self.runs.append(&mut list);
            steps.push(Step::Runs(from..self.runs.len()));
        }
        steps
    }

    /// A polyline's instances, one a segment, each over its segment's
    /// bounds and the stroke's reach: `uv` its ends, `r` its neighbours'
    /// far ends, `p` the width and which neighbours it has and whether
    /// each wins a tie (the lower segment does), all in CSS px. A pixel
    /// paints in the segment nearest it of itself and its neighbours, so
    /// round joins are a union with no alpha drawn twice.
    fn segments_of(&mut self, q: &og_draw::paint::PaintQuad, points: &[[f32; 2]], g: PaintGpu) {
        let (width, closed) = (q.p[0], q.p[1] > 0.5);
        let Some(pts) = points.get(q.a as usize..(q.a + q.b) as usize) else {
            return;
        };
        if width <= 0.0 || pts.len() < 2 {
            return;
        }
        let n = pts.len();
        let at = |k: usize| [pts[k][0] + q.rect[0], pts[k][1] + q.rect[1]];
        let count = if closed && n > 2 { n } else { n - 1 };
        let reach = 0.5 * width + 1.0;
        for k in 0..count {
            let (a, b) = (at(k), at((k + 1) % n));
            let prev = (k > 0 || count == n).then(|| at((k + n - 1) % n));
            let next = (k + 1 < count || count == n).then(|| at((k + 2) % n));
            // Bits: 1 a neighbour before, 2 after; 4 the one before wins a
            // tie (it is lower), 8 the one after does (the closing wrap).
            let flags = u32::from(prev.is_some())
                | u32::from(next.is_some()) << 1
                | u32::from(k > 0) << 2
                | u32::from(k + 1 == count && count == n) << 3;
            let x0 = a[0].min(b[0]) - reach;
            let y0 = a[1].min(b[1]) - reach;
            let [pv, nx] = [prev.unwrap_or(a), next.unwrap_or(b)];
            self.gpu.push(PaintGpu {
                rect: [
                    x0,
                    y0,
                    a[0].max(b[0]) + reach - x0,
                    a[1].max(b[1]) + reach - y0,
                ],
                uv: [a[0], a[1], b[0], b[1]],
                r: [pv[0], pv[1], nx[0], nx[1]],
                p: [width, flags as f32, 0.0, 0.0],
                ..g
            });
        }
    }

    /// Whether anything is uploaded to draw.
    pub fn drawn(&self) -> bool {
        !self.runs.is_empty() && self.group.is_some()
    }

    /// Makes the pass's layer for an output of `size` it cannot blend
    /// in, where it has none of that size (`layout`, `sampler`: the
    /// sprites', which bind it to the composite).
    pub fn ensure_layer(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        size: (u32, u32),
    ) {
        if self.layer.as_ref().is_some_and(|l| l.size == size) {
            return;
        }
        let view = og_gpu::target_texture(
            device,
            "ui paint layer",
            size.0,
            size.1,
            self.format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let group = og_gpu::sprite_bind_group(device, queue, layout, &view, sampler, [0.0; 4]);
        let behind = og_gpu::target_texture(
            device,
            "ui paint behind",
            size.0,
            size.1,
            self.output_format,
            wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let behind_view = behind.create_view(&Default::default());
        let behind_group =
            og_gpu::sprite_bind_group(device, queue, layout, &behind_view, sampler, [0.0; 4]);
        self.layer = Some(Layer {
            size,
            view,
            group,
            behind,
            behind_view,
            behind_group,
        });
    }

    /// What binds glyph atlas page `page` of `tier` for world and overlay
    /// text ([`og_draw::TextGlyph`]); `None` before it is uploaded.
    pub fn glyph_group(&self, tier: GlyphTier, page: u16) -> Option<&wgpu::BindGroup> {
        self.glyph_pages[tier as usize]
            .get(page as usize)?
            .drawn
            .as_ref()
    }

    /// The layer, where an output of its size needed one.
    pub fn layer(&self) -> Option<&wgpu::TextureView> {
        self.layer.as_ref().map(|l| &l.view)
    }

    /// Whether the uploaded main list has a backdrop or programmable blend that
    /// reads the target behind it.
    pub fn reads_target_uploaded(&self) -> bool {
        self.main
            .iter()
            .any(|s| matches!(s, Step::Backdrops(_) | Step::Blend(_)))
    }

    /// The quad with which paint replaces the scene outright, and all before
    /// it. Only the first is asked, or with `any` each one outside a group,
    /// which may be drawn at less than it says (a screen that fades).
    pub fn covers_output(
        paint: &Paint,
        size: (u32, u32),
        any: bool,
        opaque: impl Fn(TextureHandle) -> bool,
    ) -> Option<usize> {
        if paint.height <= 0.0
            || (!any && Self::reads_target(paint))
            || paint
                .rounds
                .iter()
                .any(|r| r.invert == og_draw::paint::ROUND_DEPTH)
        {
            return None;
        }
        let area = [
            0.0,
            0.0,
            size.0 as f32 / (size.1 as f32 / paint.height),
            paint.height,
        ];
        let hides = |q: &og_draw::paint::PaintQuad| {
            if q.kind != PaintKind::Image as u32 {
                return covers(paint, q, area);
            }
            let rect = og_draw::paint::PaintQuad {
                kind: PaintKind::Solid as u32,
                ..*q
            };
            q.b == og_draw::paint::IMAGE_FILL
                && q.xf == 0
                && q.p == [0.0; 4]
                && q.radius == [0.0; 4]
                && covers(paint, &rect, area)
                && opaque(TextureHandle::from_bits(q.a))
        };
        let asked = if any { paint.quads.len() } else { 1 };
        let grouped = |k: u32| {
            let mut groups = paint.groups.iter();
            groups.any(|g| !g.backdrop && g.quad < k && k < g.end)
        };
        let quads = paint.quads[..asked.min(paint.quads.len())].iter();
        quads
            .enumerate()
            .rposition(|(k, q)| hides(q) && !(any && grouped(k as u32)))
    }

    /// Whether the main draw ends its pass at a backdrop, programmable blend, or
    /// HDR emissive bloom: it is drawn by [`Self::record_main`], in passes of its own.
    pub fn splits(&self) -> bool {
        self.reads_target_uploaded() || self.has_glow
    }

    /// Whether `paint` has a backdrop or programmable blend outside every filter
    /// group (one in a group reads that group's layer): the frame goes through a
    /// target it can read.
    pub fn reads_target(paint: &Paint) -> bool {
        let g = &paint.groups;
        g.iter().any(|b| {
            let needs_read = b.backdrop
                || paint.quads.get(b.quad as usize).is_some_and(|q| {
                    group_prog_blend(og_draw::paint::unpack_blend(q.blend)).is_some()
                });
            needs_read
                && !g
                    .iter()
                    .any(|f| !f.backdrop && f.quad < b.quad && b.quad < f.end)
        })
    }

    /// Draws the uploaded paint into `pass`, on a target in the pass's
    /// format ([`encoded_format`]); `group1` binds a run's font page or
    /// texture (a glyph atlas page and a group's result are bound here).
    /// The main list only, which has no backdrop ([`Self::splits`]).
    /// Returns the draws.
    pub fn draw<'p>(
        &'p self,
        pass: &mut wgpu::RenderPass<'p>,
        group1: impl Fn(PaintBind) -> &'p wgpu::BindGroup,
    ) -> u32 {
        let (Some(group), Some(pipelines)) = (&self.group, self.blend_pipelines(&self.pipelines))
        else {
            return 0;
        };
        pass.set_bind_group(0, group, &[]);
        let fx = self.fx.borrow();
        let mut draws = 0;
        for step in &self.main {
            if let Step::Runs(runs) = step {
                draws += self.draw_runs(pass, &fx, &pipelines, runs.clone(), &group1);
            }
        }
        draws
    }

    /// Match the upload's blend mask: even a nonblocking `get` starts
    /// compilation and marks the frame incomplete on a miss.
    fn blend_pipelines<'a>(
        &self,
        pipelines: &'a [og_gpu::deferred::Deferred<wgpu::RenderPipeline>; 4],
    ) -> Option<[&'a wgpu::RenderPipeline; 4]> {
        let normal = pipelines[0].get()?;
        let mut selected = [normal; 4];
        for m in 1..4 {
            if self.used_blends[m] {
                selected[m] = pipelines[m].get().unwrap_or(normal);
            }
        }
        Some(selected)
    }

    /// Draws `runs` with group 0 bound, switching pipeline when a run's blend
    /// mode changes; a group's composite whose result did not draw is left out.
    fn draw_runs<'g>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        fx: &Fx,
        pipelines: &[&wgpu::RenderPipeline; 4],
        runs: Range<usize>,
        group1: &dyn Fn(PaintBind) -> &'g wgpu::BindGroup,
    ) -> u32 {
        let mut draws = 0;
        let mut current: Option<u8> = None;
        for r in &self.runs[runs] {
            let bound = match r.bind {
                PaintBind::Glyphs(tier, page) => {
                    &self.glyph_pages[tier as usize][page as usize].group
                }
                PaintBind::Group(k) => match fx.results.get(k as usize) {
                    Some(Some(g)) => g,
                    _ => continue,
                },
                bind => group1(bind),
            };
            let blend = r.blend.min(3);
            if current != Some(blend) {
                pass.set_pipeline(pipelines[blend as usize]);
                current = Some(blend);
            }
            pass.set_bind_group(1, bound, &[]);
            pass.draw(0..6, r.first..r.first + r.count);
            draws += 1;
        }
        draws
    }

    /// Draws each filter group's layer, innermost first, and runs its
    /// filter over it, so its composite reads the result; a backdrop in a
    /// group reads that group's layer as drawn so far. Runs every frame
    /// before the main draw (it frees the last frame's filter targets but
    /// the results it keeps). A filter group's result is kept while what
    /// it holds is as it was drawn (no upload changed its quads, the
    /// tables or the images they read, and every group in it is kept) and
    /// its material,
    /// if any, reads no time and is the shader it was drawn with: its
    /// layer is neither drawn nor filtered again. Returns the draws.
    pub fn record_groups(&self, encoder: &mut dyn Passes, cx: &GroupCx<'_>) -> u32 {
        let mut fx = self.fx.borrow_mut();
        fx.filters.begin();
        let n = self.layers.len();
        fx.kept.resize(n, false);
        fx.pre_material_kept.resize(n, false);
        fx.pre_material_views.resize(n, None);
        fx.images.resize(n, None);
        fx.results.resize(n, None);
        fx.views.resize(n, None);
        // Innermost first, so a group sees whether the ones in it keep.
        for &k in &self.order {
            let l = &self.layers[k];
            let still = l.material.is_none_or(|m| {
                if m.builtin != og_draw::ui::UiBuiltin::None {
                    !material::is_time_animated_builtin(m.builtin, &m.params)
                        && fx.materials.builtin_ready()
                } else {
                    cx.materials
                        .get(m.shader.index())
                        .is_some_and(|s| !s.code.contains("time") && fx.materials.drawn_with(s, m))
                }
            });
            let inner_kept = self.layers.iter().enumerate().all(|(j, inner)| {
                inner.backdrop
                    || j == k
                    || !(l.quad_inst < inner.quad_inst && inner.quad_inst < l.end_inst)
                    || fx.kept[j]
            });
            let images = (!l.backdrop).then(|| self.images_drawn(k, cx)).flatten();
            let images_still = images.is_some() && images == fx.images[k];
            fx.images[k] = images;
            let pre_keep = fx.pre_material_kept[k]
                && images_still
                && inner_kept
                && fx.pre_material_views[k].is_some();
            fx.pre_material_kept[k] = pre_keep;
            let keep = fx.kept[k] && still && images_still && inner_kept && fx.results[k].is_some();
            fx.kept[k] = keep;
        }
        // A backdrop lead's capture keeps while it is made from what the
        // last one was and every group under it keeps, earlier ones first.
        fx.captures.resize_with(n, || None);
        fx.capture_kept.clear();
        fx.capture_kept.resize(n, false);
        let mut leads: Vec<usize> = (0..n)
            .filter(|&k| self.capture_keys.get(k).is_some_and(Option::is_some))
            .collect();
        leads.sort_by_key(|&k| self.layers[k].quad_inst);
        for k in leads {
            let Some(key) = &self.capture_keys[k] else {
                continue;
            };
            let keeps = fx.captures[k]
                .as_ref()
                .is_some_and(|c| c.key == key.key && key.images(cx).is_some_and(|i| i == c.images))
                && key.groups.iter().all(|&j| match self.layers[j].backdrop {
                    true => self
                        .lead_of
                        .get(j)
                        .copied()
                        .flatten()
                        .is_some_and(|lead| fx.capture_kept[lead]),
                    false => fx.kept[j],
                });
            fx.capture_kept[k] = keeps;
        }
        for k in 0..n {
            if self.layers[k].backdrop
                && fx.capture_kept[k]
                && let Some(c) = &fx.captures[k]
            {
                let (view, bind) = (c.view.clone(), c.bind.clone());
                fx.filters.hold(&view);
                fx.kept[k] = false;
                fx.pre_material_kept[k] = false;
                fx.pre_material_views[k] = None;
                fx.views[k] = Some(view);
                fx.results[k] = Some(bind);
            } else if self.layers[k].backdrop {
                fx.kept[k] = false;
                fx.pre_material_kept[k] = false;
                fx.pre_material_views[k] = None;
                fx.results[k] = None;
                fx.views[k] = None;
                fx.captures[k] = None;
            } else {
                if fx.pre_material_kept[k]
                    && let Some(view) = fx.pre_material_views[k].clone()
                {
                    fx.filters.hold(&view);
                } else {
                    fx.pre_material_kept[k] = false;
                    fx.pre_material_views[k] = None;
                }
                if !fx.kept[k] {
                    fx.results[k] = None;
                    fx.views[k] = None;
                } else if let Some(view) = fx.views[k].clone() {
                    fx.filters.hold(&view);
                }
            }
        }
        // A result's binding lives as long as its target.
        let Fx {
            filters,
            materials,
            binds,
            ..
        } = &mut *fx;
        binds.retain(|(v, _)| {
            filters.holds(v)
                || materials.holds(v)
                || self.targets.iter().flatten().any(|t| t.view == *v)
        });
        if self.order.is_empty() {
            // Made ahead of the first group to show; a frame without one
            // draws whole before it is.
            og_gpu::deferred::Start::start(&self.layer_pipelines[0]);
            return 0;
        }
        let mut draws = 0;
        let Some(pipelines) = self.blend_pipelines(&self.layer_pipelines) else {
            return 0;
        };
        for &k in &self.order {
            if fx.kept[k] {
                continue;
            }
            let l = &self.layers[k];
            // Fast path for time-animated custom materials: reuse the cached
            // pre-material subtree/filter output and run only the material pass.
            if fx.pre_material_kept[k]
                && let Some(binding) = l.material
                && let Some(pre_view) = fx.pre_material_views[k].clone()
            {
                let scale = self.scale;
                let size = (l.rect[2] as u32, l.rect[3] as u32);
                if let Some(result) = fx.materials.record(
                    encoder,
                    cx,
                    k,
                    binding,
                    &pre_view,
                    size,
                    [size.0 as f32 / scale, size.1 as f32 / scale],
                ) {
                    draws += 1;
                    let bind = match fx.binds.iter().find(|(v, _)| *v == result) {
                        Some((_, b)) => b.clone(),
                        None => {
                            let b = og_gpu::sprite_bind_group(
                                cx.device, cx.queue, cx.layout, &result, cx.sampler, [0.0; 4],
                            );
                            fx.binds.push((result.clone(), b.clone()));
                            b
                        }
                    };
                    fx.views[k] = Some(result);
                    fx.results[k] = Some(bind);
                    fx.kept[k] = true;
                }
                continue;
            }
            let (Some(target), Some(Some(group0))) = (&self.targets[k], self.layer_groups.get(k))
            else {
                continue;
            };
            let origin = [l.rect[0] as f32, l.rect[1] as f32];
            let scale = self.scale;
            let under = Under::Target(&target.view, target.size);
            draws += self.record_list(
                &mut fx,
                encoder,
                cx,
                (&target.view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)),
                (&pipelines, group0),
                &l.steps,
                (&under, origin.map(|v| v / scale)),
            );
            draws += self.run_filter(
                &mut fx,
                encoder,
                cx,
                k,
                &l.filter,
                Source::Drawn(&target.view, l.level),
            );
            // Kept from the next frame on, if it drew.
            let drew = fx.results[k].is_some();
            fx.kept[k] = drew;
        }
        fx.filters.flush(cx.queue);
        draws
    }

    /// Draws the main list into `view` (in the pass's format, loaded with
    /// `load`), ending its pass at each backdrop to capture what `under`
    /// says is under it. Returns the draws.
    pub fn record_main(
        &self,
        encoder: &mut dyn Passes,
        cx: &GroupCx<'_>,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        under: Under<'_>,
    ) -> u32 {
        let (Some(group), Some(pipelines)) = (&self.group, self.blend_pipelines(&self.pipelines))
        else {
            return 0;
        };
        let mut fx = self.fx.borrow_mut();
        let mut draws = self.record_list(
            &mut fx,
            encoder,
            cx,
            (view, load),
            (&pipelines, group),
            &self.main,
            (&under, [0.0; 2]),
        );
        if self.has_glow {
            let Fx { bloom, results, .. } = &mut *fx;
            draws += bloom.record(
                self,
                encoder,
                cx,
                view,
                self.screen_size,
                self.scale,
                results,
            );
        }
        draws
    }

    /// Draws `steps` into `target` with `pass` (the blend pipelines and group 0),
    /// a pass a stretch, capturing for each backdrop what `under` (the
    /// target as a texture, its top left at `origin` CSS px) holds.
    #[allow(clippy::too_many_arguments)]
    fn record_list(
        &self,
        fx: &mut Fx,
        encoder: &mut dyn Passes,
        cx: &GroupCx<'_>,
        (view, mut load): (&wgpu::TextureView, wgpu::LoadOp<wgpu::Color>),
        (pipelines, group0): (&[&wgpu::RenderPipeline; 4], &wgpu::BindGroup),
        steps: &[Step],
        (under, origin): (&Under<'_>, [f32; 2]),
    ) -> u32 {
        let mut draws = 0;
        for step in steps {
            match step {
                Step::Runs(runs) => {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("ui paint"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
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
                    load = wgpu::LoadOp::Load;
                    pass.set_bind_group(0, group0, &[]);
                    draws += self.draw_runs(&mut pass, fx, pipelines, runs.clone(), cx.group1);
                }
                Step::Backdrops(groups) => {
                    let tag = under_tag(under);
                    for batch in groups {
                        if let Some(&lead) = batch.first() {
                            let kept = fx.capture_kept.get(lead) == Some(&true)
                                && fx
                                    .captures
                                    .get(lead)
                                    .and_then(Option::as_ref)
                                    .is_some_and(|c| c.under == tag);
                            if !kept {
                                fx.results[lead] = None;
                                fx.views[lead] = None;
                                draws += self.capture(fx, encoder, cx, lead, under, origin);
                                let key = self.capture_keys.get(lead).and_then(|c| c.as_ref());
                                let images = key.and_then(|k| k.images(cx));
                                if let Some(c) = fx.captures.get_mut(lead) {
                                    *c = match (key, images, &fx.views[lead], &fx.results[lead]) {
                                        (Some(key), Some(images), Some(view), Some(bind)) => {
                                            Some(KeptCapture {
                                                key: key.key,
                                                under: tag,
                                                images,
                                                view: view.clone(),
                                                bind: bind.clone(),
                                            })
                                        }
                                        _ => None,
                                    };
                                }
                            }
                            if let Some(shared) = fx.results[lead].clone() {
                                for &m in &batch[1..] {
                                    fx.results[m] = Some(shared.clone());
                                }
                            }
                        }
                    }
                }
                &Step::Blend(k) => draws += self.blend_over(fx, encoder, cx, k, under, origin),
            }
        }
        fx.filters.flush(cx.queue);
        draws
    }

    /// Programmable blend (`Overlay`, `SoftLight`, `ColorDodge`) of filter
    /// group `k`'s rendered subtree over what `under` currently holds.
    fn blend_over(
        &self,
        fx: &mut Fx,
        encoder: &mut dyn Passes,
        cx: &GroupCx<'_>,
        k: usize,
        under: &Under<'_>,
        origin: [f32; 2],
    ) -> u32 {
        let l = &self.layers[k];
        let (Some(mode), Some(src_view)) = (l.prog_blend, fx.views.get(k).and_then(|v| v.clone()))
        else {
            return 0;
        };
        let scale = self.scale;
        let size = (l.rect[2] as u32, l.rect[3] as u32);
        let layer_origin = [l.rect[0] as f32 / scale, l.rect[1] as f32 / scale];
        let (source, over_layer) = match (under, &self.layer) {
            (Under::Target(view, cap_size), _) => (
                Source::Capture(Capture {
                    view,
                    origin,
                    scale,
                    decode: false,
                    encode: false,
                    size: *cap_size,
                }),
                false,
            ),
            (Under::Layer(true), Some(layer)) => (
                Source::Capture(Capture {
                    view: &layer.behind_view,
                    origin: [0.0; 2],
                    scale,
                    decode: false,
                    encode: true,
                    size: layer.size,
                }),
                true,
            ),
            (Under::Layer(false), Some(layer)) => (
                Source::Capture(Capture {
                    view: &layer.view,
                    origin: [0.0; 2],
                    scale,
                    decode: false,
                    encode: false,
                    size: layer.size,
                }),
                false,
            ),
            _ => return 0,
        };
        let everywhere = [-1.0e9, -1.0e9, 2.0e9, 2.0e9];
        let prim = |op, inputs| UiFilterPrimitive {
            op,
            inputs,
            subregion: everywhere,
            srgb: false,
        };
        let primitives = if over_layer {
            vec![
                prim(UiFilterOp::Layer { layer: 0 }, [UiFilterInput::Source; 2]),
                prim(
                    UiFilterOp::Composite {
                        op: UiFilterComposite::Over,
                        k: [0.0; 4],
                    },
                    [UiFilterInput::Result(0), UiFilterInput::Source],
                ),
                prim(UiFilterOp::Layer { layer: 1 }, [UiFilterInput::Source; 2]),
                prim(
                    UiFilterOp::Blend(mode),
                    [UiFilterInput::Result(2), UiFilterInput::Result(1)],
                ),
            ]
        } else {
            vec![
                prim(UiFilterOp::Layer { layer: 1 }, [UiFilterInput::Source; 2]),
                prim(
                    UiFilterOp::Blend(mode),
                    [UiFilterInput::Result(0), UiFilterInput::Source],
                ),
            ]
        };
        let filter = UiFilter {
            primitives,
            space: UiFilter::CSS,
        };
        let paint_layer = self.layer.as_ref().map(|pl| (pl.view.clone(), pl.size));
        let layer_input = move |idx: u32| match idx {
            0 => paint_layer.clone().map(|(view, sz)| LayerInput {
                view,
                origin: [0.0; 2],
                scale,
                size: sz,
            }),
            1 => Some(LayerInput {
                view: src_view.clone(),
                origin: layer_origin,
                scale,
                size,
            }),
            _ => None,
        };
        let inputs = Inputs {
            white: &self.blank,
            texture_view: cx.texture_view,
            layer: &layer_input,
        };
        let Some(prepared) = fx.filters.prepare(
            cx.device,
            cx.queue,
            Some(&filter),
            source,
            size,
            layer_origin,
            scale,
            &inputs,
            false,
            true,
        ) else {
            return 0;
        };
        let draws = fx.filters.record(encoder, &prepared);
        fx.filters.done(&prepared);
        if draws < prepared.passes() {
            return draws;
        }
        let result = prepared.result;
        let bind = match fx.binds.iter().find(|(v, _)| *v == result) {
            Some((_, b)) => b.clone(),
            None => {
                let b = og_gpu::sprite_bind_group(
                    cx.device, cx.queue, cx.layout, &result, cx.sampler, [0.0; 4],
                );
                fx.binds.push((result.clone(), b.clone()));
                b
            }
        };
        fx.views[k] = Some(result.clone());
        fx.results[k] = Some(bind);
        draws
    }

    /// Backdrop `k`'s capture of what `under` holds below it, filtered.
    fn capture(
        &self,
        fx: &mut Fx,
        encoder: &mut dyn Passes,
        cx: &GroupCx<'_>,
        k: usize,
        under: &Under<'_>,
        origin: [f32; 2],
    ) -> u32 {
        let l = &self.layers[k];
        let scale = self.scale;
        let (source, filter) = match (under, &self.layer) {
            (Under::Target(view, size), _) => (
                Source::Capture(Capture {
                    view,
                    origin,
                    scale,
                    decode: false,
                    encode: false,
                    size: *size,
                }),
                &l.filter,
            ),
            // The pass's own layer as drawn so far over the copy of the
            // output under it (stored in light, encoded as it is read).
            (Under::Layer(true), Some(layer)) => (
                Source::Capture(Capture {
                    view: &layer.behind_view,
                    origin: [0.0; 2],
                    scale,
                    decode: false,
                    encode: true,
                    size: layer.size,
                }),
                l.filter_over.as_ref().unwrap_or(&l.filter),
            ),
            (Under::Layer(false), Some(layer)) => (
                Source::Capture(Capture {
                    view: &layer.view,
                    origin: [0.0; 2],
                    scale,
                    decode: false,
                    encode: false,
                    size: layer.size,
                }),
                &l.filter,
            ),
            _ => return 0,
        };
        self.run_filter(fx, encoder, cx, k, filter, source)
    }

    /// Runs `filter` over `source` into layer `k`'s rectangle and binds
    /// the result for its composite.
    fn run_filter(
        &self,
        fx: &mut Fx,
        encoder: &mut dyn Passes,
        cx: &GroupCx<'_>,
        k: usize,
        filter: &UiFilter,
        source: Source<'_>,
    ) -> u32 {
        let l = &self.layers[k];
        let scale = self.scale;
        let size = (l.rect[2] as u32, l.rect[3] as u32);
        let origin = [l.rect[0] as f32 / scale, l.rect[1] as f32 / scale];
        let paint_layer = self.layer.as_ref().map(|l| (l.view.clone(), l.size));
        let layer_input = move |_: u32| {
            paint_layer.clone().map(|(view, size)| LayerInput {
                view,
                origin: [0.0; 2],
                scale,
                size,
            })
        };
        let inputs = Inputs {
            white: &self.blank,
            texture_view: cx.texture_view,
            layer: &layer_input,
        };
        // A material alone reads its subtree directly. The filter runner
        // has no work (and no pooled result) for an empty filter list.
        let (result, mut draws) = if filter.primitives.is_empty()
            && let Source::Drawn(view, _) = &source
        {
            ((*view).clone(), 0)
        } else {
            let Some(prepared) = fx.filters.prepare(
                cx.device,
                cx.queue,
                Some(filter),
                source,
                size,
                origin,
                scale,
                &inputs,
                true,
                true,
            ) else {
                return 0;
            };
            let draws = fx.filters.record(encoder, &prepared);
            fx.filters.done(&prepared);
            if draws < prepared.passes() {
                return draws;
            }
            (prepared.result, draws)
        };
        if !l.backdrop && l.material.is_some() {
            fx.pre_material_views[k] = Some(result.clone());
            fx.pre_material_kept[k] = true;
        }
        let result = if let Some(binding) = l.material {
            let Some(result) = fx.materials.record(
                encoder,
                cx,
                k,
                binding,
                &result,
                size,
                [size.0 as f32 / scale, size.1 as f32 / scale],
            ) else {
                return draws;
            };
            draws += 1;
            result
        } else {
            result
        };
        let bind = match fx.binds.iter().find(|(v, _)| *v == result) {
            Some((_, b)) => b.clone(),
            None => {
                let b = og_gpu::sprite_bind_group(
                    cx.device, cx.queue, cx.layout, &result, cx.sampler, [0.0; 4],
                );
                fx.binds.push((result.clone(), b.clone()));
                b
            }
        };
        fx.views[k] = Some(result.clone());
        fx.results[k] = Some(bind);
        draws
    }

    /// Copies `target`, the texture the layer is about to be drawn over,
    /// into the layer's copy of what is behind it. Returns the copies.
    pub fn copy_behind(&self, encoder: &mut dyn Passes, target: &wgpu::Texture) -> u32 {
        let Some(layer) = &self.layer else {
            return 0;
        };
        encoder.raw().copy_texture_to_texture(
            target.as_image_copy(),
            layer.behind.as_image_copy(),
            wgpu::Extent3d {
                width: layer.size.0.min(target.width()),
                height: layer.size.1.min(target.height()),
                depth_or_array_layers: 1,
            },
        );
        1
    }

    /// Draws the layer over `pass`'s target, the output: what the pass
    /// blended in it stays as blended. With `over` (after
    /// [`Self::copy_behind`]), its translucent pixels meet what is behind
    /// them in encoded values too, as on an sRGB output; without it (a
    /// target the renderer cannot copy, a caller's view), in the output's
    /// own light. Returns the draws.
    pub fn composite<'p>(&'p self, pass: &mut wgpu::RenderPass<'p>, over: bool) -> u32 {
        let (Some(group), Some(layer), Some((blended, behind))) =
            (&self.group, &self.layer, &self.composite)
        else {
            return 0;
        };
        let Some(pipeline) = (if over { behind } else { blended }).get() else {
            return 0;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_bind_group(1, &layer.group, &[]);
        if over {
            pass.set_bind_group(2, &layer.behind_group, &[]);
        }
        pass.draw(0..3, 0..1);
        1
    }
}

fn hash_f32(v: f32, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    v.to_bits().hash(h);
}

fn hash_f32_slice(slice: &[f32], h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    slice.len().hash(h);
    for &v in slice {
        v.to_bits().hash(h);
    }
}

fn hash_transfer(t: &filter::UiTransfer, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    match t {
        filter::UiTransfer::Identity => 0u8.hash(h),
        filter::UiTransfer::Table(vals) => {
            1u8.hash(h);
            hash_f32_slice(vals, h);
        }
        filter::UiTransfer::Discrete(vals) => {
            2u8.hash(h);
            hash_f32_slice(vals, h);
        }
        filter::UiTransfer::Linear { slope, intercept } => {
            3u8.hash(h);
            hash_f32(*slope, h);
            hash_f32(*intercept, h);
        }
        filter::UiTransfer::Gamma {
            amplitude,
            exponent,
            offset,
        } => {
            4u8.hash(h);
            hash_f32(*amplitude, h);
            hash_f32(*exponent, h);
            hash_f32(*offset, h);
        }
    }
}

fn hash_light(l: &filter::UiLight, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    match *l {
        filter::UiLight::Distant { azimuth, elevation } => {
            0u8.hash(h);
            hash_f32(azimuth, h);
            hash_f32(elevation, h);
        }
        filter::UiLight::Point { at } => {
            1u8.hash(h);
            hash_f32_slice(&at.to_array(), h);
        }
        filter::UiLight::Spot {
            at,
            points_at,
            exponent,
            cone,
        } => {
            2u8.hash(h);
            hash_f32_slice(&at.to_array(), h);
            hash_f32_slice(&points_at.to_array(), h);
            hash_f32(exponent, h);
            cone.is_some().hash(h);
            if let Some(c) = cone {
                hash_f32(c, h);
            }
        }
    }
}

fn hash_filter_input(i: UiFilterInput, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    match i {
        UiFilterInput::Source => 0u8.hash(h),
        UiFilterInput::SourceAlpha => 1u8.hash(h),
        UiFilterInput::Result(n) => {
            2u8.hash(h);
            n.hash(h);
        }
    }
}

fn hash_filter(f: &UiFilter, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    hash_f32_slice(&f.space, h);
    f.primitives.len().hash(h);
    for p in &f.primitives {
        hash_filter_input(p.inputs[0], h);
        hash_filter_input(p.inputs[1], h);
        hash_f32_slice(&p.subregion, h);
        p.srgb.hash(h);
        match &p.op {
            UiFilterOp::Blur { std_dev } => {
                0u8.hash(h);
                hash_f32_slice(std_dev, h);
            }
            UiFilterOp::Offset { d } => {
                1u8.hash(h);
                hash_f32_slice(d, h);
            }
            UiFilterOp::DropShadow { std_dev, d, color } => {
                2u8.hash(h);
                hash_f32_slice(std_dev, h);
                hash_f32_slice(d, h);
                hash_f32_slice(color, h);
            }
            UiFilterOp::Flood { color } => {
                3u8.hash(h);
                hash_f32_slice(color, h);
            }
            UiFilterOp::Composite { op, k } => {
                4u8.hash(h);
                (*op as u8).hash(h);
                hash_f32_slice(k, h);
            }
            UiFilterOp::Blend(b) => {
                5u8.hash(h);
                (*b as u32).hash(h);
            }
            UiFilterOp::ColorMatrix(m) => {
                6u8.hash(h);
                hash_f32_slice(m, h);
            }
            UiFilterOp::ComponentTransfer(ts) => {
                7u8.hash(h);
                for t in ts.iter() {
                    hash_transfer(t, h);
                }
            }
            UiFilterOp::Morphology { radius, dilate } => {
                8u8.hash(h);
                hash_f32_slice(radius, h);
                dilate.hash(h);
            }
            UiFilterOp::Displacement { scale, channels } => {
                9u8.hash(h);
                hash_f32(*scale, h);
                channels.hash(h);
            }
            UiFilterOp::Turbulence {
                base_frequency,
                octaves,
                seed,
                stitch,
                fractal,
                user,
                tile,
            } => {
                10u8.hash(h);
                hash_f32_slice(base_frequency, h);
                octaves.hash(h);
                hash_f32(*seed, h);
                stitch.hash(h);
                fractal.hash(h);
                hash_f32_slice(user, h);
                hash_f32_slice(tile, h);
            }
            UiFilterOp::Image { texture, uv, rect } => {
                11u8.hash(h);
                texture.to_bits().hash(h);
                hash_f32_slice(uv, h);
                hash_f32_slice(rect, h);
            }
            UiFilterOp::Layer { layer } => {
                12u8.hash(h);
                layer.hash(h);
            }
            UiFilterOp::Tile { tile } => {
                13u8.hash(h);
                hash_f32_slice(tile, h);
            }
            UiFilterOp::Lighting {
                specular,
                surface_scale,
                constant,
                exponent,
                color,
                light,
                kernel_unit,
            } => {
                14u8.hash(h);
                specular.hash(h);
                hash_f32(*surface_scale, h);
                hash_f32(*constant, h);
                hash_f32(*exponent, h);
                hash_f32_slice(color, h);
                hash_light(light, h);
                kernel_unit.is_some().hash(h);
                if let Some(ku) = kernel_unit {
                    hash_f32_slice(ku, h);
                }
            }
            UiFilterOp::Merge => 15u8.hash(h),
            UiFilterOp::Convolve {
                order,
                kernel,
                divisor,
                bias,
                target,
                edge,
                preserve_alpha,
                kernel_unit,
            } => {
                16u8.hash(h);
                order.hash(h);
                hash_f32_slice(kernel, h);
                hash_f32(*divisor, h);
                hash_f32(*bias, h);
                target.hash(h);
                edge.hash(h);
                preserve_alpha.hash(h);
                kernel_unit.is_some().hash(h);
                if let Some(ku) = kernel_unit {
                    hash_f32_slice(ku, h);
                }
            }
        }
    }
}

fn hash_material(m: Option<og_draw::paint::PaintMaterial>, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    match m {
        None => 0u8.hash(h),
        Some(m) => {
            1u8.hash(h);
            m.builtin.hash(h);
            m.shader.index().hash(h);
            for row in &m.params {
                hash_f32_slice(row, h);
            }
        }
    }
}

fn hash_bind(b: Option<PaintBind>, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    match b {
        None => 0u8.hash(h),
        Some(PaintBind::White) => 1u8.hash(h),
        Some(PaintBind::Texture(t)) => {
            2u8.hash(h);
            t.to_bits().hash(h);
        }
        Some(PaintBind::Glyphs(tier, page)) => {
            3u8.hash(h);
            tier.hash(h);
            page.hash(h);
        }
        Some(PaintBind::Group(g)) => {
            4u8.hash(h);
            g.hash(h);
        }
    }
}

fn hash_gradient_entry(
    gi: usize,
    gradient_rows: &[[f32; 4]],
    stop_rows: &[[f32; 4]],
    h: &mut impl std::hash::Hasher,
) {
    use std::hash::Hash;
    let base = 5 * gi;
    if let Some(rows) = gradient_rows.get(base..base + 5) {
        bytemuck::cast_slice::<[f32; 4], u8>(rows).hash(h);
        let first = rows[0][1].max(0.0) as usize;
        let count = rows[0][2].max(0.0) as usize;
        if let Some(stops) = stop_rows.get(2 * first..2 * (first + count)) {
            bytemuck::cast_slice::<[f32; 4], u8>(stops).hash(h);
        }
    }
}

fn hash_quad_tables(
    q: &PaintGpu,
    gradient_rows: &[[f32; 4]],
    stop_rows: &[[f32; 4]],
    transform_rows: &[[f32; 8]],
    h: &mut impl std::hash::Hasher,
) {
    use std::hash::Hash;
    if let Some(xf) = transform_rows.get(q.k[3] as usize) {
        bytemuck::bytes_of(xf).hash(h);
    }
    let kind = q.k[0];
    if kind == PaintKind::Gradient as u32
        || (kind == PaintKind::Border as u32 && (q.k[2] & og_draw::paint::BORDER_GRADIENT) != 0)
    {
        hash_gradient_entry(q.k[1] as usize, gradient_rows, stop_rows, h);
    } else if kind == PaintKind::Border as u32 && (q.k[2] & og_draw::paint::BORDER_FOUR_COLORS) != 0
    {
        let first = q.k[1] as usize;
        if let Some(stops) = stop_rows.get(2 * first..2 * (first + 4)) {
            bytemuck::cast_slice::<[f32; 4], u8>(stops).hash(h);
        }
    } else if kind == PaintKind::Raster as u32 && q.k[1] != GlyphTier::Color as u32 && q.w[0] > 0.5
    {
        hash_gradient_entry(q.w[0] as usize - 1, gradient_rows, stop_rows, h);
    } else if kind == PaintKind::Path as u32 {
        if (q.k[1] & og_draw::paint::PATH_GRADIENT) != 0 {
            hash_gradient_entry(q.k[2] as usize, gradient_rows, stop_rows, h);
        }
        let first = q.p[0].max(0.0) as usize;
        let header = q.p[1].max(0.0) as usize;
        let nb = q.p[2].max(0.0) as usize;
        if nb > 0 {
            if let Some(curves) = gradient_rows.get(first..header) {
                bytemuck::cast_slice::<[f32; 4], u8>(curves).hash(h);
            }
            if let Some(hdr) = gradient_rows.get(header..header + 2 + nb) {
                bytemuck::cast_slice::<[f32; 4], u8>(hdr).hash(h);
                for head in &hdr[2..] {
                    let start = head[0].max(0.0) as usize;
                    let count = head[1].max(0.0) as usize;
                    let rows = count.div_ceil(4);
                    if let Some(list) = gradient_rows.get(start..start + rows) {
                        bytemuck::cast_slice::<[f32; 4], u8>(list).hash(h);
                    }
                }
            }
        }
    }
    if q.w[3] > 0.5 {
        hash_gradient_entry(q.w[3] as usize - 1, gradient_rows, stop_rows, h);
    }
    if q.f[0] != 0 {
        let fi = (q.f[0] - 1) as usize;
        if let Some(mat) = gradient_rows.get(fi..fi + 5) {
            bytemuck::cast_slice::<[f32; 4], u8>(mat).hash(h);
        }
    }
    let mut next_round = q.f[1];
    let mut steps = 0u32;
    while next_round != 0 && steps < 64 {
        steps += 1;
        let ri = (next_round - 1) as usize;
        let Some(rows) = gradient_rows.get(ri..ri + 5) else {
            break;
        };
        bytemuck::cast_slice::<[f32; 4], u8>(rows).hash(h);
        next_round = rows[3][3].max(0.0) as u32;
    }
}

#[allow(clippy::too_many_arguments)]
fn print_layer(
    l: &GroupLayer,
    scale: f32,
    gpu: &[PaintGpu],
    binds: &[Option<PaintBind>],
    blends: &[u8],
    gradient_rows: &[[f32; 4]],
    stop_rows: &[[f32; 4]],
    transform_rows: &[[f32; 8]],
) -> u64 {
    use std::hash::{Hash, Hasher};
    if l.backdrop {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    l.rect.hash(&mut h);
    (l.level, l.unit, scale.to_bits()).hash(&mut h);
    hash_filter(&l.filter, &mut h);
    hash_material(l.material, &mut h);
    let span = l.quad_inst as usize + 1..l.end_inst as usize;
    bytemuck::cast_slice::<PaintGpu, u8>(&gpu[span.clone()]).hash(&mut h);
    for b in &binds[span.clone()] {
        hash_bind(*b, &mut h);
    }
    blends[span.clone()].hash(&mut h);
    for gq in &gpu[span] {
        hash_quad_tables(gq, gradient_rows, stop_rows, transform_rows, &mut h);
    }
    h.finish()
}

fn round_chain_moved(paint: &Paint, mut round_idx: u32, moved: &[bool]) -> bool {
    let mut steps = 0u32;
    while round_idx != 0 && steps < 64 {
        steps += 1;
        let Some(r) = paint.rounds.get((round_idx - 1) as usize) else {
            break;
        };
        if moved.get(r.xf as usize).copied().unwrap_or(false) {
            return true;
        }
        round_idx = r.parent;
    }
    false
}

/// Whether `retable()` must bail out to a full `resolve()` given which
/// transforms moved. Unrelated animated transforms while a non-hoisted
/// backdrop sits on screen do NOT bail; moving a backdrop's own transform/clip,
/// any transform inside a filter group, or any transform when backdrops were
/// hoisted across quads does bail.
fn retable_bails(paint: &Paint, moved: &[bool], main: &[Step]) -> bool {
    if !moved.iter().any(|&m| m) {
        return false;
    }
    let moved_at = |xf: u32| moved.get(xf as usize).copied().unwrap_or(false);
    // If any Step::Backdrops hoisted/merged multiple backdrops together, a
    // moving quad between them could change overlap and invalidate hoisting.
    if main.iter().any(|s| {
        matches!(
            s,
            Step::Backdrops(batches) if batches.len() > 1 || batches.iter().any(|b| b.len() > 1)
        )
    }) {
        return true;
    }
    paint.groups.iter().any(|g| {
        if moved_at(g.xf) {
            return true;
        }
        if g.backdrop {
            paint
                .quads
                .get(g.quad as usize)
                .is_some_and(|q| moved_at(q.xf) || round_chain_moved(paint, q.round, moved))
        } else {
            let start = (g.quad as usize + 1).min(paint.quads.len());
            let end = (g.end as usize).min(paint.quads.len());
            paint.quads[start..end]
                .iter()
                .any(|q| moved_at(q.xf) || round_chain_moved(paint, q.round, moved))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_draw::paint::{PaintGroup, PaintQuad};
    use og_draw::ui::UiBlend;

    #[test]
    fn cover_needs_every_output_pixel_and_known_alpha() {
        use bytemuck::Zeroable;
        let mut paint = Paint {
            height: 100.0,
            ..Default::default()
        };
        paint.quads.push(PaintQuad {
            kind: PaintKind::Image as u32,
            b: og_draw::paint::IMAGE_FILL,
            rect: [0.0, 0.0, 200.0, 100.0],
            clip: [0.0, 0.0, 200.0, 100.0],
            color: [1.0; 4],
            ..PaintQuad::zeroed()
        });
        let covers = |paint: &Paint, size, any, opaque: bool| {
            PaintRenderer::covers_output(paint, size, any, |_| opaque)
        };
        let full = |paint: &Paint| covers(paint, (400, 200), false, true).is_some();
        assert!(full(&paint));
        assert_eq!(covers(&paint, (401, 200), false, true), None);
        assert_eq!(covers(&paint, (400, 200), false, false), None);
        // Under a loading screen that fades, the scene is still seen.
        let any = |paint: &Paint| covers(paint, (400, 200), true, true);
        let group = |quad, end| PaintGroup {
            quad,
            end,
            first: 0,
            count: 0,
            xf: 0,
            backdrop: false,
            material: None,
        };
        let composite = |a| PaintQuad {
            kind: PaintKind::Group as u32,
            a,
            ..PaintQuad::zeroed()
        };
        assert_eq!(any(&paint), Some(0));
        paint.quads.insert(0, composite(0));
        assert_eq!(any(&paint), Some(1));
        paint.groups.push(group(0, 2));
        assert_eq!(any(&paint), None);
        // What stands under it is not drawn with it, and what stands over it
        // names the groups it did.
        paint.groups[0].end = 1;
        paint.quads.extend([composite(1), PaintQuad::zeroed()]);
        paint.groups.push(group(2, 4));
        let alone = paint.from_quad(any(&paint).expect("covers"));
        assert_eq!(alone.quads.len(), 3);
        assert_eq!(alone.quads[1].a, 0);
        assert_eq!(alone.groups, [group(1, 3)]);
        assert_ne!(alone.generation, paint.generation);
        paint.groups.clear();
        paint.quads.truncate(2);
        paint.quads.remove(0);
        paint.alphas = vec![0.99];
        assert!(!full(&paint));
        paint.alphas[0] = 1.0;
        paint.quads[0].clip[0] = 0.5;
        assert!(!full(&paint));
    }

    fn make_layer(quad_inst: u32, end_inst: u32) -> GroupLayer {
        GroupLayer {
            backdrop: false,
            material: None,
            prog_blend: None,
            quad_inst,
            end_inst,
            rect: [0, 0, 100, 100],
            unit: 1,
            level: 0,
            steps: Vec::new(),
            filter: UiFilter::default(),
            filter_over: None,
        }
    }

    #[test]
    fn group_prog_blend_routes_multiply_and_all_14_programmable_modes() {
        assert_eq!(group_prog_blend(0), None);
        assert_eq!(group_prog_blend(1), None);
        assert_eq!(group_prog_blend(2), None);
        let expected = [
            (3, UiBlend::Multiply),
            (4, UiBlend::Overlay),
            (5, UiBlend::SoftLight),
            (6, UiBlend::ColorDodge),
            (7, UiBlend::Darken),
            (8, UiBlend::Lighten),
            (9, UiBlend::ColorBurn),
            (10, UiBlend::HardLight),
            (11, UiBlend::Difference),
            (12, UiBlend::Exclusion),
            (13, UiBlend::Hue),
            (14, UiBlend::Saturation),
            (15, UiBlend::Color),
            (16, UiBlend::Luminosity),
        ];
        for (code, mode) in expected {
            assert_eq!(group_prog_blend(code), Some(mode));
        }
        assert_eq!(group_prog_blend(17), None);
    }

    #[test]
    fn hash_material_distinguishes_builtin_variants_and_texture_mask_emits_in_composite() {
        use std::hash::Hasher;
        let hash_of = |m| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            hash_material(m, &mut h);
            h.finish()
        };
        let a =
            og_draw::paint::PaintMaterial::builtin(og_draw::ui::UiBuiltin::Shine, [[0.0; 4]; 4]);
        let b =
            og_draw::paint::PaintMaterial::builtin(og_draw::ui::UiBuiltin::Hologram, [[0.0; 4]; 4]);
        assert_ne!(hash_of(Some(a)), hash_of(Some(b)));

        let tex = TextureHandle::from_slot(3).unwrap();
        let f = filter_of(
            &[PaintEffect::TextureMask {
                texture: tex,
                uv: [0.0, 0.0, 1.0, 1.0],
                rect: [10.0, 20.0, 100.0, 50.0],
            }],
            &[],
            og_draw::paint::IDENTITY,
            Vec::new(),
            UiFilterInput::Source,
        );
        assert_eq!(f.primitives.len(), 2);
        assert!(matches!(
            f.primitives[0].op,
            UiFilterOp::Image { texture, .. } if texture == tex
        ));
        assert!(matches!(
            f.primitives[1].op,
            UiFilterOp::Composite {
                op: UiFilterComposite::In,
                ..
            }
        ));
    }

    #[test]
    fn print_layer_hashes_only_referenced_table_entries() {
        let layer = make_layer(0, 2);
        let group_quad = PaintGpu::default();
        // Child quad inside the group: uses transform 1, gradient 0 (stops 0..2),
        // colour matrix at gradient_rows[10..15] (f[0] = 11), 5-row round clip at
        // gradient_rows[15..20] (f[1] = 16).
        let child = PaintGpu {
            k: [PaintKind::Gradient as u32, 0, 0, 1],
            f: [11, 16, 0, 0],
            ..Default::default()
        };
        let gpu = [group_quad, child];
        let binds = [Some(PaintBind::Group(0)), None];
        let blends = [0u8, 0u8];

        let mut transforms = vec![
            og_draw::paint::IDENTITY,
            [1.0, 0.0, 0.0, 1.0, 10.0, 20.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 1.0, 99.0, 99.0, 0.0, 0.0], // unrelated transform 2
        ];
        // Gradient 0 (rows 0..5, stops 0..2), Gradient 1 (rows 5..10, unrelated),
        // ColorMatrix (rows 10..15), 5-row Round clip (rows 15..20).
        let mut gradients = vec![[0.0; 4]; 20];
        gradients[0] = [0.0, 0.0, 2.0, 0.0]; // first=0, count=2
        gradients[5] = [0.0, 2.0, 2.0, 0.0]; // unrelated gradient 1
        gradients[10] = [1.0, 0.0, 0.0, 0.0];
        gradients[15] = [0.0, 0.0, 50.0, 50.0];
        gradients[18] = [0.0, 0.0, 0.0, 0.0]; // parent = 0
        gradients[19] = [0.0, 0.0, 1.0, 0.0]; // projective inverse row
        let mut stops = vec![
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
            // unrelated stops 2..4
            [0.0, 0.0, 1.0, 1.0],
            [0.0, 0.0, 0.0, 0.0],
            [1.0, 1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
        ];

        let base = print_layer(
            &layer,
            1.0,
            &gpu,
            &binds,
            &blends,
            &gradients,
            &stops,
            &transforms,
        );

        // Mutating unrelated transform, gradient, and stops must NOT change print.
        transforms[2][4] = 500.0;
        gradients[6][0] = 42.0;
        stops[4][2] = 0.25;
        let after_unrelated = print_layer(
            &layer,
            1.0,
            &gpu,
            &binds,
            &blends,
            &gradients,
            &stops,
            &transforms,
        );
        assert_eq!(base, after_unrelated);

        // Mutating the child's own transform MUST change print.
        transforms[1][4] = 11.0;
        assert_ne!(
            base,
            print_layer(
                &layer,
                1.0,
                &gpu,
                &binds,
                &blends,
                &gradients,
                &stops,
                &transforms,
            )
        );
        transforms[1][4] = 10.0;

        // Mutating the child's own stop MUST change print.
        stops[0][0] = 0.5;
        assert_ne!(
            base,
            print_layer(
                &layer,
                1.0,
                &gpu,
                &binds,
                &blends,
                &gradients,
                &stops,
                &transforms,
            )
        );
        stops[0][0] = 1.0;

        // Mutating the child's colour matrix MUST change print.
        gradients[10][0] = 0.5;
        assert_ne!(
            base,
            print_layer(
                &layer,
                1.0,
                &gpu,
                &binds,
                &blends,
                &gradients,
                &stops,
                &transforms,
            )
        );
        gradients[10][0] = 1.0;

        // Mutating the child's 5-row round clip (including projective row 4) MUST change print.
        gradients[19][0] = 0.001;
        assert_ne!(
            base,
            print_layer(
                &layer,
                1.0,
                &gpu,
                &binds,
                &blends,
                &gradients,
                &stops,
                &transforms,
            )
        );
    }

    #[test]
    fn retable_does_not_bail_for_unrelated_motion_with_backdrop() {
        let mut paint = Paint::default();
        paint.transforms = vec![
            og_draw::paint::IDENTITY,
            og_draw::paint::IDENTITY, // backdrop xf
            og_draw::paint::IDENTITY, // unrelated HUD element xf
        ];
        let backdrop_q = PaintQuad {
            rect: [0.0, 0.0, 200.0, 100.0],
            clip: [0.0, 0.0, 800.0, 600.0],
            color: [1.0; 4],
            radius: [0.0; 4],
            p: [0.0; 4],
            kind: PaintKind::Group as u32,
            a: 0,
            b: 0,
            xf: 1,
            alpha: 0,
            uv: [0.0; 4],
            wipe: [0.0; 4],
            mask: 0,
            filter: 0,
            round: 0,
            blend: 0,
        };
        let mut hud_q = backdrop_q;
        hud_q.kind = PaintKind::Solid as u32;
        hud_q.xf = 2;
        paint.quads = vec![backdrop_q, hud_q];
        paint.groups = vec![PaintGroup {
            quad: 0,
            end: 1,
            first: 0,
            count: 0,
            backdrop: true,
            xf: 1,
            material: None,
        }];
        let single_bd = vec![Step::Backdrops(vec![vec![0]])];

        // Moving unrelated transform 2 does NOT bail.
        assert!(!retable_bails(&paint, &[false, false, true], &single_bd));
        // Moving the backdrop's own transform 1 DOES bail.
        assert!(retable_bails(&paint, &[false, true, false], &single_bd));
        // Moving any transform when backdrops were hoisted/merged DOES bail.
        let hoisted_bd = vec![Step::Backdrops(vec![vec![0, 1]])];
        assert!(retable_bails(&paint, &[false, false, true], &hoisted_bd));
    }

    #[test]
    fn path_quad_and_round_depth_table_hashing() {
        use std::hash::Hasher;
        let path = og_draw::ui::path::UiPath {
            path: og_draw::ui::path::parse_svg_path("M -10 -10 L 10 -10 L 0 10 Z").unwrap(),
            fill_rule: og_draw::ui::path::UiFillRule::NonZero,
        };
        let mut gradients = vec![[0.0; 4]; 5]; // 1 ROUND_DEPTH clip at rows 0..5
        gradients[0] = [0.0, 0.0, 0.2, 0.03]; // inv_z
        gradients[1] = [0.35, 0.06, 0.0, 0.0];
        gradients[3] = [0.0, 0.0, 512.0, 0.0]; // ROUND_DEPTH flag
        let path_base = gradients.len();
        let pg = og_draw::ui::path::write(&path, 2.0, 0.1, &mut gradients).unwrap();
        let first = pg.geo[0] as usize;
        let header = pg.geo[1] as usize;
        let nb = pg.geo[2] as usize;
        for b in 0..nb {
            gradients[header + 2 + b][0] += 0.0; // already absolute since written directly into gradients
        }
        assert_eq!(first, path_base);
        let q = PaintGpu {
            k: [PaintKind::Path as u32, og_draw::paint::PATH_FILL, 0, 0],
            p: pg.geo,
            f: [0, 1, 0, 0], // references ROUND_DEPTH at row 0 (1-based)
            ..Default::default()
        };
        let transforms = vec![og_draw::paint::IDENTITY];
        let hash_of = |rows: &[[f32; 4]]| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            hash_quad_tables(&q, rows, &[], &transforms, &mut h);
            h.finish()
        };
        let base = hash_of(&gradients);
        // Mutating a curve coordinate changes the hash.
        gradients[first][0] += 1.0;
        assert_ne!(base, hash_of(&gradients));
        gradients[first][0] -= 1.0;
        // Mutating ROUND_DEPTH inv_z changes the hash.
        gradients[0][2] += 0.05;
        assert_ne!(base, hash_of(&gradients));
    }
}
