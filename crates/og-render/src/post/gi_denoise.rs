//! The screen-space GI's denoiser (gi_denoise.wgsl), the `gi-denoise`
//! compute pass between the gather (`ssgi.wgsl` `fs_ssgi`, into `ao.raw`)
//! and the AO target the lit passes read: Schied et al.'s
//! spatiotemporal variance-guided filter (SVGF, HPG 2017). A temporal
//! accumulation reprojects last frame's along the prepass velocity, drops
//! the texels the surface was not on, and keeps the bounce, the occlusion
//! and their second moments over up to 24 frames; then [`GI_PASSES`]
//! iterations of an edge-avoiding à-trous wavelet filter, their taps 1, 2,
//! 4 and 8 texels apart, weigh each tap by the surface (its plane and
//! facing) and by how many standard deviations its luminance and occlusion
//! lie from the centre's, the variance the moments measured. The bounce's
//! chroma follows the surface alone, so the colour speckle of a few rays
//! is spread while its brightness keeps its edges.
//!
//! [`GiDenoisePasses`] owns the history (two slots, the frame's
//! [`crate::post::PostCx::slot`] written, the other read), the filter's
//! guide and its ping-pong targets, all at the GI's resolution; it carries
//! them through a world snapshot ([`GiDenoisePasses::save`]). Cost, at the
//! GI's resolution (a quarter of the pixels at the default half): one
//! reprojection of four history taps, then four 5 x 5 iterations, about
//! the gather's own time on the same texels; the low preset draws no GI.

use super::fsr::{self, B};
use crate::deferred::Deferred;
use std::cell::{Cell, RefCell};

const WGSL: &str = wgsl_library!(
    "fxpost_uniform.wgsl",
    "line_geometry.wgsl",
    "gi_denoise.wgsl"
);

/// The module's source, for validation (`shaders.rs`) and pipeline creation.
pub(crate) fn source(rg32_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, compose};
    let guide_io = if rg32_storage {
        "@group(0) @binding(9) var out_guide: texture_storage_2d<rg32uint, write>;\n\
         @group(0) @binding(10) var guide: texture_2d<u32>;\n\
         fn gi_store_guide(q: vec2<i32>, d: f32, n: vec3<f32>) {\n\
           textureStore(out_guide, q, vec4<u32>(bitcast<u32>(d), pack2x16snorm(oct_encode(n)), 0u, 0u));\n\
         }\n\
         fn gi_load_guide(q: vec2<i32>) -> vec4<f32> {\n\
           let raw = textureLoad(guide, q, 0);\n\
           return vec4<f32>(bitcast<f32>(raw.x), oct_decode(unpack2x16snorm(raw.y)));\n\
         }"
    } else {
        "@group(0) @binding(9) var out_guide: texture_storage_2d<rgba32float, write>;\n\
         @group(0) @binding(10) var guide: texture_2d<f32>;\n\
         fn gi_store_guide(q: vec2<i32>, d: f32, n: vec3<f32>) {\n\
           textureStore(out_guide, q, vec4<f32>(d, n));\n\
         }\n\
         fn gi_load_guide(q: vec2<i32>) -> vec4<f32> {\n\
           return textureLoad(guide, q, 0);\n\
         }"
    };
    compose(&ShaderComposeRequest {
        source: WGSL,
        hooks: &[("gi_guide_io", guide_io)],
        ..ShaderComposeRequest::new(WGSL)
    })
    .expect("valid gi_denoise WGSL composition")
}

/// The à-trous iterations: taps 1, 2, 4 and 8 texels apart, a footprint
/// of 61 texels across.
pub(crate) const GI_PASSES: usize = 4;
/// The accumulation, its moments and the filter's targets.
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The guide format: `Rg32Uint` (32-bit view depth + oct-packed 2x16 snorm
/// normal) under `Caps::RG32_STORAGE`, else `Rgba32Float`.
fn guide_format(rg32_storage: bool) -> wgpu::TextureFormat {
    if rg32_storage {
        wgpu::TextureFormat::Rg32Uint
    } else {
        wgpu::TextureFormat::Rgba32Float
    }
}

/// `struct GiStep` in gi_denoise.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GiStep {
    step: i32,
    first: u32,
    last: u32,
    pad: u32,
}

/// What the denoiser keeps at the GI's resolution.
#[derive(Clone)]
pub(crate) struct GiTargets {
    size: (u32, u32),
    /// The accumulation (r occlusion, gba bounce) by slot.
    history: [wgpu::Texture; 2],
    /// Its moments: the luminance's and the occlusion's second moments,
    /// the frames accumulated, the view depth.
    meta: [wgpu::Texture; 2],
    guide: wgpu::TextureView,
    /// The filter's ping-pong colour and variance.
    work: [wgpu::TextureView; 2],
    var: [wgpu::TextureView; 2],
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl GiTargets {
    fn new(device: &wgpu::Device, size: (u32, u32), rg32_storage: bool) -> GiTargets {
        let kept = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let none = wgpu::TextureUsages::empty();
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        GiTargets {
            size,
            history: [0, 1].map(|_| texture(device, "gi history", size, COLOR_FORMAT, kept)),
            meta: [0, 1].map(|_| texture(device, "gi moments", size, COLOR_FORMAT, kept)),
            guide: view(texture(
                device,
                "gi guide",
                size,
                guide_format(rg32_storage),
                none,
            )),
            work: [0, 1].map(|_| view(texture(device, "gi filter", size, COLOR_FORMAT, none))),
            var: [0, 1].map(|_| view(texture(device, "gi variance", size, COLOR_FORMAT, none))),
        }
    }

    /// The textures a snapshot keeps, the slot `last` wrote first.
    fn kept(&self, last: usize) -> [&wgpu::Texture; 4] {
        [
            &self.history[last],
            &self.history[1 - last],
            &self.meta[last],
            &self.meta[1 - last],
        ]
    }
}

/// The frame's bind groups: the temporal pass's and the iterations', each
/// by slot.
pub(crate) struct GiDenoiseBind {
    temporal: [wgpu::BindGroup; 2],
    atrous: [[wgpu::BindGroup; GI_PASSES]; 2],
    size: (u32, u32),
}

/// What [`GiDenoisePasses::save`] keeps.
pub(crate) struct GiDenoiseSave {
    copy: crate::GpuCopy,
    size: (u32, u32),
    /// The history was the frame's before the save.
    valid: bool,
}

impl GiDenoiseSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.copy.bytes()
    }
}

/// The pass's pipelines, its per-iteration steps and its targets.
pub(crate) struct GiDenoisePasses {
    rg32_storage: bool,
    temporal_layout: wgpu::BindGroupLayout,
    atrous_layout: wgpu::BindGroupLayout,
    temporal: Deferred<wgpu::ComputePipeline>,
    atrous: Deferred<wgpu::ComputePipeline>,
    /// Every iteration's `GiStep`, `stride` apart.
    steps: wgpu::Buffer,
    stride: u32,
    targets: RefCell<Option<GiTargets>>,
    /// The frame index whose temporal pass wrote the history.
    written: Cell<Option<u64>>,
}

impl GiDenoisePasses {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, rg32_storage: bool) -> GiDenoisePasses {
        let stride = (std::mem::size_of::<GiStep>() as u32)
            .next_multiple_of(device.limits().min_uniform_buffer_offset_alignment);
        let layout = |label, numbered: &[(u32, B)], dynamic: bool| {
            let mut entries: Vec<_> = numbered
                .iter()
                .map(|&(binding, b)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: fsr::binding_type(b),
                    count: None,
                })
                .collect();
            if dynamic {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<GiStep>() as u64
                        ),
                    },
                    count: None,
                });
            }
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let temporal_layout = layout(
            "gi temporal",
            &[
                (0, B::Uniform),
                (2, B::Tex(false)),
                (3, B::Tex(false)),
                (4, B::Tex(false)),
                (5, B::Tex(false)),
                (6, B::Tex(false)),
                (7, B::Storage(COLOR_FORMAT)),
                (8, B::Storage(COLOR_FORMAT)),
                (9, B::Storage(guide_format(rg32_storage))),
            ],
            false,
        );
        let atrous_layout = layout(
            "gi atrous",
            &[
                (0, B::Uniform),
                (10, if rg32_storage { B::UTex } else { B::Tex(false) }),
                (11, B::Tex(false)),
                (12, B::Tex(false)),
                (13, B::Storage(COLOR_FORMAT)),
                (14, B::Storage(COLOR_FORMAT)),
            ],
            true,
        );
        let module = crate::deferred::module(device, "gi denoise", source(rg32_storage));
        let pipeline =
            |label: &'static str, layout: &wgpu::BindGroupLayout, entry: &'static str| {
                let (d, layout, module) = (device.clone(), layout.clone(), module.clone());
                Deferred::from_compute_desc_lazy(device, move || {
                    use std::borrow::Cow;
                    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: &[Some(&layout)],
                        immediate_size: 0,
                    });
                    crate::deferred::OwnedComputePipelineDesc {
                        label: Cow::Borrowed(label),
                        layout: Some(pl),
                        module: module.get().clone(),
                        entry_point: Cow::Borrowed(entry),
                        overrides: Vec::new(),
                    }
                })
            };
        let steps = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("gi denoise steps"),
                size: (stride as usize * GI_PASSES) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut bytes = vec![0u8; stride as usize * GI_PASSES];
        for i in 0..GI_PASSES {
            let s = GiStep {
                step: 1 << i,
                first: u32::from(i == 0),
                last: u32::from(i + 1 == GI_PASSES),
                pad: 0,
            };
            let at = i * stride as usize;
            bytes[at..at + std::mem::size_of::<GiStep>()].copy_from_slice(bytemuck::bytes_of(&s));
        }
        crate::traffic::write_buffer(queue, &steps, 0, &bytes);
        GiDenoisePasses {
            rg32_storage,
            temporal: pipeline("gi temporal", &temporal_layout, "cs_gi_temporal"),
            atrous: pipeline("gi atrous", &atrous_layout, "cs_gi_atrous"),
            temporal_layout,
            atrous_layout,
            steps,
            stride,
            targets: RefCell::new(None),
            written: Cell::new(None),
        }
    }

    /// The targets at the GI's `size`, made when it changes (`prepare` checks
    /// `t.size == size` before marking a frame's history valid, so allocating
    /// here must not clear `written` for the frame currently being encoded).
    fn targets(&self, device: &wgpu::Device, size: (u32, u32)) -> GiTargets {
        let mut held = self.targets.borrow_mut();
        match &*held {
            Some(t) if t.size == size => t.clone(),
            _ => held
                .insert(GiTargets::new(device, size, self.rg32_storage))
                .clone(),
        }
    }

    /// Whether the frame `frame` (the renderer's frame index) reads last
    /// frame's history at the GI's `size`; it writes its own.
    pub fn prepare(&self, frame: u64, size: (u32, u32)) -> bool {
        let valid = self.written.get().is_some_and(|f| f + 1 == frame)
            && self
                .targets
                .borrow()
                .as_ref()
                .is_some_and(|t| t.size == size);
        self.written.set(Some(frame));
        valid
    }

    /// Forgets the history: the next frame accumulates from its own gather.
    pub fn reset(&self) {
        self.written.set(None);
    }

    /// The bind groups over the frame's `raw` gather (the GI's resolution),
    /// `depth` and `gbuffer`, writing the last iteration into `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn bind(
        &self,
        device: &wgpu::Device,
        fx: &wgpu::Buffer,
        raw: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        gbuffer: &wgpu::TextureView,
        out: &wgpu::TextureView,
    ) -> GiDenoiseBind {
        let extent = raw.texture().size();
        let size = (extent.width, extent.height);
        let t = self.targets(device, size);
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let history = t.history.each_ref().map(view);
        let meta = t.meta.each_ref().map(view);
        let tex = wgpu::BindingResource::TextureView;
        let temporal = [0usize, 1].map(|slot| {
            crate::volumetric::bind_at(
                device,
                "gi temporal",
                &self.temporal_layout,
                &[
                    (0, fx.as_entire_binding()),
                    (2, tex(raw)),
                    (3, tex(depth)),
                    (4, tex(gbuffer)),
                    (5, tex(&history[1 - slot])),
                    (6, tex(&meta[1 - slot])),
                    (7, tex(&history[slot])),
                    (8, tex(&meta[slot])),
                    (9, tex(&t.guide)),
                ],
            )
        });
        let step = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.steps,
            offset: 0,
            size: wgpu::BufferSize::new(std::mem::size_of::<GiStep>() as u64),
        });
        let atrous = [0usize, 1].map(|slot| {
            std::array::from_fn(|i| {
                let (color_in, var_in) = if i == 0 {
                    (&history[slot], &meta[slot])
                } else {
                    (&t.work[(i - 1) % 2], &t.var[(i - 1) % 2])
                };
                let color_out = if i + 1 == GI_PASSES {
                    out
                } else {
                    &t.work[i % 2]
                };
                crate::volumetric::bind_at(
                    device,
                    "gi atrous",
                    &self.atrous_layout,
                    &[
                        (0, fx.as_entire_binding()),
                        (1, step.clone()),
                        (10, tex(&t.guide)),
                        (11, tex(color_in)),
                        (12, tex(var_in)),
                        (13, tex(color_out)),
                        (14, tex(&t.var[i % 2])),
                    ],
                )
            })
        });
        GiDenoiseBind {
            temporal,
            atrous,
            size,
        }
    }

    /// Asks for its pipelines; whether both are made.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn ahead(&self) -> bool {
        self.temporal.ahead() & self.atrous.ahead()
    }

    /// Records the accumulation and the filter for history slot `slot`;
    /// returns the dispatches.
    pub fn encode(&self, encoder: &mut crate::Encoder, bind: &GiDenoiseBind, slot: usize) -> u32 {
        let groups = (bind.size.0.div_ceil(8), bind.size.1.div_ceil(8));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("gi-denoise"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.temporal.wait());
        pass.set_bind_group(0, &bind.temporal[slot], &[]);
        pass.dispatch_workgroups(groups.0, groups.1, 1);
        pass.set_pipeline(self.atrous.wait());
        for (i, group) in bind.atrous[slot].iter().enumerate() {
            pass.set_bind_group(0, group, &[i as u32 * self.stride]);
            pass.dispatch_workgroups(groups.0, groups.1, 1);
        }
        1 + GI_PASSES as u32
    }

    /// A copy of the history, when there is one (`renderer/history.rs`):
    /// `frame` the frame index the next frame draws at.
    pub fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: u64,
    ) -> Option<GiDenoiseSave> {
        let held = self.targets.borrow();
        let t = held.as_ref()?;
        let written = self.written.get();
        let last = written.map_or(0, |f| (f % 2) as usize);
        Some(GiDenoiseSave {
            copy: crate::GpuCopy::of(device, encoder, &t.kept(last), &[]),
            size: t.size,
            valid: written.is_some_and(|f| f + 1 == frame),
        })
    }

    /// Brings back [`GiDenoisePasses::save`]'s history for the frame
    /// index `frame` draws next; true when it came back or neither had
    /// one. Without it the next frame starts afresh.
    pub fn restore(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        saved: Option<&GiDenoiseSave>,
        frame: u64,
    ) -> bool {
        let held = self.targets.borrow();
        let back = match (saved, held.as_ref()) {
            (Some(s), Some(t)) if s.size == t.size && frame > 0 => {
                let last = ((frame - 1) % 2) as usize;
                s.copy.back(encoder, &t.kept(last), &[])
            }
            _ => false,
        };
        let valid = back && saved.is_some_and(|s| s.valid);
        self.written.set(valid.then(|| frame - 1));
        back || (saved.is_none() && held.is_none())
    }
}
