//! A terrain's layer maps packed into two texture arrays of the renderer's
//! own (`terrain_pack.wgsl`): the albedos (sRGB RGBA8, the height in alpha)
//! and the normal maps (RGBA8 as their texture holds them, the cell id in
//! alpha; a map of x and y alone keeps its layer's bit, terrain_layers.wgsl
//! `layer_normal_texel`). Each layer's texture is drawn into its slice at
//! the array's size: the largest of its textures, rounded up to a power of
//! two, at most [`MAX_PACKED_SIZE`]. Then every level of every slice is
//! filled from the level above. A layer without a texture has no slice
//! (its colour alone); layers naming the same texture share one. The
//! arrays are packed again only when a layer's texture or its revision
//! changes ([`MapsKey`]), and are freed with the terrain's slot.

use super::*;
use crate::deferred::Deferred;
use std::collections::HashMap;

/// The largest side a packed slice has: a 2048² sRGB slice with its mips
/// is 21 MiB, sixteen of them 341 MiB per array.
pub(in super::super) const MAX_PACKED_SIZE: u32 = 2048;

/// What a terrain's arrays were packed from: each layer's albedo, then
/// each layer's normal map, as (texture, its revision).
pub(in super::super) type MapsKey = [Option<(TextureHandle, u64)>; 2 * MAX_TERRAIN_LAYERS];

/// The slices a layer's maps are in, and how its normal map encodes tangent XY
/// (`two_channel`: BC5/EAC RG11 in `.rg`; `normal_ra`: dual-plane ASTC/BC7/ETC2 in `.ra`).
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct LayerSlices {
    pub albedo: Option<u32>,
    pub normal: Option<u32>,
    pub two_channel: bool,
    pub normal_ra: bool,
}

/// A terrain's packed layer maps.
pub(in super::super) struct LayerMaps {
    pub key: MapsKey,
    /// The arrays as bound (`D2Array`): packed, or the one-slice stand-in
    /// when no layer has a map of that kind.
    pub albedo: wgpu::TextureView,
    pub normal: wgpu::TextureView,
    pub layers: [LayerSlices; MAX_TERRAIN_LAYERS],
}

/// The packing passes: one module, a pipeline a target format and pass.
pub(in super::super) struct LayerPacker {
    module: wgpu::ShaderModule,
    slice_layout: wgpu::BindGroupLayout,
    mip_layout: wgpu::BindGroupLayout,
    slice_pipeline_layout: wgpu::PipelineLayout,
    mip_pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    /// By (target format, the mip pass), made when first packed.
    pipelines: HashMap<(wgpu::TextureFormat, bool), Deferred<wgpu::RenderPipeline>>,
    /// Stand-ins bound where no layer has a map: white, and the flat normal.
    white: wgpu::TextureView,
    flat: wgpu::TextureView,
}

/// The packing module (`crate::shaders` validates it).
pub(crate) const TERRAIN_PACK_WGSL: &str = wgsl_library!("fullscreen.wgsl", "terrain_pack.wgsl");

/// The albedo array's format and the normal array's.
const FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Rgba8Unorm,
];

impl LayerPacker {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> LayerPacker {
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("terrain pack"),
                source: wgpu::ShaderSource::Wgsl(TERRAIN_PACK_WGSL.into()),
            },
        );
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let texture = |binding, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let sampler = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let slice_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain pack: slice"),
            entries: &[texture(0, wgpu::TextureViewDimension::D2), sampler],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain pack: mip"),
            entries: &[
                sampler,
                texture(2, wgpu::TextureViewDimension::D2Array),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: fragment,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = |label, layout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            })
        };
        let slice_pipeline_layout = pipeline_layout("terrain pack: slice", &slice_layout);
        let mip_pipeline_layout = pipeline_layout("terrain pack: mip", &mip_layout);
        // The layers repeat, so their edges filter across to the other side.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain pack"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let solid = |label, rgba: [u8; 4]| {
            wgpu::util::DeviceExt::create_texture_with_data(
                device,
                queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    // Bound as a 1-layer array (WebGPU compatibility mode infers `2d`).
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rgba,
            )
            .create_view(&array_view())
        };
        LayerPacker {
            module,
            slice_layout,
            mip_layout,
            slice_pipeline_layout,
            mip_pipeline_layout,
            sampler,
            pipelines: HashMap::new(),
            white: solid("terrain layers: no albedo", [255; 4]),
            flat: solid("terrain layers: no normal map", [128, 128, 255, 255]),
        }
    }

    /// Packs the maps `key` names, each texture's view as `textures`
    /// resolves it (checked by the caller), and records the passes on a
    /// command buffer of its own, submitted before the frame's.
    pub(super) fn pack<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: MapsKey,
        textures: impl Fn(TextureHandle) -> Option<(&'t wgpu::TextureView, bool)>,
    ) -> LayerMaps {
        let mut layers = [LayerSlices::default(); MAX_TERRAIN_LAYERS];
        let (albedos, normals) = key.split_at(MAX_TERRAIN_LAYERS);
        // Each kind's distinct textures, in layer order: one slice each.
        let mut sources: [Vec<&wgpu::TextureView>; 2] = [Vec::new(), Vec::new()];
        for (kind, maps) in [albedos, normals].into_iter().enumerate() {
            let mut slices: Vec<TextureHandle> = Vec::new();
            for (i, map) in maps.iter().enumerate() {
                let Some((h, _)) = map else { continue };
                let Some((view, normal_ra)) = textures(*h) else {
                    continue;
                };
                let at = slices.iter().position(|s| s == h).unwrap_or_else(|| {
                    slices.push(*h);
                    sources[kind].push(view);
                    slices.len() - 1
                }) as u32;
                if kind == 0 {
                    layers[i].albedo = Some(at);
                } else {
                    layers[i].normal = Some(at);
                    layers[i].two_channel = two_channel(view.texture().format());
                    layers[i].normal_ra = normal_ra;
                }
            }
        }
        let mut encoder = crate::Encoder::untimed(device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("terrain pack"),
            },
        ));
        let [albedo, normal] = [0, 1].map(|kind| {
            self.pack_array(device, queue, &mut encoder, &sources[kind], FORMATS[kind])
        });
        queue.submit(Some(encoder.finish()));
        LayerMaps {
            key,
            albedo: albedo.unwrap_or_else(|| self.white.clone()),
            normal: normal.unwrap_or_else(|| self.flat.clone()),
            layers,
        }
    }

    /// One array of `sources` (none: no array), its slices drawn and its
    /// levels filled.
    fn pack_array(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        sources: &[&wgpu::TextureView],
        format: wgpu::TextureFormat,
    ) -> Option<wgpu::TextureView> {
        // Fast path: when all sources share the exact same compressed format,
        // dimensions, and mip chain, copy blocks directly into a compressed
        // D2Array without decompressing to RGBA8 or capping at MAX_PACKED_SIZE.
        if let Some(first) = sources.first() {
            let t0 = first.texture();
            let fmt = t0.format();
            let (w, h, mips) = (t0.width(), t0.height(), t0.mip_level_count());
            let direct_copy = fmt.is_compressed()
                && sources.iter().all(|v| {
                    let t = v.texture();
                    t.format() == fmt
                        && t.width() == w
                        && t.height() == h
                        && t.mip_level_count() == mips
                        && t.usage().contains(wgpu::TextureUsages::COPY_SRC)
                });
            if direct_copy {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("terrain layers (compressed)"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: sources.len() as u32,
                    },
                    mip_level_count: mips,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: fmt,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
                });
                let (bw, bh) = fmt.block_dimensions();
                for (slice, source) in sources.iter().enumerate() {
                    let src = source.texture();
                    for level in 0..mips {
                        let lw = (w >> level).max(1);
                        let lh = (h >> level).max(1);
                        let cw = lw.div_ceil(bw) * bw;
                        let ch = lh.div_ceil(bh) * bh;
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: src,
                                mip_level: level,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            wgpu::TexelCopyTextureInfo {
                                texture: &texture,
                                mip_level: level,
                                origin: wgpu::Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: slice as u32,
                                },
                                aspect: wgpu::TextureAspect::All,
                            },
                            wgpu::Extent3d {
                                width: cw,
                                height: ch,
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                }
                return Some(texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("terrain layers (compressed)"),
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                }));
            }
        }
        let largest = sources
            .iter()
            .map(|v| {
                let t = v.texture();
                t.width().max(t.height())
            })
            .max()?;
        let size = largest
            .next_power_of_two()
            .min(MAX_PACKED_SIZE)
            .min(device.limits().max_texture_dimension_2d);
        let levels = crate::mips::mip_count(size, size);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain layers"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: sources.len() as u32,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            // Bound as an array however many slices it has (WebGPU compatibility mode infers `2d` for one).
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let target = |level: u32, slice: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("terrain layers: slice"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: slice,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        let draw = |encoder: &mut crate::Encoder,
                    view: &wgpu::TextureView,
                    pipeline: &wgpu::RenderPipeline,
                    group: &wgpu::BindGroup,
                    offsets: &[u32]| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("terrain pack"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, offsets);
            pass.draw(0..3, 0..1);
        };
        let slice_pipeline = self.pipeline(device, format, false).wait().clone();
        for (slice, source) in sources.iter().enumerate() {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("terrain pack: slice"),
                layout: &self.slice_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            draw(
                encoder,
                &target(0, slice as u32),
                &slice_pipeline,
                &group,
                &[],
            );
        }
        if levels > 1 {
            // Each slice's index, one to a uniform offset.
            let stride = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(16);
            let mut indices = vec![0u8; stride as usize * sources.len()];
            for slice in 0..sources.len() {
                let at = slice * stride as usize;
                indices[at..at + 4].copy_from_slice(&(slice as u32).to_le_bytes());
            }
            let buffer = crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("terrain pack: slices"),
                    contents: &indices,
                    usage: wgpu::BufferUsages::UNIFORM,
                },
            );
            let mip_pipeline = self.pipeline(device, format, true).wait().clone();
            for level in 1..levels {
                let above = texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("terrain layers: level above"),
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    base_mip_level: level - 1,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("terrain pack: mip"),
                    layout: &self.mip_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&above),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(16),
                            }),
                        },
                    ],
                });
                for slice in 0..sources.len() {
                    let offset = (slice as u64 * stride) as u32;
                    draw(
                        encoder,
                        &target(level, slice as u32),
                        &mip_pipeline,
                        &group,
                        &[offset],
                    );
                }
            }
        }
        Some(texture.create_view(&array_view()))
    }

    /// The pipeline drawing a slice (or, `mip`, a level) into `format`.
    fn pipeline(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        mip: bool,
    ) -> &Deferred<wgpu::RenderPipeline> {
        self.pipelines.entry((format, mip)).or_insert_with(|| {
            let (device, module) = (device.clone(), self.module.clone());
            let layout = if mip {
                self.mip_pipeline_layout.clone()
            } else {
                self.slice_pipeline_layout.clone()
            };
            Deferred::anywhere(move || {
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("terrain pack"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some(if mip { "fs_mip" } else { "fs_slice" }),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        })
    }
}

/// Every slice and level of an array, bound as one.
fn array_view() -> wgpu::TextureViewDescriptor<'static> {
    wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    }
}

/// Whether a normal map of `format` holds x and y alone (BC5, EAC RG11:
/// what a `kind normal` texture transcodes to where the adapter has
/// them), its z left for the shader to rebuild.
fn two_channel(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Bc5RgUnorm | wgpu::TextureFormat::EacRg11Unorm
    )
}
