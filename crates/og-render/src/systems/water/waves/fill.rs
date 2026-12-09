//! The clipmap's displacement pass (`shaders/water_clip_fill.wgsl`): once
//! a frame per body drawn as the clipmap, every grid point of its drawn
//! levels displaced by its waves now and a frame earlier into its
//! [`super::clipmap::ClipGrid`].

use super::WaveFrame;
use super::block::WavesGpu;
use crate::systems::water::body::{WaterBody, WaterForm};
use std::ops::Range;

pub(super) const FILL_WGSL: &str = wgsl_library!("water_waves.wgsl", "water_clip_fill.wgsl");

/// `FillBlock` in water_clip_fill.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct FillGpu {
    pub waves: WavesGpu,
    pub seabed: [f32; 4],
    pub extent: [f32; 4],
}

/// What a body's fill reads and writes: its block, its field, its seabed
/// (a placeholder without one), its grid, its levels and its cells.
pub(super) struct FillBody<'a> {
    pub block: FillGpu,
    pub field: &'a wgpu::TextureView,
    pub seabed: &'a wgpu::TextureView,
    pub grid: &'a wgpu::TextureView,
    pub levels: Range<u32>,
    pub cells: u32,
}

/// A body's fill this frame: its bindings, its levels and its cells.
pub(super) struct FillJob {
    group: wgpu::BindGroup,
    levels: Range<u32>,
    cells: u32,
}

/// Bytes between two bodies' blocks in the uniform buffer.
const STRIDE: u64 = std::mem::size_of::<FillGpu>().next_multiple_of(256) as u64;

type FillBindKey = (
    wgpu::Buffer,
    u64,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
);

pub(super) struct FillPass {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    uniform: Option<(wgpu::Buffer, usize)>,
    caches: Vec<crate::gpu::bind_cache::SingleBindCache<FillBindKey>>,
    scratch: Vec<u8>,
}

impl FillPass {
    pub fn new(device: &wgpu::Device) -> FillPass {
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: if binding == 1 {
                    wgpu::TextureViewDimension::D2Array
                } else {
                    wgpu::TextureViewDimension::D2
                },
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water clip fill"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<FillGpu>() as u64
                        ),
                    },
                    count: None,
                },
                texture(1, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(3, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba32Float,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                    count: None,
                },
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("water clip fill"),
                source: wgpu::ShaderSource::Wgsl(FILL_WGSL.into()),
            },
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water clip fill"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::traffic::create_compute_pipeline(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("water clip fill"),
                layout: Some(&pl),
                module: &module,
                entry_point: Some("fill"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        FillPass {
            pipeline,
            layout,
            uniform: None,
            caches: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Writes this frame's `bodies`' blocks and makes their jobs, the
    /// field read through `sampler`.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[FillBody<'_>],
        sampler: &wgpu::Sampler,
    ) -> Vec<FillJob> {
        if bodies.is_empty() {
            return Vec::new();
        }
        if self.uniform.as_ref().is_none_or(|(_, n)| *n < bodies.len()) {
            let n = bodies.len().next_power_of_two();
            let buffer = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("water clip fill"),
                    size: STRIDE * n as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.uniform = Some((buffer, n));
        }
        let (buffer, _) = self.uniform.as_ref().expect("made above");
        let need_bytes = STRIDE as usize * bodies.len();
        self.scratch.resize(need_bytes, 0);
        for (i, b) in bodies.iter().enumerate() {
            let o = i * STRIDE as usize;
            self.scratch[o..o + std::mem::size_of::<FillGpu>()]
                .copy_from_slice(bytemuck::bytes_of(&b.block));
        }
        crate::traffic::write_buffer(queue, buffer, 0, &self.scratch[..need_bytes]);
        if self.caches.len() < bodies.len() {
            self.caches.resize_with(bodies.len(), Default::default);
        }
        let layout = &self.layout;
        bodies
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let offset = i as u64 * STRIDE;
                let key: FillBindKey = (
                    buffer.clone(),
                    offset,
                    b.field.clone(),
                    b.seabed.clone(),
                    b.grid.clone(),
                );
                let group = self.caches[i]
                    .get_or_insert_with(key, || {
                        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
                        device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("water clip fill"),
                            layout,
                            entries: &[
                                entry(
                                    0,
                                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                        buffer,
                                        offset,
                                        size: wgpu::BufferSize::new(
                                            std::mem::size_of::<FillGpu>() as u64
                                        ),
                                    }),
                                ),
                                entry(1, wgpu::BindingResource::TextureView(b.field)),
                                entry(2, wgpu::BindingResource::Sampler(sampler)),
                                entry(3, wgpu::BindingResource::TextureView(b.seabed)),
                                entry(4, wgpu::BindingResource::TextureView(b.grid)),
                            ],
                        })
                    })
                    .clone();
                FillJob {
                    group,
                    levels: b.levels.clone(),
                    cells: b.cells,
                }
            })
            .collect()
    }

    /// Records `jobs`.
    pub fn encode(&self, encoder: &mut crate::Encoder, jobs: &[FillJob]) {
        if jobs.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water clip fill"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        for job in jobs {
            let groups = (job.cells + 1).div_ceil(8);
            pass.set_bind_group(0, &job.group, &[]);
            pass.dispatch_workgroups(groups, groups, job.levels.len() as u32);
        }
    }
}

/// Body `i`'s fill block: its block, its seabed and its first level.
pub(super) fn fill_block(
    frame: &WaveFrame<'_>,
    i: usize,
    body: &WaterBody,
    waves: WavesGpu,
    first: u32,
) -> FillGpu {
    let mut seabed = [0.0; 4];
    let mut extent = [0.0, 0.0, first as f32, 0.0];
    if let (WaterForm::Sea(s), Some(Some(_))) = (&body.form, frame.seabeds.get(i))
        && let Some(shore) = &s.shore
    {
        seabed = [shore.origin.x, shore.origin.y, shore.field.cell, 1.0];
        extent[0] = shore.field.columns as f32;
        extent[1] = shore.field.rows as f32;
    }
    FillGpu {
        waves,
        seabed,
        extent,
    }
}
