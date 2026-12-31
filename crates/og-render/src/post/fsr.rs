//! AMD FidelityFX Super Resolution 3.1's temporal upscaler (FSR 3.1.6,
//! MIT: third_party/fidelityfx), ported to WGSL compute passes
//! (`shaders/fsr_*.wgsl`) on core WebGPU: no fp16, no subgroups, no float
//! atomics, no device-wide coherence, so it runs on every host the same.
//! It takes the place of the TAA resolve ([`crate::Upscaler::Fsr3`]):
//! the frame graph's `taa` pass dispatches its passes in turn and writes
//! the same history target TAA writes; [`crate::RenderDesc::taa_sharpen`]
//! is the tonemap's contrast-adaptive sharpening after it, as under TAA
//! (post.wgsl `sharpened`), not FSR's RCAS.
//! Everything else FSR keeps between frames (its own history with locks,
//! the accumulation and the luma history) lives here, sized
//! for the output so a render scale that moves (dynamic resolution) keeps
//! it.

use super::*;
use crate::gpu::copy::GpuCopy;
use glam::{Mat4, Vec2};

/// The passes in dispatch order, with their entry points and modules.
const SHADERS: [(&str, &str); 4] = [
    ("fsr prepare inputs", wgsl!("fsr_prepare_inputs.wgsl")),
    (
        "fsr shading change pyramid",
        wgsl!("fsr_shading_change_pyramid.wgsl"),
    ),
    (
        "fsr prepare reactivity",
        wgsl!("fsr_prepare_reactivity.wgsl"),
    ),
    ("fsr accumulate", wgsl!("fsr_accumulate.wgsl")),
];
const COMMON: &str = wgsl!("fsr_common.wgsl");

/// A pass's module: fullscreen.wgsl (for `sample_exact`), fsr_common.wgsl,
/// the reactive target's reading (reactive.wgsl) and its body.
fn source(body: &str) -> String {
    format!(
        "{}{COMMON}{}{body}",
        crate::post::FULLSCREEN_WGSL,
        super::reactive::WGSL
    )
}

/// The modules as the renderer compiles them (shaders.rs validates them).
pub(crate) fn sources() -> Vec<(&'static str, String)> {
    SHADERS
        .iter()
        .map(|(label, body)| (*label, source(body)))
        .collect()
}

/// `struct Fsr` in fsr_common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FsrUniform {
    inv_view_proj: [[f32; 4]; 4],
    cur_view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    render: [i32; 4],
    upscale: [i32; 4],
    max_size: [i32; 4],
    device_to_view: [f32; 4],
    jitter: [f32; 4],
    frame: [f32; 4],
    tuning: [f32; 4],
    extra: [f32; 4],
    /// The frame's exposure (`FrameUniform::exposure`), which the frame's
    /// pre-exposure pass copies in.
    exposure: [f32; 4],
}

/// What one binding of a compute pass is (also the contact-shadow pass's,
/// `contact.rs`).
#[derive(Clone, Copy)]
pub(crate) enum B {
    Uniform,
    Tex(bool),
    UTex,
    Storage(wgpu::TextureFormat),
    Rw,
    Ro,
    Sampler,
}

pub(crate) fn binding_type(b: B) -> wgpu::BindingType {
    match b {
        B::Uniform => UNIFORM,
        B::Tex(filterable) => float_texture(filterable),
        B::UTex => wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        B::Storage(format) => wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: wgpu::TextureViewDimension::D2,
        },
        B::Rw | B::Ro => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage {
                read_only: matches!(b, B::Ro),
            },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        B::Sampler => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    }
}

fn layout(device: &wgpu::Device, label: &str, bindings: &[B]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = bindings
        .iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: binding_type(*b),
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

use wgpu::TextureFormat as F;
const PREPARE_INPUTS: &[B] = &[
    B::Uniform,
    B::Tex(false),
    B::Tex(false),
    B::Tex(false),
    B::Tex(false),
    B::Storage(F::R32Float),
    B::Storage(F::R32Uint),
    B::Storage(F::R32Float),
    B::Storage(F::R32Float),
    B::Rw,
];
const SHADING_CHANGE_PYRAMID: &[B] = &[
    B::Uniform,
    B::UTex,
    B::Tex(false),
    B::Tex(false),
    B::Tex(false),
    B::Storage(F::Rgba16Float),
    B::Storage(F::Rgba16Float),
    B::Storage(F::Rgba16Float),
];
const PREPARE_REACTIVITY: &[B] = &[
    B::Uniform,
    B::UTex,
    B::Tex(false),
    B::Ro,
    B::Tex(false),
    B::Tex(true),
    B::Tex(true),
    B::Tex(false),
    B::Sampler,
    B::Storage(F::Rgba8Unorm),
    B::Storage(F::Rgba8Unorm),
    B::Rw,
    B::Tex(true),
    B::Storage(F::Rgba16Float),
    B::Storage(F::Rgba8Unorm),
    B::Tex(false),
    B::Tex(false),
    B::Tex(false),
];
const ACCUMULATE: &[B] = &[
    B::Uniform,
    B::Tex(true),
    B::UTex,
    B::Tex(false),
    B::Tex(true),
    B::Tex(true),
    B::Tex(true),
    B::Rw,
    B::Sampler,
    B::Tex(true),
    B::Storage(F::R32Float),
    B::Storage(F::Rgba16Float),
];

/// A compute pass: its layout and its pipeline (made at first use).
struct Pass {
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::ComputePipeline>,
}

fn pass(
    device: &wgpu::Device,
    (label, body): (&'static str, &'static str),
    bindings: &[B],
) -> Pass {
    let layout = layout(device, label, bindings);
    let (device, group) = (device.clone(), layout.clone());
    Pass {
        layout,
        pipeline: Deferred::anywhere(move || {
            let module = crate::gpu::shader_module(
                &device,
                wgpu::ShaderModuleDescriptor {
                    label: Some(label),
                    source: wgpu::ShaderSource::Wgsl(source(body).into()),
                },
            );
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(&group)],
                immediate_size: 0,
            });
            crate::traffic::create_compute_pipeline(
                &device,
                &wgpu::ComputePipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pl),
                    module: &module,
                    entry_point: Some("cs"),
                    compilation_options: Default::default(),
                    cache: crate::pipeline_cache::of(&device).as_ref(),
                },
            )
        }),
    }
}

/// A storage texture of FSR's own.
fn texture(
    device: &wgpu::Device,
    label: &str,
    (w, h): (u32, u32),
    format: F,
    mips: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        // Copied for a presentation checkpoint (renderer/history.rs).
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

fn pair(device: &wgpu::Device, label: &str, size: (u32, u32), format: F) -> [wgpu::TextureView; 2] {
    [0, 1].map(|_| view(&texture(device, label, size, format, 1)))
}

fn buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some(label),
            size: size.max(16),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

/// Helper to build one FSR compute bind group with uniform at binding 0.
fn make_group(
    device: &wgpu::Device,
    uniform: &wgpu::Buffer,
    layout: &wgpu::BindGroupLayout,
    res: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = std::iter::once(uniform.as_entire_binding())
        .chain(res.iter().cloned())
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fsr"),
        layout,
        entries: &entries,
    })
}

/// What FSR keeps between frames, for an output of `upscale` (render sizes
/// up to it).
struct State {
    upscale: (u32, u32),
    dilated_depth: wgpu::TextureView,
    dilated_motion: wgpu::TextureView,
    farthest_depth: wgpu::TextureView,
    /// This frame's and the previous frame's luma (by frame parity).
    luma: [wgpu::TextureView; 2],
    spd_mips: wgpu::TextureView,
    dilated_reactive: wgpu::TextureView,
    accumulation: [wgpu::TextureView; 2],
    luma_history: [wgpu::TextureView; 2],
    luma_instability: wgpu::TextureView,
    /// The history's lock (its colour is the engine's previous output).
    locks: [wgpu::TextureView; 2],
    reconstructed_depth: wgpu::Buffer,
    new_locks: wgpu::Buffer,
    /// Static parity bind groups (depend only on FSR-owned resources).
    bg_scp: [wgpu::BindGroup; 2],
    /// Dynamic bind caches keyed by external frame views so steady-state frames
    /// reuse bind groups with zero allocations.
    cache_prepare: [crate::gpu::bind_cache::SingleBindCache<[wgpu::TextureView; 4]>; 2],
    cache_reactivity: [crate::gpu::bind_cache::SingleBindCache<[wgpu::TextureView; 4]>; 2],
    cache_accumulate: crate::gpu::bind_cache::BindCache<(
        usize,
        wgpu::TextureView,
        wgpu::TextureView,
        wgpu::TextureView,
    )>,
}

/// The render pixels one workgroup of the shading change pyramid
/// covers: a 2x2 a thread, 16x8 threads (compatibility mode's
/// most invocations a workgroup).
const TILE: (u32, u32) = (32, 16);

impl State {
    fn new(
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        passes: &[Pass; 4],
        upscale: (u32, u32),
    ) -> State {
        let half = ((upscale.0 / 2).max(1), (upscale.1 / 2).max(1));
        let spd = texture(device, "fsr spd mips", half, F::Rgba16Float, 3);
        let level = |m| crate::mips::level_view(&spd, "fsr spd level", m);
        let pixels = u64::from(upscale.0) * u64::from(upscale.1);
        let dilated_depth = view(&texture(
            device,
            "fsr dilated depth",
            upscale,
            F::R32Float,
            1,
        ));
        let dilated_motion = view(&texture(
            device,
            "fsr dilated motion",
            upscale,
            // Packed f16x2 motion (4 B/px, valid storage on core and compat).
            F::R32Uint,
            1,
        ));
        let farthest_depth = view(&texture(
            device,
            "fsr farthest depth",
            upscale,
            F::R32Float,
            1,
        ));
        let luma = pair(device, "fsr luma", upscale, F::R32Float);
        let spd_levels = [level(0), level(1), level(2)];
        let spd_mips = view(&spd);
        let dilated_reactive = view(&texture(
            device,
            "fsr dilated reactive",
            upscale,
            F::Rgba8Unorm,
            1,
        ));
        let accumulation = pair(device, "fsr accumulation", upscale, F::Rgba8Unorm);
        let luma_history = pair(device, "fsr luma history", upscale, F::Rgba16Float);
        let luma_instability = view(&texture(
            device,
            "fsr luma instability",
            upscale,
            F::Rgba8Unorm,
            1,
        ));
        let locks = pair(device, "fsr locks", upscale, F::R32Float);
        let reconstructed_depth = buffer(device, "fsr reconstructed depth", pixels * 4);
        let new_locks = buffer(device, "fsr new locks", pixels * 4);

        use wgpu::BindingResource as R;
        let t = R::TextureView;
        let scp_bg = |cur: usize| {
            let prev = 1 - cur;
            make_group(
                device,
                uniform,
                &passes[1].layout,
                &[
                    t(&dilated_motion),
                    t(&luma[cur]),
                    t(&luma[prev]),
                    t(&farthest_depth),
                    t(&spd_levels[0]),
                    t(&spd_levels[1]),
                    t(&spd_levels[2]),
                ],
            )
        };
        let bg_scp = [scp_bg(0), scp_bg(1)];

        State {
            upscale,
            dilated_depth,
            dilated_motion,
            farthest_depth,
            luma,
            spd_mips,
            dilated_reactive,
            accumulation,
            luma_history,
            luma_instability,
            locks,
            reconstructed_depth,
            new_locks,
            bg_scp,
            cache_prepare: Default::default(),
            cache_reactivity: Default::default(),
            cache_accumulate: crate::gpu::bind_cache::BindCache::new(4),
        }
    }

    /// Everything FSR carries from frame to frame, for a checkpoint's copy.
    /// Per-frame transients (dilated depth/motion/reactive, farthest depth,
    /// luma instability, SPD mips, reconstructed depth and new locks)
    /// are recomputed every dispatch and need not be saved or
    /// restored.
    fn history_textures(&self) -> Vec<&wgpu::Texture> {
        self.luma
            .iter()
            .chain(&self.accumulation)
            .chain(&self.luma_history)
            .chain(&self.locks)
            .map(wgpu::TextureView::texture)
            .collect()
    }

    fn bytes(&self) -> u64 {
        let views = [
            &self.dilated_depth,
            &self.dilated_motion,
            &self.farthest_depth,
            &self.dilated_reactive,
            &self.luma_instability,
            &self.spd_mips,
        ];
        views
            .into_iter()
            .chain(&self.luma)
            .chain(&self.accumulation)
            .chain(&self.luma_history)
            .chain(&self.locks)
            .map(crate::gpu::texture::view_bytes)
            .sum::<u64>()
            + self.reconstructed_depth.size()
            + self.new_locks.size()
    }
}

/// What a frame hands FSR (`FsrPasses::prepare`).
pub(crate) struct FsrFrame<'a> {
    pub render: (u32, u32),
    pub upscale: (u32, u32),
    pub jitter: Vec2,
    pub phases: u64,
    /// The current frame's clip (jittered) to world, the unjittered
    /// view-projections now and at the history's frame, and the projection.
    pub inv_view_proj: Mat4,
    pub view_proj: Mat4,
    pub prev_view_proj: Mat4,
    pub proj: Mat4,
    /// No history to blend (a cut, a resize, the first frame).
    pub reset: bool,
    pub still: bool,
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    /// The prepass's gbuffer and view depth, when it drew.
    pub prepass: Option<(&'a wgpu::TextureView, &'a wgpu::TextureView)>,
    /// The reactive target (reactive.rs; black without it).
    pub reactive: &'a wgpu::TextureView,
    /// The engine's history this frame writes and the one it read.
    pub output: &'a wgpu::TextureView,
    pub previous_output: &'a wgpu::TextureView,
}

/// The frame's bind groups and dispatch sizes.
struct Recorded {
    groups: [wgpu::BindGroup; 4],
    render: (u32, u32),
    upscale: (u32, u32),
    reconstructed_depth: wgpu::Buffer,
}

/// FSR 3.1's passes and its state.
/// A frame's jitter, render size and output size.
type Previous = (Vec2, (u32, u32), (u32, u32));

/// [`FsrPasses::save`]: the state's copy at its output size, and the counters.
pub(crate) struct FsrSave {
    gpu: Option<((u32, u32), GpuCopy)>,
    index: u64,
    previous: Option<Previous>,
    frame_index: u64,
}

pub(crate) struct FsrPasses {
    device: wgpu::Device,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    passes: [Pass; 4],
    state: Option<State>,
    /// Frames since the state was made: its ping-pong parity.
    index: u64,
    /// The previous frame's jitter, render size and output size.
    previous: Option<Previous>,
    /// Frames since the last reset (FSR's FrameIndex).
    frame_index: u64,
    recorded: Option<Recorded>,
    /// Whether it resolves the frame (`Renderer::settle_fsr`).
    pub made: bool,
}

impl FsrPasses {
    pub fn new(device: &wgpu::Device) -> FsrPasses {
        let [prepare, scp, reactivity, accumulate] = SHADERS;
        FsrPasses {
            device: device.clone(),
            uniform: crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("fsr"),
                    size: std::mem::size_of::<FsrUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("fsr linear clamp"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            passes: [
                pass(device, prepare, PREPARE_INPUTS),
                pass(device, scp, SHADING_CHANGE_PYRAMID),
                pass(device, reactivity, PREPARE_REACTIVITY),
                pass(device, accumulate, ACCUMULATE),
            ],
            state: None,
            index: 0,
            previous: None,
            frame_index: 0,
            recorded: None,
            made: false,
        }
    }

    /// The uniform and where its exposure row is, for the frame's
    /// pre-exposure to be copied into.
    pub fn exposure_row(&self) -> (&wgpu::Buffer, u64) {
        (
            &self.uniform,
            std::mem::offset_of!(FsrUniform, exposure) as u64,
        )
    }

    /// Asks for its pipelines; whether all are made.
    pub fn ahead(&self) -> bool {
        let made = self.passes.each_ref().map(|p| p.pipeline.ahead());
        made.iter().all(|&m| m)
    }

    /// Whether this frame resolves with FSR ([`FsrPasses::prepare`] ran
    /// since the last [`FsrPasses::release`]).
    pub fn active(&self) -> bool {
        self.recorded.is_some()
    }

    /// GPU bytes FSR holds besides the engine's history.
    pub fn bytes(&self) -> u64 {
        self.state.as_ref().map_or(0, State::bytes)
    }

    /// Lets go of the state (a frame drawn without FSR): the next FSR
    /// frame starts from no history.
    pub fn release(&mut self) {
        self.state = None;
        self.previous = None;
        self.recorded = None;
    }

    /// What FSR carries to the next frame, copied for a presentation
    /// checkpoint (`renderer/history.rs`): its counters and its state.
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> FsrSave {
        FsrSave {
            gpu: self.state.as_ref().map(|s| {
                (
                    s.upscale,
                    GpuCopy::of(device, encoder, &s.history_textures(), &[]),
                )
            }),
            index: self.index,
            previous: self.previous,
            frame_index: self.frame_index,
        }
    }

    /// Brings back [`FsrPasses::save`]'s state; without it (none saved, or
    /// the output resized since) the next FSR frame starts afresh.
    /// True when the state is the saved one (or neither has one).
    pub(crate) fn restore(&mut self, encoder: &mut wgpu::CommandEncoder, saved: &FsrSave) -> bool {
        let back = match (&saved.gpu, &self.state) {
            (Some((upscale, copy)), Some(s)) if *upscale == s.upscale => {
                copy.back(encoder, &s.history_textures(), &[])
            }
            _ => false,
        };
        if back {
            self.index = saved.index;
            self.previous = saved.previous;
            self.frame_index = saved.frame_index;
            true
        } else {
            let none = saved.gpu.is_none() && self.state.is_none();
            self.release();
            none
        }
    }

    /// GPU bytes a save of FSR holds.
    pub(crate) fn saved_bytes(saved: &FsrSave) -> u64 {
        saved.gpu.as_ref().map_or(0, |(_, c)| c.bytes())
    }

    /// Makes the state for the frame's output, writes its uniform and its
    /// bind groups; [`FsrPasses::encode`] records it.
    pub fn prepare(&mut self, queue: &wgpu::Queue, f: &FsrFrame) {
        let mut reset = f.reset;
        if self.state.as_ref().is_none_or(|s| s.upscale != f.upscale) {
            self.state = Some(State::new(
                &self.device,
                &self.uniform,
                &self.passes,
                f.upscale,
            ));
            self.index = 0;
            self.previous = None;
            reset = true;
        }
        if reset {
            self.frame_index = 0;
        }
        let (prev_jitter, prev_render, prev_upscale) =
            self.previous.unwrap_or((f.jitter, f.render, f.upscale));
        // The view depth of a device depth from the inverse projection's
        // rows 2 and 3 (fsr_common.wgsl `view_depth`).
        let ip = f.proj.inverse().transpose();
        let device_to_view = [ip.z_axis.z, ip.z_axis.w, ip.w_axis.z, ip.w_axis.w];
        let u = FsrUniform {
            inv_view_proj: f.inv_view_proj.to_cols_array_2d(),
            cur_view_proj: f.view_proj.to_cols_array_2d(),
            prev_view_proj: f.prev_view_proj.to_cols_array_2d(),
            render: [
                f.render.0 as i32,
                f.render.1 as i32,
                prev_render.0 as i32,
                prev_render.1 as i32,
            ],
            upscale: [
                f.upscale.0 as i32,
                f.upscale.1 as i32,
                prev_upscale.0 as i32,
                prev_upscale.1 as i32,
            ],
            max_size: [
                f.upscale.0 as i32,
                f.upscale.1 as i32,
                f.upscale.0 as i32,
                f.upscale.1 as i32,
            ],
            device_to_view,
            jitter: [f.jitter.x, f.jitter.y, prev_jitter.x, prev_jitter.y],
            frame: [0.0, 0.0, self.frame_index as f32, f.phases as f32],
            tuning: [1.0, 1.0, 1.0, 1.0 / 3.0],
            extra: [
                -1.0 / 3.0,
                f32::from(u8::from(f.still)),
                f32::from(u8::from(f.prepass.is_some())),
                0.0,
            ],
            exposure: crate::frame::UNEXPOSED,
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));

        let s = self.state.as_mut().expect("made above");
        s.cache_accumulate.begin_frame();
        let (cur, prev) = ((self.index % 2) as usize, (1 - self.index % 2) as usize);
        let (velocity, view_depth) = f.prepass.unwrap_or((f.depth, f.depth));
        use wgpu::BindingResource as R;
        let t = R::TextureView;
        fn buf(b: &wgpu::Buffer) -> wgpu::BindingResource<'_> {
            b.as_entire_binding()
        }
        let sampler = R::Sampler(&self.sampler);
        let device = &self.device;
        let uniform = &self.uniform;
        let [prepare, _, reactivity, accumulate] = &self.passes;

        let inputs = s.cache_prepare[cur]
            .get_or_insert_with(
                [
                    f.color.clone(),
                    f.depth.clone(),
                    velocity.clone(),
                    view_depth.clone(),
                ],
                || {
                    make_group(
                        device,
                        uniform,
                        &prepare.layout,
                        &[
                            t(f.color),
                            t(f.depth),
                            t(velocity),
                            t(view_depth),
                            t(&s.dilated_depth),
                            t(&s.dilated_motion),
                            t(&s.farthest_depth),
                            t(&s.luma[cur]),
                            buf(&s.reconstructed_depth),
                        ],
                    )
                },
            )
            .clone();
        let masks = s.cache_reactivity[cur]
            .get_or_insert_with(
                [f.reactive, f.color, view_depth, f.previous_output].map(Clone::clone),
                || {
                    make_group(
                        device,
                        uniform,
                        &reactivity.layout,
                        &[
                            t(&s.dilated_motion),
                            t(&s.dilated_depth),
                            buf(&s.reconstructed_depth),
                            t(f.reactive),
                            t(&s.spd_mips),
                            t(&s.accumulation[prev]),
                            t(&s.luma[cur]),
                            sampler.clone(),
                            t(&s.dilated_reactive),
                            t(&s.accumulation[cur]),
                            buf(&s.new_locks),
                            t(&s.luma_history[prev]),
                            t(&s.luma_history[cur]),
                            t(&s.luma_instability),
                            t(f.color),
                            t(view_depth),
                            t(f.previous_output),
                        ],
                    )
                },
            )
            .clone();
        let output = s
            .cache_accumulate
            .get_or_insert_with(
                (
                    cur,
                    f.color.clone(),
                    f.previous_output.clone(),
                    f.output.clone(),
                ),
                || {
                    make_group(
                        device,
                        uniform,
                        &accumulate.layout,
                        &[
                            t(&s.dilated_reactive),
                            t(&s.dilated_motion),
                            t(&s.locks[prev]),
                            t(&s.spd_mips),
                            t(f.color),
                            t(&s.luma_instability),
                            buf(&s.new_locks),
                            sampler.clone(),
                            t(f.previous_output),
                            t(&s.locks[cur]),
                            t(f.output),
                        ],
                    )
                },
            )
            .clone();
        let reconstructed_depth = s.reconstructed_depth.clone();
        self.recorded = Some(Recorded {
            groups: [inputs, s.bg_scp[cur].clone(), masks, output],
            render: f.render,
            upscale: f.upscale,
            reconstructed_depth,
        });
        self.previous = Some((f.jitter, f.render, f.upscale));
        self.index += 1;
        self.frame_index += 1;
    }

    /// Records the upscale (the frame graph's `taa` pass); its dispatches.
    pub fn encode(&self, encoder: &mut crate::Encoder) -> u32 {
        let Some(r) = &self.recorded else {
            return 0;
        };
        let clear_bytes =
            (u64::from(r.render.1) * u64::from(r.upscale.0) * 4).min(r.reconstructed_depth.size());
        if clear_bytes > 0 {
            encoder.clear_buffer(&r.reconstructed_depth, 0, Some(clear_bytes));
        }
        let (rw, rh) = r.render;
        let (uw, uh) = r.upscale;
        let dispatches = [
            (rw.div_ceil(8), rh.div_ceil(8)),
            (rw.div_ceil(TILE.0), rh.div_ceil(TILE.1)),
            (rw.div_ceil(8), rh.div_ceil(8)),
            (uw.div_ceil(8), uh.div_ceil(8)),
        ];
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fsr"),
            timestamp_writes: None,
        });
        for ((p, g), (x, y)) in self.passes.iter().zip(&r.groups).zip(dispatches) {
            pass.set_pipeline(p.pipeline.wait());
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(x, y, 1);
        }
        dispatches.len() as u32
    }
}
