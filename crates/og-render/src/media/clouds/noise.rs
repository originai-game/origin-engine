//! The clouds' baked fields (clouds_noise.wgsl): the shape and detail
//! volumes and the map's three layers, made on the GPU from the seed the
//! first frame that has clouds, and made again when it changes.

/// The shape volume's size per side and its levels (clouds_noise.wgsl).
const SHAPE_SIZE: u32 = 128;
const SHAPE_LEVELS: u32 = 4;
/// The detail volume's.
const DETAIL_SIZE: u32 = 64;
const DETAIL_LEVELS: u32 = 3;
/// The map's side: the whole field, four tiles of [`Clouds::scale`]; its
/// levels down to 8 texels.
const MAP_SIZE: u32 = 512;
const MAP_LEVELS: u32 = 7;

/// The clouds' baked fields and their sampler, bound by the sky pass (its
/// group's bindings 1, 2, 7 and 8) and the shadow's bake: the shape and
/// detail volumes and the map's three layers (clouds_noise.wgsl).
/// Placeholders of one texel until a frame has clouds.
pub(crate) struct CloudNoise {
    /// The shape volume.
    pub view: wgpu::TextureView,
    /// The detail volume.
    pub detail: wgpu::TextureView,
    /// The map.
    pub map: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    /// Whether the full fields have been allocated.
    pub made: bool,
    /// The seed currently queued or rendered into the fields.
    seed: u32,
    /// Whether the compute passes must run before the fields are read.
    dirty: bool,
    /// Persistent compute pipelines + bind groups for initial bake & re-seeding.
    draw: Option<NoiseDraw>,
    _textures: [wgpu::Texture; 3],
}

/// The fields' pipelines (clouds_noise.wgsl's entry points), compiling on a
/// worker from the frame that plans the draw.
struct NoisePipelines {
    shape: wgpu::ComputePipeline,
    detail: wgpu::ComputePipeline,
    map: wgpu::ComputePipeline,
    mips: wgpu::ComputePipeline,
    map_mips: wgpu::ComputePipeline,
}

#[derive(Clone, Copy)]
enum NoiseStep {
    Shape,
    Detail,
    Map,
    Mips,
    MapMips,
}

struct NoiseDraw {
    pipelines: crate::deferred::Deferred<NoisePipelines>,
    params: wgpu::Buffer,
    /// Each step's group and workgroups, in order: a level after the one
    /// it averages.
    steps: Vec<(NoiseStep, wgpu::BindGroup, [u32; 3])>,
}

/// 8-bit unorm 3D noise volumes cover the normalized [0, 1] erosion profiles
/// while halving 3D volume VRAM (20.6 -> 10.3 MiB) and doubling 3D cache hit rate.
const FIELD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The map's: half floats, for a cloud's top follows it.
const MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// A field's texture: a volume of `size` a side with `levels` levels, or
/// (`flat`) the map's three layers of `size` a side.
fn field(device: &wgpu::Device, label: &str, size: u32, levels: u32, flat: bool) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: if flat { 3 } else { size },
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: if flat {
            wgpu::TextureDimension::D2
        } else {
            wgpu::TextureDimension::D3
        },
        format: if flat { MAP_FORMAT } else { FIELD_FORMAT },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: flat.then_some(wgpu::TextureViewDimension::D2Array),
    })
}

/// One level of `texture` (`flat`: the map's, all its layers).
fn level(texture: &wgpu::Texture, level: u32, flat: bool) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        dimension: flat.then_some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// The map's view the sky and the bake read: all its layers, every level.
fn map_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl CloudNoise {
    pub(crate) fn placeholder(device: &wgpu::Device) -> CloudNoise {
        let textures = [
            field(device, "cloud shape", 1, 1, false),
            field(device, "cloud detail", 1, 1, false),
            field(device, "cloud map", 1, 1, true),
        ];
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cloud noise"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        CloudNoise {
            view: textures[0].create_view(&Default::default()),
            detail: textures[1].create_view(&Default::default()),
            map: map_view(&textures[2]),
            sampler,
            made: false,
            seed: 0,
            dirty: false,
            draw: None,
            _textures: textures,
        }
    }

    /// Ensures the full fields exist and are queued for `seed`; returns true
    /// when new textures were allocated (caller must rebuild the sky group).
    pub(crate) fn ensure(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, seed: u32) -> bool {
        if !self.made {
            self.make(device, queue, seed);
            return true;
        }
        if self.seed != seed {
            if let Some(draw) = &self.draw {
                let data = [seed, 0u32, 0u32, 0u32];
                crate::traffic::write_buffer(queue, &draw.params, 0, bytemuck::cast_slice(&data));
            }
            self.seed = seed;
            self.dirty = true;
        }
        false
    }

    /// Allocates the full fields and starts compiling their compute pipelines
    /// on a worker; [`CloudNoise::submit`] dispatches them before any pass reads them.
    fn make(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, seed: u32) {
        let textures = [
            field(device, "cloud shape", SHAPE_SIZE, SHAPE_LEVELS, false),
            field(device, "cloud detail", DETAIL_SIZE, DETAIL_LEVELS, false),
            field(device, "cloud map", MAP_SIZE, MAP_LEVELS, true),
        ];
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cloud noise params"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let seed_data = [seed, 0u32, 0u32, 0u32];
        crate::traffic::write_buffer(queue, &params, 0, bytemuck::cast_slice(&seed_data));

        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let uniform_ty = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let out = |view_dimension| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: match view_dimension {
                wgpu::TextureViewDimension::D2Array => MAP_FORMAT,
                _ => FIELD_FORMAT,
            },
            view_dimension,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let volume = layout(
            "cloud noise volume",
            &[
                entry(0, out(wgpu::TextureViewDimension::D3)),
                entry(3, uniform_ty),
            ],
        );
        let map = layout(
            "cloud noise map",
            &[
                entry(1, out(wgpu::TextureViewDimension::D2Array)),
                entry(3, uniform_ty),
            ],
        );
        let map_mips = layout(
            "cloud noise map mips",
            &[
                entry(1, out(wgpu::TextureViewDimension::D2Array)),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
            ],
        );
        let mips = layout(
            "cloud noise mips",
            &[
                entry(0, out(wgpu::TextureViewDimension::D3)),
                entry(
                    2,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
            ],
        );
        let group = |layout: &wgpu::BindGroupLayout,
                     entries: &[(u32, wgpu::BindingResource<'_>)]| {
            let entries: Vec<_> = entries
                .iter()
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: *binding,
                    resource: resource.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cloud noise"),
                layout,
                entries: &entries,
            })
        };
        let mut steps = Vec::new();
        for (texture, step, size, levels) in [
            (&textures[0], NoiseStep::Shape, SHAPE_SIZE, SHAPE_LEVELS),
            (&textures[1], NoiseStep::Detail, DETAIL_SIZE, DETAIL_LEVELS),
        ] {
            let views: Vec<_> = (0..levels).map(|l| level(texture, l, false)).collect();
            steps.push((
                step,
                group(
                    &volume,
                    &[
                        (0, wgpu::BindingResource::TextureView(&views[0])),
                        (3, params.as_entire_binding()),
                    ],
                ),
                [size / 4; 3],
            ));
            for l in 1..levels as usize {
                let n = (size >> l) / 4;
                steps.push((
                    NoiseStep::Mips,
                    group(
                        &mips,
                        &[
                            (0, wgpu::BindingResource::TextureView(&views[l])),
                            (2, wgpu::BindingResource::TextureView(&views[l - 1])),
                        ],
                    ),
                    [n; 3],
                ));
            }
        }
        let map_levels: Vec<_> = (0..MAP_LEVELS)
            .map(|l| level(&textures[2], l, true))
            .collect();
        steps.push((
            NoiseStep::Map,
            group(
                &map,
                &[
                    (1, wgpu::BindingResource::TextureView(&map_levels[0])),
                    (3, params.as_entire_binding()),
                ],
            ),
            [MAP_SIZE / 8, MAP_SIZE / 8, 1],
        ));
        for l in 1..MAP_LEVELS as usize {
            let n = ((MAP_SIZE >> l) / 8).max(1);
            steps.push((
                NoiseStep::MapMips,
                group(
                    &map_mips,
                    &[
                        (1, wgpu::BindingResource::TextureView(&map_levels[l])),
                        (4, wgpu::BindingResource::TextureView(&map_levels[l - 1])),
                    ],
                ),
                [n, n, 1],
            ));
        }
        let pipelines = {
            let device = device.clone();
            crate::deferred::Deferred::anywhere(move || {
                crate::deferred::note(|| "cloud noise".into());
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("cloud noise"),
                        source: wgpu::ShaderSource::Wgsl(NOISE_WGSL.into()),
                    },
                );
                let pipeline = |layout: &wgpu::BindGroupLayout, entry_point| {
                    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("cloud noise"),
                        bind_group_layouts: &[Some(layout)],
                        immediate_size: 0,
                    });
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("cloud noise"),
                            layout: Some(&layout),
                            module: &module,
                            entry_point: Some(entry_point),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                };
                NoisePipelines {
                    shape: pipeline(&volume, "shape"),
                    detail: pipeline(&volume, "detail"),
                    map: pipeline(&map, "map"),
                    mips: pipeline(&mips, "mips"),
                    map_mips: pipeline(&map_mips, "map_mips"),
                }
            })
        };
        crate::deferred::Start::start(&pipelines);
        self.draw = Some(NoiseDraw {
            pipelines,
            params,
            steps,
        });
        self.view = textures[0].create_view(&Default::default());
        self.detail = textures[1].create_view(&Default::default());
        self.map = map_view(&textures[2]);
        self._textures = textures;
        self.seed = seed;
        self.dirty = true;
        self.made = true;
    }

    /// Whether the full fields hold the current seed's data (submitted).
    pub(crate) fn drawn(&self) -> bool {
        self.made && !self.dirty
    }

    /// Whether the full fields are drawn or [`CloudNoise::submit`] draws
    /// them this frame before the frame's passes read them.
    pub(crate) fn drawing(&self) -> bool {
        self.made
            && (!self.dirty
                || self
                    .draw
                    .as_ref()
                    .is_some_and(|draw| draw.pipelines.ready().is_some()))
    }

    /// Submits the fields' compute passes when `dirty` and pipelines are ready.
    pub(crate) fn submit(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !self.dirty {
            return;
        }
        let Some(draw) = &self.draw else {
            return;
        };
        if draw.pipelines.ready().is_none() {
            return;
        }
        let pipelines = draw.pipelines.wait();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloud noise"),
        });
        for (step, group, [x, y, z]) in &draw.steps {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cloud noise"),
                timestamp_writes: None,
            });
            pass.set_pipeline(match step {
                NoiseStep::Shape => &pipelines.shape,
                NoiseStep::Detail => &pipelines.detail,
                NoiseStep::Map => &pipelines.map,
                NoiseStep::Mips => &pipelines.mips,
                NoiseStep::MapMips => &pipelines.map_mips,
            });
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(*x, *y, *z);
        }
        queue.submit(Some(encoder.finish()));
        self.dirty = false;
    }
}

/// The fields' compute shader, after the hashes and noise it draws from.
pub(crate) const NOISE_WGSL: &str = wgsl_library!("clouds_noise.wgsl");
