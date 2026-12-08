//! Tile chunks stay on the device for the lifetime of their shared geometry:
//! each chunk (`Arc<TileChunk>`) is uploaded once, when a frame first
//! submits it, and dropped when a frame no longer does, so an edit that
//! rebuilds one chunk uploads that chunk alone. Animated UVs are selected in
//! the vertex shader from tick time. Views and repeats share geometry, with
//! one small dynamic uniform per placement.
use crate::gpu::data_texture::DataTexture;
use crate::{RenderScene, TileChunk};
use glam::Vec2;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(crate) fn source() -> String {
    format!(
        "{}{}{}{}{}{}",
        crate::FRAME_WGSL,
        crate::oit::OIT_WGSL,
        crate::oit::ARENA_WGSL,
        crate::LIGHTING_WGSL,
        crate::SPRITE_WGSL,
        wgsl!("tiles.wgsl")
    )
}

pub(crate) struct TileDraw {
    pub layer: usize,
    pub chunk: usize,
    pub offset: Vec2,
    pub lit: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Quad {
    min_size: [f32; 4],
    uv: [f32; 4],
    frames: [u32; 2],
    total: f32,
    flags: u32,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    uv: [f32; 4],
    duration: [f32; 4],
}

fn pack(chunk: &TileChunk) -> (Vec<Quad>, Vec<Frame>) {
    let mut quads: Vec<_> = chunk
        .quads
        .iter()
        .map(|q| Quad {
            min_size: [q.min.x, q.min.y, q.size.x, q.size.y],
            uv: q.uv,
            frames: [0, 0],
            total: 0.0,
            flags: u32::from(q.diagonal),
        })
        .collect();
    let mut frames = Vec::new();
    for a in &chunk.animated {
        let total: f32 = a.durations.iter().sum();
        if total <= 0.0 || a.uvs.is_empty() {
            continue;
        }
        if let Some(q) = quads.get_mut(a.quad as usize) {
            q.frames = [frames.len() as u32, a.durations.len() as u32];
            q.total = total;
            frames.extend(a.durations.iter().enumerate().map(|(k, &d)| Frame {
                uv: a.uvs[k.min(a.uvs.len() - 1)],
                duration: [d, 0.0, 0.0, 0.0],
            }));
        }
    }
    (quads, frames)
}

/// A chunk's quads and frames, data textures (data_texture.rs) its vertex
/// stage reads, kept while its source is submitted.
struct Chunk {
    /// Held so its address, the chunk's key, names no other chunk.
    _source: Arc<TileChunk>,
    quads: DataTexture,
    frames: DataTexture,
    group: Option<wgpu::BindGroup>,
}

/// A chunk's key: its shared geometry's address.
fn key(chunk: &Arc<TileChunk>) -> usize {
    Arc::as_ptr(chunk) as usize
}

pub(crate) struct Tiles {
    layout: wgpu::BindGroupLayout,
    /// The tiles' pipeline, then its twin with the reactive target
    /// (post/reactive.rs), with the normal map and without.
    pipeline: [crate::deferred::Deferred<wgpu::RenderPipeline>; 2],
    normal: Option<[crate::deferred::Deferred<wgpu::RenderPipeline>; 2]>,
    params: wgpu::Buffer,
    /// The device copies of the chunks the frame submits, by [`key`].
    chunks: BTreeMap<usize, Chunk>,
    /// The chunk of each draw.
    draws: Vec<usize>,
    pub textures: Vec<crate::TextureHandle>,
    /// The lit features its module is made without (`RenderDesc::without`).
    off: crate::pipeline_features::Features,
}

impl Tiles {
    pub fn supported(flags: wgpu::DownlevelFlags) -> bool {
        flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
    }

    pub fn new(
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        samples: u32,
        off: crate::pipeline_features::Features,
    ) -> Self {
        let storage = |binding| {
            crate::gpu::data_texture::data_entry(binding, wgpu::ShaderStages::VERTEX, true)
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tile chunk"),
            entries: &[
                storage(0),
                storage(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: std::num::NonZeroU64::new(80),
                    },
                    count: None,
                },
            ],
        });
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("tile placements"),
                size: 256,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let pipeline = pipeline(device, layouts, &layout, samples, false, off);
        Self {
            layout,
            pipeline,
            normal: None,
            params,
            chunks: BTreeMap::new(),
            draws: Vec::new(),
            textures: Vec::new(),
            off,
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        draws: &[TileDraw],
        normal: Option<[&wgpu::BindGroupLayout; 3]>,
        samples: u32,
    ) {
        if self.normal.is_none()
            && let Some(layouts) = normal
        {
            self.normal = Some(pipeline(
                device,
                layouts,
                &self.layout,
                samples,
                true,
                self.off,
            ));
        }
        // The chunks no layer submits any more are dropped.
        let submitted: BTreeSet<usize> = scene
            .sprite
            .tile_layers
            .iter()
            .flat_map(|l| l.chunks.iter().map(key))
            .collect();
        self.chunks.retain(|k, _| submitted.contains(k));
        self.draws.clear();
        self.textures.clear();
        let mut params = Vec::with_capacity(draws.len() * 256);
        for draw in draws {
            let layer = &scene.sprite.tile_layers[draw.layer];
            let source = &layer.chunks[draw.chunk];
            let k = key(source);
            self.chunks.entry(k).or_insert_with(|| {
                let (q, f) = pack(source);
                let buffer = |label, bytes: &[u8]| {
                    let texture = DataTexture::new(
                        device,
                        label,
                        wgpu::TextureFormat::Rgba32Uint,
                        (bytes.len() / 16) as u32,
                        wgpu::TextureUsages::COPY_DST,
                    );
                    if !bytes.is_empty() {
                        texture.write(queue, 0, bytes);
                    }
                    texture
                };
                Chunk {
                    _source: source.clone(),
                    quads: buffer("tile quads", bytemuck::cast_slice(&q)),
                    frames: buffer("tile frames", bytemuck::cast_slice(&f)),
                    group: None,
                }
            });
            self.draws.push(k);
            self.textures.push(layer.texture);
            let at = layer.origin + layer.axes[0] * draw.offset.x + layer.axes[1] * draw.offset.y;
            let data = [
                [at.x, at.y, at.z, layer.time],
                layer.color,
                [draw.lit, 0.0, 0.0, 0.0],
                layer.axes[0].extend(0.0).to_array(),
                layer.axes[1].extend(0.0).to_array(),
            ];
            params.extend_from_slice(bytemuck::cast_slice(&data));
            params.resize(self.draws.len() * 256, 0);
        }
        let size = self.params.size();
        crate::gpu::buffers::grow_and_write(
            device,
            queue,
            &mut self.params,
            "tile placements",
            &params,
        );
        let grew = size != self.params.size();
        for chunk in self.chunks.values_mut() {
            if grew || chunk.group.is_none() {
                chunk.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("tile chunk"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&chunk.quads.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&chunk.frames.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.params,
                                offset: 0,
                                size: std::num::NonZeroU64::new(80),
                            }),
                        },
                    ],
                }));
            }
        }
    }

    /// Draws chunk draw `index`, with the reactive target (`marked`) or
    /// without.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        index: u32,
        count: u32,
        normal: bool,
        marked: bool,
    ) {
        let chunk = &self.chunks[&self.draws[index as usize]];
        let Some(pipeline) = (if normal {
            self.normal.as_ref().expect("prepared")
        } else {
            &self.pipeline
        })[usize::from(marked)]
        .get() else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(3, chunk.group.as_ref().expect("prepared"), &[index * 256]);
        pass.draw(0..6, 0..count);
    }
}

fn pipeline(
    device: &wgpu::Device,
    layouts: [&wgpu::BindGroupLayout; 3],
    tiles: &wgpu::BindGroupLayout,
    samples: u32,
    normal: bool,
    off: crate::pipeline_features::Features,
) -> [crate::deferred::Deferred<wgpu::RenderPipeline>; 2] {
    let (device, tiles) = (device.clone(), tiles.clone());
    let layouts = layouts.map(Clone::clone);
    // Entries of the pipeline cache (gpu/deferred.rs): the one at
    // `samples` asked for now, its twin with the reactive target
    // (post/reactive.rs) when a draw first asks for it.
    let entry = move |samples: u32| {
        let (device, layouts, tiles) = (device.clone(), layouts.clone(), tiles.clone());
        crate::deferred::Deferred::anywhere(move || {
            let (device, layouts, tiles) = (&device, layouts.each_ref(), &tiles);
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("tiles"),
                bind_group_layouts: &[
                    Some(layouts[0]),
                    Some(layouts[1]),
                    Some(layouts[2]),
                    Some(tiles),
                ],
                immediate_size: 0,
            });
            let module = crate::gpu::shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("tiles"),
                    source: wgpu::ShaderSource::Wgsl(off.leave_out(source()).into()),
                },
            );
            crate::hdr_pipeline(
                device,
                crate::HdrPipeline {
                    alpha_to_coverage: false,
                    label: "tiles",
                    layout: &layout,
                    module: &module,
                    vs: "vs_tile",
                    fs: if normal { "fs_normal" } else { "fs" },
                    buffers: &[],
                    cull: None,
                    depth_write: false,
                    depth_compare: wgpu::CompareFunction::GreaterEqual,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    samples,
                },
            )
        })
    };
    let entries = [entry(samples), entry(1 | crate::post::reactive::MARKED)];
    crate::deferred::Start::start(&entries[0]);
    entries
}
