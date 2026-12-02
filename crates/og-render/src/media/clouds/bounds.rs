//! The volumetric layers' bounds (cloud_bounds.wgsl): over one period of
//! the cloud field, for each layer, the lowest base and the highest top of
//! its cloud's envelope within some 200 m of each texel, a pyramid down to
//! the whole field in one texel, and on the second level how far across
//! the field the nearest cloud stands (a jump flood). The shadow's bake
//! writes the first level with its other maps (each column's envelope at
//! 49 heights, without the billows, which only take cloud away); the rest
//! is made from it here. The sky's march reads them to stride over the air
//! no cloud stands in (clouds_march.wgsl `cloud_bounds_run`) and to skip
//! the key's samples there; they hold the frame's clouds whenever the baked
//! maps do.

/// The first level's side: the shadow maps', a texel some 70 m at the
/// default scale.
const SIDE: u32 = super::shadow::SIDE;
/// Its levels, down to one texel for the whole field.
const LEVELS: u32 = SIDE.ilog2() + 1;
/// What a level's texel holds, (lo, hi) of a layer.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The volumetric layers.
const LAYERS: u32 = 2;

/// The bounds' texture and what builds its pyramid from the bake's first
/// level.
pub(crate) struct CloudBounds {
    /// Every level, as the sky's march reads them (the sky group's
    /// `cloud_bounds`).
    pub view: wgpu::TextureView,
    /// The first level, as the bake writes it.
    pub first: wgpu::TextureView,
    build: Option<Build>,
    _texture: wgpu::Texture,
}

/// The second level's side, which the flood runs over.
const FLOODED: u32 = SIDE / 2;

/// cloud_bounds.wgsl's entry points, in [`Build::pipelines`]' order.
const ENTRIES: [&str; 5] = ["spread", "seed", "flood", "reach", "halve"];

struct Build {
    /// [`ENTRIES`]' pipelines.
    pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 5]>,
    /// The steps in order, each an entry point, its group (its source, its
    /// target, its jump) and the side it is dispatched over.
    steps: Vec<(usize, wgpu::BindGroup, u32)>,
    _scratch: [wgpu::Texture; 2],
}

impl CloudBounds {
    /// One texel of nothing, until the clouds' maps are made.
    pub(crate) fn placeholder(device: &wgpu::Device) -> CloudBounds {
        let texture = texture(device, 1, 1);
        CloudBounds {
            view: array_view(&texture, 0, None),
            first: array_view(&texture, 0, Some(1)),
            build: None,
            _texture: texture,
        }
    }

    /// The full pyramid and what builds it.
    pub(crate) fn new(device: &wgpu::Device) -> CloudBounds {
        let texture = texture(device, SIDE, LEVELS);
        let scratch = [0, 1].map(|_| self::texture(device, FLOODED, 1));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cloud bounds"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                ),
                entry(
                    2,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let group = |from: wgpu::TextureView, to: wgpu::TextureView, jump: u32| {
            let uniform = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("cloud bounds"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM,
                    mapped_at_creation: true,
                },
            );
            uniform
                .slice(..)
                .get_mapped_range_mut()
                .expect("mapped at creation")
                .copy_from_slice(bytemuck::cast_slice(&[jump, 0, 0, 0]));
            uniform.unmap();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cloud bounds"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&from),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&to),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            })
        };
        let level = |l| array_view(&texture, l, Some(1));
        let pad = |k: usize| array_view(&scratch[k], 0, None);
        // The second level spread from the first; its seeds into the
        // scratch; the flood's jumps from half its side down to one, back
        // and forth; how far the nearest cloud is, into the second level
        // again; then each level past it halved from the one before.
        let mut steps = vec![(0, group(level(0), level(1), 0), FLOODED)];
        steps.push((1, group(level(1), pad(0), 0), FLOODED));
        let mut at = 0;
        let mut jump = FLOODED / 2;
        while jump >= 1 {
            steps.push((2, group(pad(at), pad(1 - at), jump), FLOODED));
            at = 1 - at;
            jump /= 2;
        }
        steps.push((3, group(pad(at), level(1), 0), FLOODED));
        for l in 2..LEVELS {
            steps.push((4, group(level(l - 1), level(l), 0), (SIDE >> l).max(1)));
        }
        let pipelines = {
            let device = device.clone();
            crate::deferred::Deferred::anywhere(move || {
                crate::deferred::note(|| "cloud bounds".into());
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("cloud bounds"),
                        source: wgpu::ShaderSource::Wgsl(BOUNDS_WGSL.into()),
                    },
                );
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("cloud bounds"),
                        bind_group_layouts: &[Some(&layout)],
                        immediate_size: 0,
                    });
                ENTRIES.map(|entry_point| {
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("cloud bounds"),
                            layout: Some(&pipeline_layout),
                            module: &module,
                            entry_point: Some(entry_point),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                })
            })
        };
        crate::deferred::Start::start(&pipelines);
        CloudBounds {
            view: array_view(&texture, 0, None),
            first: level(0),
            build: Some(Build {
                pipelines,
                steps,
                _scratch: scratch,
            }),
            _texture: texture,
        }
    }

    /// Whether its pipelines are made: until they are, the bake that
    /// writes its first level waits (clouds/shadow.rs).
    pub(crate) fn ready(&self) -> bool {
        self.build
            .as_ref()
            .is_some_and(|b| b.pipelines.ready().is_some())
    }

    /// Records the levels past the first and the flood, after the bake
    /// that wrote the first.
    pub(crate) fn encode(&self, encoder: &mut crate::Encoder) {
        let Some(build) = &self.build else {
            return;
        };
        let pipelines = build.pipelines.wait();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloud bounds"),
            timestamp_writes: None,
        });
        for (entry, group, side) in &build.steps {
            pass.set_pipeline(&pipelines[*entry]);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(side.div_ceil(8), side.div_ceil(8), LAYERS);
        }
    }
}

/// The pyramid's texture: `side` texels, `levels` levels, a layer each.
fn texture(device: &wgpu::Device, side: u32, levels: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cloud bounds"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: LAYERS,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    })
}

/// `texture`'s levels from `level`, `count` of them (`None`: the rest), as an array.
fn array_view(texture: &wgpu::Texture, level: u32, count: Option<u32>) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("cloud bounds"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_mip_level: level,
        mip_level_count: count,
        ..Default::default()
    })
}

/// The pyramid's compute shader.
pub(crate) const BOUNDS_WGSL: &str = wgsl!("cloud_bounds.wgsl");
