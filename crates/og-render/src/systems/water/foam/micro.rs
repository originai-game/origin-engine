//! The foam's micro-structure (`shaders/water_foam_micro.wgsl`): its two
//! tiles drawn once into the field's last [`LAYERS`] layers and mipped,
//! by render passes, so a device without compute has it too.

/// The micro-structure's layers: the clumps, then the web.
pub(super) const LAYERS: u32 = 2;

pub(super) const MICRO_WGSL: &str = wgsl_library!("water_foam_micro.wgsl");

/// `FoamMicro` in water_foam_micro.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MicroGpu {
    head: [f32; 4],
}

/// Bytes between two passes' blocks in the uniform buffer.
const STRIDE: u64 = 256;

/// The passes that draw and halve the micro-structure.
pub(super) struct Micro {
    layout: wgpu::BindGroupLayout,
    draw: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    /// What the drawing passes bind as the mip above (they read none).
    none: wgpu::TextureView,
}

impl Micro {
    pub fn new(device: &wgpu::Device) -> Micro {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water foam micro"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<MicroGpu>() as u64
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("water foam micro"),
                source: wgpu::ShaderSource::Wgsl(MICRO_WGSL.into()),
            },
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water foam micro"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label, fs| {
            crate::traffic::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_micro"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: super::FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        };
        let draw = pipeline("water foam micro", "fs_micro");
        let halve = pipeline("water foam micro halve", "fs_halve");
        let none = super::placeholder(device, wgpu::TextureViewDimension::D2Array);
        Micro {
            layout,
            draw,
            halve,
            none,
        }
    }

    /// Draws the micro-structure into `texture`'s layers from `first`, every
    /// mip, and copies it into each of `copies`' same layers. Submitted at
    /// once (it is drawn once, when the field is made).
    pub fn make(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        first: u32,
        copies: &[&wgpu::Texture],
    ) {
        let mips = texture.mip_level_count();
        let size = texture.width();
        let passes = (LAYERS * mips) as usize;
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water foam micro"),
                size: STRIDE * passes as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut data = vec![0u8; STRIDE as usize * passes];
        for m in 0..mips {
            for l in 0..LAYERS {
                let slot = (m * LAYERS + l) as usize * STRIDE as usize;
                // The drawing passes' head.y is the tile drawn (0 the
                // clumps, 1 the web), the halving passes' the layer halved.
                let which = if m == 0 { l } else { first + l };
                let g = MicroGpu {
                    head: [(size >> m).max(1) as f32, which as f32, 0.0, 0.0],
                };
                data[slot..slot + std::mem::size_of::<MicroGpu>()]
                    .copy_from_slice(bytemuck::bytes_of(&g));
            }
        }
        crate::traffic::write_buffer(queue, &uniform, 0, &data);
        let group = |above: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water foam micro"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<MicroGpu>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(above),
                    },
                ],
            })
        };
        // A mip of all the layers as the halving reads it, or of one layer
        // as a pass draws it (a target alone: compatibility mode binds the
        // texture as an array only).
        let view = |base_mip_level, layer: Option<u32>| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("water foam micro"),
                dimension: Some(match layer {
                    Some(_) => wgpu::TextureViewDimension::D2,
                    None => wgpu::TextureViewDimension::D2Array,
                }),
                usage: layer.map(|_| wgpu::TextureUsages::RENDER_ATTACHMENT),
                base_mip_level,
                mip_level_count: Some(1),
                base_array_layer: layer.unwrap_or(0),
                array_layer_count: layer.map(|_| 1),
                ..Default::default()
            })
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("water foam micro"),
        });
        for m in 0..mips {
            let above = (m > 0).then(|| view(m - 1, None));
            let bind = group(above.as_ref().unwrap_or(&self.none));
            for l in 0..LAYERS {
                let target = view(m, Some(first + l));
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("water foam micro"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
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
                pass.set_pipeline(if m == 0 { &self.draw } else { &self.halve });
                let slot = (m * LAYERS + l) as u64 * STRIDE;
                pass.set_bind_group(0, &bind, &[slot as u32]);
                pass.draw(0..3, 0..1);
            }
        }
        for copy in copies {
            for m in 0..mips {
                let at = |texture| wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: m,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: first,
                    },
                    aspect: wgpu::TextureAspect::All,
                };
                let side = (size >> m).max(1);
                encoder.copy_texture_to_texture(
                    at(texture),
                    at(copy),
                    wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: LAYERS,
                    },
                );
            }
        }
        queue.submit(Some(encoder.finish()));
    }
}
