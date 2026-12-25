//! The virtual shadow experiment's page table and physical pages. It
//! measures what reading the sun's shadow through a page table costs: the
//! levels are drawn whole (shadow_fit.rs) and their pages copied, shuffled,
//! into the atlas's last layers. Nothing here is allocated by need.

use wgpu::util::DeviceExt;

/// A page's side in texels.
const PAGE: u32 = 128;
const TABLE: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;

pub(crate) struct ShadowPages {
    /// A level's page to its physical one: x, y (8 bits each) and layer.
    pub(crate) table: wgpu::TextureView,
    fill: Option<Fill>,
}

struct Fill {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    targets: Vec<wgpu::TextureView>,
    uploads: [Upload; 2],
    /// Pages across a level, and levels.
    size: (u32, u32),
}

/// A table's words, copied into its texture with each fill.
struct Upload {
    texture: wgpu::Texture,
    words: wgpu::Buffer,
    row: u32,
}

pub(crate) fn layout_entry(stages: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 15,
        visibility: stages,
        ty: if og_gpu::vsm_sampled() {
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            }
        } else {
            wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::ReadOnly,
                format: TABLE,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            }
        },
        count: None,
    }
}

pub(crate) const SOURCE: &str = "
@group(0) @binding(0) var levels: texture_2d_array<f32>;
@group(0) @binding(1) var back: texture_2d_array<u32>;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) @interpolate(flat) layer: u32 };
@vertex fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Out {
  let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  return Out(vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0), k);
}
@fragment fn fs(in: Out) -> @builtin(frag_depth) f32 {
  let at = vec2<u32>(in.pos.xy);
  let e = textureLoad(back, at / 128u, in.layer, 0).r;
  let source = vec2<u32>(e & 255u, (e >> 8u) & 255u) * 128u + at % 128u;
  return textureLoad(levels, source, e >> 16u, 0).r;
}";

impl ShadowPages {
    /// The table over `levels` levels of `side` texels whose physical pages
    /// are `atlas`'s layers from `first` on (none: a one-texel table).
    pub(crate) fn new(
        device: &wgpu::Device,
        atlas: &wgpu::Texture,
        side: u32,
        first: u32,
        levels: u32,
    ) -> ShadowPages {
        let across = (side / PAGE).max(1);
        let layers = levels.max(1);
        let each = across * across;
        let count = (each * layers) as usize;
        // A fixed shuffle, so neighbouring pages lie apart as they would
        // after a while of allocation.
        let mut to: Vec<u32> = (0..count as u32).collect();
        let mut seed = 0x9e37_79b9u32;
        let shuffled = std::env::var_os("OG_VSM_IN_ORDER").is_none();
        for i in (1..if shuffled { count } else { 0 }).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            to.swap(i, seed as usize % (i + 1));
        }
        let pack = |i: u32, layer: u32| {
            i % each % across | (i % each / across) << 8 | (i / each + layer) << 16
        };
        let mut back = vec![0u32; count];
        for (from, &t) in to.iter().enumerate() {
            back[t as usize] = pack(from as u32, 0);
        }
        let table: Vec<u32> = to.iter().map(|&t| pack(t, first)).collect();
        let texture = |label, words: &[u32], usage| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: across,
                    height: across,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TABLE,
                usage: usage | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
            });
            let row = (across * 4).next_multiple_of(256);
            let mut bytes = vec![0u8; (row * across * layers) as usize];
            for (i, line) in words.chunks(across as usize).enumerate() {
                let at = i * row as usize;
                bytes[at..at + line.len() * 4].copy_from_slice(bytemuck::cast_slice(line));
            }
            let words = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: &bytes,
                usage: wgpu::BufferUsages::COPY_SRC,
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            (
                Upload {
                    texture,
                    words,
                    row,
                },
                view,
            )
        };
        let (up, table) = texture(
            "shadow pages",
            &table,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        if levels == 0 {
            return ShadowPages { table, fill: None };
        }
        let (up_back, back) = texture(
            "shadow pages back",
            &back,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let layers_view = |first, count| {
            atlas.create_view(&wgpu::TextureViewDescriptor {
                label: Some("shadow pages"),
                dimension: Some(if count == 1 {
                    wgpu::TextureViewDimension::D2
                } else {
                    wgpu::TextureViewDimension::D2Array
                }),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let module = crate::shader(device, "shadow pages fill", SOURCE.into());
        let pipeline = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("shadow pages fill"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::SHADOW_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache: None,
            },
        );
        let source = layers_view(0, levels);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow pages fill"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&back),
                },
            ],
        });
        ShadowPages {
            table,
            fill: Some(Fill {
                pipeline,
                group,
                targets: (0..levels).map(|i| layers_view(first + i, 1)).collect(),
                uploads: [up, up_back],
                size: (across, layers),
            }),
        }
    }

    /// Copies every level's pages to their physical places.
    pub(crate) fn fill(&self, encoder: &mut crate::Encoder) {
        let Some(f) = &self.fill else { return };
        for u in &f.uploads {
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &u.words,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(u.row),
                        rows_per_image: Some(f.size.0),
                    },
                },
                u.texture.as_image_copy(),
                wgpu::Extent3d {
                    width: f.size.0,
                    height: f.size.0,
                    depth_or_array_layers: f.size.1,
                },
            );
        }
        for (i, target) in f.targets.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow pages fill"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: target,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&f.pipeline);
            pass.set_bind_group(0, &f.group, &[]);
            pass.draw(0..3, i as u32..i as u32 + 1);
        }
    }
}
