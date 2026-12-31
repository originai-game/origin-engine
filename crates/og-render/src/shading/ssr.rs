//! Screen-space reflections: stochastic,
//! hierarchical and temporally denoised, after FidelityFX SSSR (MIT,
//! `third_party/fidelityfx-sssr`) and Frostbite's stochastic SSR
//! (Stachowiak 2015). One graph pass, `FramePass::Ssr`, between the
//! depth-normal prepass (and the AO passes) and the main pass, records
//! `ssr.wgsl`'s compute passes:
//!
//! 1. the min-max depth pyramid of the prepass's view depth;
//! 2. one ray a pixel ([`ScreenSpaceReflections::resolution`] full), or a
//!    2x2 block (half, the default; the denoiser then runs on the blocks
//!    too, and a joint bilateral upsample by depth, normal and roughness
//!    writes the pixels), drawn from the GGX distribution of visible
//!    normals for the pixel's roughness (its grazing rim left out,
//!    Stachowiak's bias; each pixel's frames walk the R2 sequence) and
//!    marched through the pyramid (FidelityFX's hierarchical march and its
//!    hit validation); a hit
//!    reads the light the previous frame's lit image (TAA's history, or
//!    the main pass's copy that screen-space GI reads too) holds where the
//!    hit point was;
//! 3. the resolve: each pixel weighs its neighbours' rays by its own GGX
//!    lobe over each ray's pdf (Frostbite's ray reuse), so one ray a pixel
//!    resolves a glossy reflection;
//! 4. the spatial prefilter: the FidelityFX denoiser's edge-stopping blur
//!    over 15 Halton neighbours (normal, depth, roughness and distance from
//!    the local mean), wider as the lobe widens; mirrors skip it; at half
//!    resolution a second, a-trous pass at twice the step on rough lobes
//!    (Dammertz et al. 2010), since a block grid has a quarter of the rays;
//! 5. the temporal pass: the FidelityFX reflection denoiser's reprojection
//!    (a mirror follows its reflected point's parallax, a rough surface its
//!    own motion; a disoccluded history is dropped) and its temporal
//!    resolve (the history clipped to the neighbourhood's box, its
//!    variance averaged over four frames as SVGF's so a rough lobe's
//!    sparse tail keeps its spread, and a still history's box centred on
//!    the neighbourhood's mean over the last four frames, NRD's fast
//!    history; accumulated up to 32 samples on rough surfaces, 64 when
//!    still, and 8 on mirrors). The lit shaders read a copy of the
//!    frame's history.
//!
//! The result is the reflected radiance premultiplied by the share of the
//! lobe the screen resolved. Every lit shader that writes the prepass's
//! reflectivity reads it in the frame group (`frame.wgsl` `ssr_tex` and
//! `ssr_reflected`: a read-only storage texture, so it takes none of their
//! sixteen texture slots; `Frame.ssr` on for the main camera) and blends it
//! over the radiance the reflection probes, the probe GI's specular and
//! the environment give (`surface_reflection`), before the split-sum's
//! Fresnel: diffuse light is untouched, and where a ray leaves the screen,
//! hits the sky or is too rough to trace, the probes and the sky show.
//! The prepass carries the roughness and metalness (lindepth's second
//! channel); terrain and scattered copies write theirs too.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2};

use crate::AoResolution;
use crate::gpu::copy::GpuCopy;
use crate::gpu::layout::{sampler_entry, uniform_entry};

const SSR_WGSL: &str = wgsl_library!("ggx.wgsl", "light_leap.wgsl", "ssr.wgsl");

/// The passes' module source (`shaders.rs` validates both RG32 and Compat variants).
pub(crate) fn source(rg32_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, compose};
    let hiz_out = if rg32_storage {
        "@group(1) @binding(0) var hiz_out0: texture_storage_2d<rg32float, write>;\n\
         @group(1) @binding(19) var hiz_out1: texture_storage_2d<rg32float, write>;\n\
         @group(1) @binding(20) var hiz_out2: texture_storage_2d<rg32float, write>;\n\
         @group(1) @binding(21) var hiz_out3: texture_storage_2d<rg32float, write>;"
    } else {
        "@group(1) @binding(0) var hiz_out0: texture_storage_2d<rgba32float, write>;\n\
         @group(1) @binding(19) var hiz_out1: texture_storage_2d<rgba32float, write>;\n\
         @group(1) @binding(20) var hiz_out2: texture_storage_2d<rgba32float, write>;\n\
         @group(1) @binding(21) var hiz_out3: texture_storage_2d<rgba32float, write>;"
    };
    compose(&ShaderComposeRequest {
        source: SSR_WGSL,
        hooks: &[("ssr_hiz_out", hiz_out)],
        ..ShaderComposeRequest::new(SSR_WGSL)
    })
    .expect("valid ssr WGSL composition")
}

/// The format of every target the lit shaders and the passes read.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Screen-space reflections ([`crate::PostEffects::ssr`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSpaceReflections {
    /// How far a reflected ray travels, in world units. The hierarchical
    /// march's cost is bounded by `steps`, not by the distance.
    pub max_distance: f32,
    /// How far behind a surface a ray may pass and still hit it (world units),
    /// and 2 % of the surface's depth on top.
    pub thickness: f32,
    /// The hierarchical march's iterations (4 to 128).
    pub steps: u32,
    /// The fraction of the screen at its edges over which reflections fade out.
    pub fade: f32,
    /// Scales the reflection (0: none; 1 physical).
    pub intensity: f32,
    /// The roughest surface traced (0 to 1): rougher ones keep the probes'
    /// reflection, and the last quarter below it fades into them.
    pub max_roughness: f32,
    /// Half (the default): one ray a 2x2 block, denoised on the blocks and
    /// upsampled to the pixels by their depth, normal and roughness; Full:
    /// one ray a pixel, denoised at full resolution.
    pub resolution: AoResolution,
}

impl Default for ScreenSpaceReflections {
    fn default() -> Self {
        ScreenSpaceReflections {
            max_distance: 1000.0,
            thickness: 0.3,
            steps: 64,
            fade: 0.15,
            intensity: 1.0,
            max_roughness: 0.6,
            resolution: AoResolution::Half,
        }
    }
}

impl ScreenSpaceReflections {
    /// The main camera's `Frame.ssr` row: x 1 with reflections, y the
    /// intensity.
    pub(crate) fn frame_row(s: Option<&ScreenSpaceReflections>) -> [f32; 4] {
        match s {
            Some(s) => [1.0, s.intensity.clamp(0.0, 1.0), 0.0, 0.0],
            None => [0.0; 4],
        }
    }

    /// How many full-resolution pixels a ray texel spans in x and y.
    fn divisor(&self) -> u32 {
        match self.resolution {
            AoResolution::Full => 1,
            AoResolution::Half => 2,
        }
    }
}

/// `ssr.wgsl`'s `Ssr`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SsrUniform {
    proj: [[f32; 4]; 4],
    inv_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    inv_view: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    screen: [f32; 4],
    trace: [f32; 4],
    params: [f32; 4],
    flags: [f32; 4],
    ray: [f32; 4],
    chain: [f32; 4],
    jitter: [f32; 4],
    lit_offset: [f32; 4],
    /// The frame's exposure (`FrameUniform::exposure`), which the frame's
    /// pre-exposure pass copies in.
    exposure: [f32; 4],
}

/// The camera of the frame the reflections are traced for.
pub(crate) struct SsrCamera {
    /// World to view.
    pub view: Mat4,
    /// World to clip, including the prepass's raster jitter.
    pub view_proj: Mat4,
    /// Raster jitter in UV units; velocity itself excludes jitter.
    pub jitter: Vec2,
    /// TAA's lit history is unjittered; the opaque copy is not.
    pub unjittered_lit: bool,
    pub near: f32,
    pub far: f32,
}

/// The pixel of its 2x2 block a half-resolution ray traces on `frame`:
/// the four in turn, so four frames cover every pixel.
fn block_offset(frame: u64) -> [f32; 2] {
    [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]][(frame % 4) as usize]
}

/// The min-max depth pyramid's levels above the prepass's view depth
/// (level 0): two dispatches of four (`ssr.wgsl` `hiz_down`), the coarsest
/// a cell of 256 pixels.
const PYRAMID_LEVELS: u32 = 8;
/// The pyramid's (min, max) depths, in rg: `Rg32Float` under
/// `Caps::RG32_STORAGE` (halving VRAM/bandwidth), else `Rgba32Float` for
/// compatibility mode.
fn pyramid_format(rg32_storage: bool) -> wgpu::TextureFormat {
    if rg32_storage {
        wgpu::TextureFormat::Rg32Float
    } else {
        wgpu::TextureFormat::Rgba32Float
    }
}

/// The pyramid's level 1 for a `width` x `height` screen: half the screen
/// padded to 256 pixels, so that every level halves exactly.
fn pyramid_size(width: u32, height: u32) -> (u32, u32) {
    let pad = 1 << PYRAMID_LEVELS;
    (
        width.div_ceil(pad) * pad / 2,
        height.div_ceil(pad) * pad / 2,
    )
}

struct Pipelines {
    common: wgpu::BindGroupLayout,
    layouts: [wgpu::BindGroupLayout; 8],
    passes: [wgpu::ComputePipeline; 8],
    sampler: wgpu::Sampler,
}

/// The passes' indices in [`Pipelines`].
const HIZ_BASE: usize = 0;
const HIZ_REDUCE: usize = 1;
const TRACE: usize = 2;
const RESOLVE: usize = 3;
const PREFILTER: usize = 4;
const TEMPORAL: usize = 5;
const UPSAMPLE: usize = 6;
const PREFILTER_WIDE: usize = 7;

struct TargetGroups {
    base: wgpu::BindGroup,
    reduce: wgpu::BindGroup,
    resolve: wgpu::BindGroup,
    prefilter: wgpu::BindGroup,
    prefilter_wide: wgpu::BindGroup,
    temporal: [wgpu::BindGroup; 2],
    upsample: [wgpu::BindGroup; 2],
}

struct Targets {
    size: (u32, u32),
    divisor: u32,
    ray_size: (u32, u32),
    /// The pyramid's levels, and all of them in one view.
    hiz_levels: Vec<wgpu::TextureView>,
    hiz: wgpu::TextureView,
    ray_radiance: wgpu::TextureView,
    ray_hit: wgpu::TextureView,
    resolved: wgpu::TextureView,
    filtered: wgpu::TextureView,
    /// Ping-ponged by the frame's parity.
    history: [wgpu::TextureView; 2],
    history_textures: [wgpu::Texture; 2],
    meta: [wgpu::TextureView; 2],
    /// The neighbourhood's variance, accumulated over frames.
    spread: [wgpu::TextureView; 2],
    /// The neighbourhood's mean over the last four frames (the anti-lag's).
    fast: [wgpu::TextureView; 2],
    /// What the lit shaders read: the frame's history (full resolution)
    /// or its upsample (half), copied.
    lit: wgpu::TextureView,
    lit_texture: wgpu::Texture,
    /// At half resolution, what the upsample writes before the copy.
    upsampled: Option<(wgpu::TextureView, wgpu::Texture)>,
    /// The denoiser's guide: normal, depth and roughness in one texel.
    guide: wgpu::TextureView,
    /// Static bind groups over these targets' views, built once per target size.
    groups: Option<TargetGroups>,
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    mips: u32,
    extra_usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING
            | extra_usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Targets {
    /// What the temporal pass carries to the next frame: the history,
    /// its meta, spread and fast mean, both of each pair.
    fn history_resources(&self) -> Vec<&wgpu::Texture> {
        self.history
            .iter()
            .chain(&self.meta)
            .chain(&self.spread)
            .chain(&self.fast)
            .map(wgpu::TextureView::texture)
            .collect()
    }

    fn new(device: &wgpu::Device, size: (u32, u32), divisor: u32, rg32_storage: bool) -> Targets {
        let ray_size = (size.0.div_ceil(divisor), size.1.div_ceil(divisor));
        let scratch = wgpu::TextureUsages::empty();
        let kept = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let hiz = texture(
            device,
            "ssr depth pyramid",
            pyramid_size(size.0, size.1),
            pyramid_format(rg32_storage),
            PYRAMID_LEVELS,
            scratch,
        );
        let hiz_levels = crate::mips::level_views(&hiz, "ssr depth pyramid level");
        let view = |label: &str, size, format, extra| {
            texture(device, label, size, format, 1, extra).create_view(&Default::default())
        };
        // The denoiser runs on the ray grid; at half resolution the
        // upsample writes the full-resolution image the lit shaders read.
        let history_textures =
            [0, 1].map(|_| texture(device, "ssr history", ray_size, FORMAT, 1, kept));
        let lit_texture = texture(
            device,
            "ssr",
            size,
            FORMAT,
            1,
            wgpu::TextureUsages::COPY_DST,
        );
        Targets {
            size,
            divisor,
            ray_size,
            hiz_levels,
            hiz: hiz.create_view(&Default::default()),
            ray_radiance: view("ssr rays", ray_size, FORMAT, scratch),
            ray_hit: view("ssr ray hits", ray_size, FORMAT, scratch),
            resolved: view("ssr resolved", ray_size, FORMAT, scratch),
            filtered: view("ssr filtered", ray_size, FORMAT, scratch),
            history: [0, 1].map(|i| history_textures[i].create_view(&Default::default())),
            history_textures,
            meta: [0, 1].map(|_| view("ssr history meta", ray_size, FORMAT, kept)),
            spread: [0, 1].map(|_| view("ssr history spread", ray_size, FORMAT, kept)),
            fast: [0, 1].map(|_| view("ssr history fast", ray_size, FORMAT, kept)),
            lit: lit_texture.create_view(&Default::default()),
            lit_texture,
            upsampled: (divisor > 1).then(|| {
                let t = texture(
                    device,
                    "ssr upsampled",
                    size,
                    FORMAT,
                    1,
                    wgpu::TextureUsages::COPY_SRC,
                );
                (t.create_view(&Default::default()), t)
            }),
            guide: view("ssr guide", ray_size, FORMAT, scratch),
            groups: None,
        }
    }

    fn ensure_groups(&mut self, device: &wgpu::Device, p: &Pipelines) {
        if self.groups.is_some() {
            return;
        }
        let tex = wgpu::BindingResource::TextureView;
        let group = |pass: usize, resources: &[(u32, wgpu::BindingResource)]| {
            crate::volumetric::bind_at(device, "ssr pass", &p.layouts[pass], resources)
        };
        let outs = |first: usize| -> [(u32, wgpu::BindingResource); 4] {
            let at = [0u32, 19, 20, 21];
            std::array::from_fn(|k| (at[k], tex(&self.hiz_levels[first + k])))
        };
        let base = group(HIZ_BASE, &outs(0));
        let mut reduce_entries = outs(4).to_vec();
        reduce_entries.push((1, tex(&self.hiz_levels[3])));
        let reduce = group(HIZ_REDUCE, &reduce_entries);
        let resolve = group(
            RESOLVE,
            &[
                (6, tex(&self.ray_radiance)),
                (7, tex(&self.ray_hit)),
                (8, tex(&self.resolved)),
                (23, tex(&self.guide)),
            ],
        );
        let prefilter = group(
            PREFILTER,
            &[
                (9, tex(&self.resolved)),
                (15, tex(&self.filtered)),
                (23, tex(&self.guide)),
            ],
        );
        // At half resolution the wide pass filters the prefilter's output
        // into the ray radiance, which nothing reads after the resolve.
        let wide = self.divisor > 1;
        let prefilter_wide = group(
            PREFILTER_WIDE,
            &[
                (9, tex(&self.filtered)),
                (15, tex(&self.ray_radiance)),
                (23, tex(&self.guide)),
            ],
        );
        let temporal = [0usize, 1].map(|slot| {
            group(
                TEMPORAL,
                &[
                    (7, tex(&self.ray_hit)),
                    (
                        9,
                        tex(if wide {
                            &self.ray_radiance
                        } else {
                            &self.filtered
                        }),
                    ),
                    (16, tex(&self.resolved)),
                    (10, tex(&self.history[1 - slot])),
                    (11, tex(&self.meta[1 - slot])),
                    (12, tex(&self.history[slot])),
                    (13, tex(&self.meta[slot])),
                    (17, tex(&self.spread[1 - slot])),
                    (18, tex(&self.spread[slot])),
                    (14, tex(&self.fast[slot])),
                    (24, tex(&self.fast[1 - slot])),
                ],
            )
        });
        let upsample_dst = self.upsampled.as_ref().map_or(&self.lit, |u| &u.0);
        let upsample = [0usize, 1].map(|slot| {
            group(
                UPSAMPLE,
                &[
                    (10, tex(&self.history[slot])),
                    (23, tex(&self.guide)),
                    (25, tex(upsample_dst)),
                ],
            )
        });
        self.groups = Some(TargetGroups {
            base,
            reduce,
            resolve,
            prefilter,
            prefilter_wide,
            temporal,
            upsample,
        });
    }
}

/// [`SsrRenderer::save`]: the targets' size and divisor, the copy of
/// their accumulation, and the frame that wrote it.
pub(crate) struct SsrSave {
    size: (u32, u32),
    divisor: u32,
    copy: GpuCopy,
    history: Option<(u64, Mat4, Vec2)>,
}

impl SsrSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.copy.bytes()
    }
}

/// The reflections' passes, targets and history (`Renderer::ssr`).
pub(crate) struct SsrRenderer {
    rg32_storage: bool,
    pipelines: crate::deferred::Deferred<Pipelines>,
    targets: Option<Targets>,
    uniform: wgpu::Buffer,
    common_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, wgpu::TextureView)>,
    >,
    trace_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, wgpu::TextureView)>,
    >,
    /// What the lit shaders read in a frame without reflections: one
    /// texel of nothing.
    off: wgpu::TextureView,
    /// The frame whose temporal pass wrote the history, and its camera.
    history: Option<(u64, Mat4, Vec2)>,
    /// Bumped when the view the lit shaders read changes.
    pub generation: u64,
}

impl SsrRenderer {
    /// Bytes of its targets and histories.
    pub(crate) fn bytes(&self) -> u64 {
        self.targets.as_ref().map_or(0, |t| {
            [
                &t.hiz,
                &t.ray_radiance,
                &t.ray_hit,
                &t.resolved,
                &t.filtered,
                &t.lit,
                &t.guide,
            ]
            .into_iter()
            .chain(&t.history)
            .chain(&t.meta)
            .chain(&t.spread)
            .chain(&t.fast)
            .chain(t.upsampled.as_ref().map(|u| &u.0))
            .map(crate::view_bytes)
            .sum()
        })
    }

    /// Asks for its passes' pipelines; whether they are made ([`crate::deferred::Deferred::ahead`]).
    pub(crate) fn ahead(&self) -> bool {
        self.pipelines.ahead()
    }

    pub fn new(device: &wgpu::Device, rg32_storage: bool) -> SsrRenderer {
        let d = device.clone();
        SsrRenderer {
            rg32_storage,
            pipelines: crate::deferred::Deferred::anywhere(move || {
                Pipelines::new(&d, rg32_storage)
            }),
            targets: None,
            uniform: crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("ssr"),
                    size: std::mem::size_of::<SsrUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            common_cache: Default::default(),
            trace_cache: Default::default(),
            off: texture(
                device,
                "ssr off",
                (1, 1),
                FORMAT,
                1,
                wgpu::TextureUsages::empty(),
            )
            .create_view(&Default::default()),
            history: None,
            generation: 0,
        }
    }

    /// What the main camera's frame groups bind at `ssr_tex` (frame.wgsl):
    /// the lit shaders' read, which `Frame.ssr` says holds this frame's
    /// reflections or not.
    pub fn frame_view(&self) -> &wgpu::TextureView {
        self.targets.as_ref().map_or(&self.off, |t| &t.lit)
    }

    /// What every other camera's frame groups bind there: one texel of
    /// nothing.
    pub fn off_view(&self) -> &wgpu::TextureView {
        &self.off
    }

    /// Makes the targets of a frame of `size` with `s`, before the frame
    /// groups that bind them are made; true when they are new (the
    /// groups must be made again).
    pub fn ensure_targets(
        &mut self,
        device: &wgpu::Device,
        s: &ScreenSpaceReflections,
        size: (u32, u32),
    ) -> bool {
        let divisor = s.divisor();
        if self
            .targets
            .as_ref()
            .is_some_and(|t| t.size == size && t.divisor == divisor)
        {
            return false;
        }
        self.targets = Some(Targets::new(device, size, divisor, self.rg32_storage));
        self.common_cache.get_mut().clear();
        self.trace_cache.get_mut().clear();
        self.history = None;
        self.generation += 1;
        true
    }

    /// The accumulation a frame hands the next, copied for a presentation
    /// checkpoint (`renderer/history.rs`); `None` without targets.
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Option<SsrSave> {
        let t = self.targets.as_ref()?;
        Some(SsrSave {
            size: t.size,
            divisor: t.divisor,
            copy: GpuCopy::of(device, encoder, &t.history_resources(), &[]),
            history: self.history,
        })
    }

    /// Brings back [`SsrRenderer::save`]'s accumulation into the same
    /// targets; true when it came back or neither had one (the history
    /// starts afresh otherwise).
    pub(crate) fn restore(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        saved: Option<&SsrSave>,
    ) -> bool {
        self.history = None;
        match (saved, &self.targets) {
            (None, _) => true,
            (Some(s), Some(t)) if s.size == t.size && s.divisor == t.divisor => {
                let back = s.copy.back(encoder, &t.history_resources(), &[]);
                if back {
                    self.history = s.history;
                }
                back
            }
            _ => false,
        }
    }

    /// Forgets the history (a resize, a new scene, a readback).
    pub fn reset(&mut self) {
        self.history = None;
    }

    /// The layout entry of the lit shaders' read (the frame group's
    /// `ssr_tex`, frame.wgsl).
    pub fn lit_layout_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::ReadOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        }
    }

    /// The uniform and where its exposure row is, for the frame's
    /// pre-exposure to be copied into.
    pub fn exposure_row(&self) -> (&wgpu::Buffer, u64) {
        (
            &self.uniform,
            std::mem::offset_of!(SsrUniform, exposure) as u64,
        )
    }

    /// Writes the uniform of a frame of `size` with `s` (its targets made
    /// by [`Self::ensure_targets`]); `prev_lit`: the previous frame's lit
    /// image is there to read; `metered`: how the frame is exposed
    /// (light_leap.wgsl).
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        s: &ScreenSpaceReflections,
        size: (u32, u32),
        camera: &SsrCamera,
        frame: u64,
        prev_lit: bool,
        metered: f32,
    ) {
        let p = self.pipelines.wait();
        let t = self.targets.as_mut().expect("ensure_targets");
        t.ensure_groups(device, p);
        // The history is the previous frame's, or none.
        let previous = self.history.filter(|(f, ..)| f + 1 == frame);
        let previous_jitter = previous.map_or(camera.jitter, |(_, _, j)| j);
        let lit_offset = -camera.jitter
            + if camera.unjittered_lit {
                Vec2::ZERO
            } else {
                previous_jitter
            };
        let proj = camera.view_proj * camera.view.inverse();
        let u = SsrUniform {
            proj: proj.to_cols_array_2d(),
            inv_proj: proj.inverse().to_cols_array_2d(),
            view: camera.view.to_cols_array_2d(),
            inv_view: camera.view.inverse().to_cols_array_2d(),
            prev_view_proj: previous
                .map_or(camera.view_proj, |(_, m, _)| m)
                .to_cols_array_2d(),
            screen: [
                size.0 as f32,
                size.1 as f32,
                1.0 / size.0 as f32,
                1.0 / size.1 as f32,
            ],
            trace: [
                s.max_distance.max(0.01),
                s.thickness.max(0.001),
                s.steps.clamp(4, 128) as f32,
                s.max_roughness.clamp(0.0, 1.0),
            ],
            params: [
                s.fade.clamp(0.0, 0.5),
                camera.near,
                camera.far,
                (frame % 256) as f32,
            ],
            flags: [
                prev_lit as u32 as f32,
                previous.is_some() as u32 as f32,
                t.divisor as f32,
                // The march's levels: the view depth and the pyramid's.
                (PYRAMID_LEVELS + 1) as f32,
            ],
            ray: {
                let [x, y] = block_offset(frame);
                [t.ray_size.0 as f32, t.ray_size.1 as f32, x, y]
            },
            chain: [
                t.ray_size.0 as f32,
                t.ray_size.1 as f32,
                1.0 / t.ray_size.0 as f32,
                1.0 / t.ray_size.1 as f32,
            ],
            jitter: [
                camera.jitter.x,
                camera.jitter.y,
                previous_jitter.x,
                previous_jitter.y,
            ],
            lit_offset: [lit_offset.x, lit_offset.y, metered, 0.0],
            exposure: crate::frame::UNEXPOSED,
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
        self.history = Some((frame, camera.view_proj, camera.jitter));
    }

    /// Records the passes of `frame` (after [`SsrRenderer::prepare`]):
    /// `depth` and `gbuffer` the prepass's, `prev_lit` the previous frame's
    /// lit image (a placeholder when there is none), `incident` the light on
    /// this frame's surfaces (post/incident.rs).
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        depth: &wgpu::TextureView,
        gbuffer: &wgpu::TextureView,
        prev_lit: &wgpu::TextureView,
        incident: &wgpu::TextureView,
        frame: u64,
    ) {
        let (Some(p), Some(t)) = (self.pipelines.poll(), &self.targets) else {
            return;
        };
        let Some(g) = &t.groups else {
            return;
        };
        let tex = wgpu::BindingResource::TextureView;
        let mut common_cache = self.common_cache.borrow_mut();
        let common = common_cache.get_or_insert_with((depth.clone(), gbuffer.clone()), || {
            crate::volumetric::bind_at(
                device,
                "ssr",
                &p.common,
                &[
                    (0, self.uniform.as_entire_binding()),
                    (1, tex(depth)),
                    (2, tex(gbuffer)),
                    (3, wgpu::BindingResource::Sampler(&p.sampler)),
                    (4, tex(incident)),
                ],
            )
        });
        let mut trace_cache = self.trace_cache.borrow_mut();
        let trace = trace_cache.get_or_insert_with((t.hiz.clone(), prev_lit.clone()), || {
            crate::volumetric::bind_at(
                device,
                "ssr pass",
                &p.layouts[TRACE],
                &[
                    (2, tex(&t.hiz)),
                    (3, tex(prev_lit)),
                    (4, tex(&t.ray_radiance)),
                    (5, tex(&t.ray_hit)),
                    (22, tex(&t.guide)),
                ],
            )
        });
        let slot = (frame % 2) as usize;
        let wide = t.divisor > 1;
        let groups = |(w, h): (u32, u32)| (w.div_ceil(8), h.div_ceil(8));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ssr"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, common, &[]);
        let mut dispatch = |pipeline: usize, group: &wgpu::BindGroup, size: (u32, u32)| {
            pass.set_pipeline(&p.passes[pipeline]);
            pass.set_bind_group(1, group, &[]);
            let (x, y) = groups(size);
            pass.dispatch_workgroups(x, y, 1);
        };
        // A group of 8x8 writes 8x8 texels of its first level.
        let (w, h) = pyramid_size(t.size.0, t.size.1);
        dispatch(HIZ_BASE, &g.base, (w, h));
        dispatch(HIZ_REDUCE, &g.reduce, (w >> 4, h >> 4));
        dispatch(TRACE, trace, t.ray_size);
        dispatch(RESOLVE, &g.resolve, t.ray_size);
        dispatch(PREFILTER, &g.prefilter, t.ray_size);
        if wide {
            dispatch(PREFILTER_WIDE, &g.prefilter_wide, t.ray_size);
        }
        dispatch(TEMPORAL, &g.temporal[slot], t.ray_size);
        if t.upsampled.is_some() {
            dispatch(UPSAMPLE, &g.upsample[slot], t.size);
        }
        drop(pass);
        // The lit shaders read a view that is the same every frame, and
        // only ever written by a copy: they read it as a read-only storage
        // texture, and a compute pass writing it as a write-only one left
        // D3D12 with no barrier either way (both are its UNORDERED_ACCESS
        // state, and wgpu-hal's dx12 backend adds a UAV barrier only after
        // read-write storage), so the main pass raced the upsample.
        let source = t
            .upsampled
            .as_ref()
            .map_or(&t.history_textures[slot], |u| &u.1);
        encoder.copy_texture_to_texture(
            source.as_image_copy(),
            t.lit_texture.as_image_copy(),
            source.size(),
        );
    }
}

impl Pipelines {
    fn new(device: &wgpu::Device, rg32_storage: bool) -> Pipelines {
        let compute = wgpu::ShaderStages::COMPUTE;
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let storage = |binding, format| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let mut uniform = uniform_entry(0, compute);
        uniform.visibility = compute;
        let mut sampler = sampler_entry(3, wgpu::SamplerBindingType::Filtering);
        sampler.visibility = compute;
        let common = layout(
            "ssr",
            &[
                uniform,
                texture(1, false),
                texture(2, false),
                sampler,
                texture(4, false),
            ],
        );
        let pyramid = pyramid_format(rg32_storage);
        let layouts = [
            layout(
                "ssr hiz base",
                &[
                    storage(0, pyramid),
                    storage(19, pyramid),
                    storage(20, pyramid),
                    storage(21, pyramid),
                ],
            ),
            layout(
                "ssr hiz reduce",
                &[
                    storage(0, pyramid),
                    storage(19, pyramid),
                    storage(20, pyramid),
                    storage(21, pyramid),
                    texture(1, false),
                ],
            ),
            layout(
                "ssr trace",
                &[
                    texture(2, false),
                    texture(3, true),
                    storage(4, FORMAT),
                    storage(5, FORMAT),
                    storage(22, FORMAT),
                ],
            ),
            layout(
                "ssr resolve",
                &[
                    texture(6, false),
                    texture(7, false),
                    storage(8, FORMAT),
                    texture(23, false),
                ],
            ),
            layout(
                "ssr prefilter",
                &[texture(9, true), storage(15, FORMAT), texture(23, false)],
            ),
            layout(
                "ssr temporal",
                &[
                    texture(7, false),
                    texture(9, false),
                    texture(16, false),
                    texture(10, true),
                    texture(11, false),
                    storage(12, FORMAT),
                    storage(13, FORMAT),
                    storage(14, FORMAT),
                    texture(17, false),
                    storage(18, FORMAT),
                    texture(24, false),
                ],
            ),
            layout(
                "ssr upsample",
                &[texture(10, true), texture(23, false), storage(25, FORMAT)],
            ),
            layout(
                "ssr prefilter wide",
                &[texture(9, true), storage(15, FORMAT), texture(23, false)],
            ),
        ];
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ssr"),
                source: wgpu::ShaderSource::Wgsl(source(rg32_storage).into()),
            },
        );
        let entries = [
            "hiz_base",
            "hiz_reduce",
            "trace",
            "resolve",
            "prefilter",
            "temporal",
            "upsample",
            "prefilter_wide",
        ];
        let passes = std::array::from_fn(|i| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entries[i]),
                bind_group_layouts: &[Some(&common), Some(&layouts[i])],
                immediate_size: 0,
            });
            crate::traffic::create_compute_pipeline(
                device,
                &wgpu::ComputePipelineDescriptor {
                    label: Some(entries[i]),
                    layout: Some(&pl),
                    module: &module,
                    entry_point: Some(entries[i]),
                    // Every pass writes its shared memory before it reads it
                    // (behind a barrier), so the zeroing WebGPU asks for is a
                    // second barrier and a store of every byte for nothing (the
                    // browsers zero it regardless).
                    compilation_options: wgpu::PipelineCompilationOptions {
                        zero_initialize_workgroup_memory: false,
                        ..Default::default()
                    },
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        });
        Pipelines {
            common,
            layouts,
            passes,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ssr"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }
}
