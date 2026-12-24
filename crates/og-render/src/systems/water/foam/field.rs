//! The field on the GPU: two textures it steps between (each its levels'
//! layers, the fine river perturbation, how far the water has carried the
//! micro-structure, then the micro-structure's, every mip), the step's pass
//! (`shaders/water_foam_step.wgsl`) and the levels' mips (the box halving
//! of `shaders/water_fft_mips.wgsl`, as a wave field's).

use super::block::StepUniform;

pub(super) const STEP_WGSL: &str = wgsl_library!(
    "water_waves.wgsl",
    "water_foam.wgsl",
    "water_foam_step.wgsl"
);
const MIPS_WGSL: &str = wgsl!("water_fft_mips.wgsl");

/// Bytes between two steps' blocks in the uniform ring.
pub(super) const STRIDE: u64 = std::mem::size_of::<StepUniform>().next_multiple_of(256) as u64;

/// One of the two textures: the whole (what the surface and the next step
/// sample), mip 0 of its levels as the step writes it, and the bind group
/// of each of its mips past the first (the halving's, from the mip above).
struct State {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    out: wgpu::TextureView,
    mips: Vec<wgpu::BindGroup>,
}

/// What a step reads besides the field: the sea's wave field, its seabed,
/// the sources' raster and the disturbance (each a placeholder without
/// one).
pub(super) struct StepViews<'a> {
    pub waves: &'a wgpu::TextureView,
    pub seabed: &'a wgpu::TextureView,
    pub sources: &'a wgpu::TextureView,
    pub heights: &'a wgpu::TextureView,
    pub contacts: &'a wgpu::TextureView,
    pub stir: &'a wgpu::TextureView,
}

/// The frame's steps, planned: each direction's bind group (from state 0
/// into 1, and back) and the steps, the first from state `from`.
struct Plan {
    groups: [wgpu::BindGroup; 2],
    steps: usize,
    from: usize,
}

type StepBindKey = (
    wgpu::Buffer,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
);

pub(super) struct Field {
    pub levels: u32,
    pub size: u32,
    states: [State; 2],
    layout: wgpu::BindGroupLayout,
    pub(super) step: crate::water::Compute,
    pub(super) mips: crate::water::Compute,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    ring: Option<(wgpu::Buffer, usize)>,
    group_caches: [crate::gpu::bind_cache::SingleBindCache<StepBindKey>; 2],
    scratch: Vec<u8>,
    plan: Option<Plan>,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    }
}

fn texture(filterable: bool, view_dimension: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension,
        multisampled: false,
    }
}

fn storage() -> wgpu::BindingType {
    wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: super::FORMAT,
        view_dimension: wgpu::TextureViewDimension::D2Array,
    }
}

fn pipeline(
    device: &wgpu::Device,
    label: &'static str,
    layout: &wgpu::BindGroupLayout,
    wgsl: &str,
    entry: &'static str,
) -> crate::water::Compute {
    let module = crate::gpu::shader_module(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        },
    );
    crate::water::compute_pipeline(device, label, layout, module, entry)
}

/// The field's texture of `layers` layers of `size`² texels, every mip;
/// written by the steps (with compute) or only drawn into (the
/// micro-structure).
pub(super) fn field_texture(
    device: &wgpu::Device,
    size: u32,
    layers: u32,
    stepped: bool,
) -> wgpu::Texture {
    let mut usage = wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::COPY_SRC
        | wgpu::TextureUsages::COPY_DST;
    if stepped {
        usage |= wgpu::TextureUsages::STORAGE_BINDING;
    }
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water foam"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers,
        },
        mip_level_count: size.ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: super::FORMAT,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    })
}

/// The whole of `texture` as the surface samples it.
pub(super) fn whole(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("water foam"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl Field {
    /// A field of `levels` levels of `size`² texels (its micro-structure's
    /// layers after them, still to be drawn: [`Field::textures`]).
    pub fn new(device: &wgpu::Device, levels: u32, size: u32) -> Field {
        use wgpu::TextureViewDimension::{D2, D2Array};
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water foam step"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<StepUniform>() as u64
                        ),
                    },
                ),
                entry(1, texture(true, D2Array)),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(3, texture(false, D2)),
                entry(4, texture(true, D2Array)),
                entry(5, texture(false, D2)),
                entry(6, texture(true, D2)),
                entry(
                    7,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(8, storage()),
                entry(9, texture(false, D2)),
                entry(10, texture(false, D2)),
            ],
        });
        let mips_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water foam mips"),
            entries: &[entry(0, texture(false, D2Array)), entry(1, storage())],
        });
        let layers = levels + super::CARRIED + super::micro::LAYERS;
        let states = [0, 1].map(|_| {
            let texture = field_texture(device, size, layers, true);
            let level = |mip: u32, layers: Option<u32>| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("water foam level"),
                    dimension: Some(D2Array),
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    array_layer_count: layers,
                    ..Default::default()
                })
            };
            let mips = (1..texture.mip_level_count())
                .map(|m| {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("water foam mips"),
                        layout: &mips_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&level(m - 1, None)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&level(m, None)),
                            },
                        ],
                    })
                })
                .collect();
            State {
                view: whole(&texture),
                out: level(0, None),
                mips,
                texture,
            }
        });
        let sampler = |label, mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        Field {
            levels,
            size,
            step: pipeline(device, "water foam step", &layout, STEP_WGSL, "advance"),
            mips: pipeline(device, "water foam mips", &mips_layout, MIPS_WGSL, "halve"),
            states,
            layout,
            repeat: sampler("water foam repeat", wgpu::AddressMode::Repeat),
            clamp: sampler("water foam clamp", wgpu::AddressMode::ClampToEdge),
            ring: None,
            group_caches: Default::default(),
            scratch: Vec::new(),
            plan: None,
        }
    }

    /// The two textures (the micro-structure is drawn into the first and
    /// copied into the second).
    pub fn textures(&self) -> [&wgpu::Texture; 2] {
        [&self.states[0].texture, &self.states[1].texture]
    }

    /// The whole of state `state` (the surface's binding 2).
    pub fn view(&self, state: usize) -> &wgpu::TextureView {
        &self.states[state].view
    }

    /// Plans `steps` (their blocks, in order) from state `from`, reading
    /// `views`. Nothing to record without steps.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        steps: &[StepUniform],
        from: usize,
        views: &StepViews<'_>,
    ) {
        self.plan = None;
        if steps.is_empty() {
            return;
        }
        if self.ring.as_ref().is_none_or(|(_, n)| *n < steps.len()) {
            let n = steps.len().next_power_of_two();
            let buffer = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("water foam step"),
                    size: STRIDE * n as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.ring = Some((buffer, n));
        }
        let (ring, _) = self.ring.as_ref().expect("made above");
        let need_bytes = STRIDE as usize * steps.len();
        self.scratch.resize(need_bytes, 0);
        for (i, s) in steps.iter().enumerate() {
            let o = i * STRIDE as usize;
            self.scratch[o..o + std::mem::size_of::<StepUniform>()]
                .copy_from_slice(bytemuck::bytes_of(s));
        }
        crate::traffic::write_buffer(queue, ring, 0, &self.scratch[..need_bytes]);
        let key: StepBindKey = (
            ring.clone(),
            views.waves.clone(),
            views.seabed.clone(),
            views.sources.clone(),
            views.heights.clone(),
            views.contacts.clone(),
            views.stir.clone(),
        );
        let layout = &self.layout;
        let repeat = &self.repeat;
        let clamp = &self.clamp;
        let make_group = |read: &State, write: &State| {
            let view = wgpu::BindingResource::TextureView;
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water foam step"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: ring,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<StepUniform>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: view(views.waves),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(repeat),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: view(views.seabed),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: view(&read.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: view(views.sources),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: view(views.stir),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::Sampler(clamp),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: view(&write.out),
                    },
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: view(views.heights),
                    },
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: view(views.contacts),
                    },
                ],
            })
        };
        let [a, b] = &self.states;
        let g0 = self.group_caches[0]
            .get_or_insert_with(key.clone(), || make_group(a, b))
            .clone();
        let g1 = self.group_caches[1]
            .get_or_insert_with(key, || make_group(b, a))
            .clone();
        self.plan = Some(Plan {
            groups: [g0, g1],
            steps: steps.len(),
            from,
        });
    }

    /// Records the planned steps, then the mips of the levels of the state
    /// the last writes. Nothing without a plan.
    pub fn encode(&mut self, encoder: &mut crate::Encoder) {
        let Some(plan) = self.plan.take() else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water foam step"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.step.wait());
        let groups = self.size.div_ceil(8);
        for i in 0..plan.steps {
            let from = (plan.from + i) % 2;
            pass.set_bind_group(0, &plan.groups[from], &[(i as u64 * STRIDE) as u32]);
            pass.dispatch_workgroups(groups, groups, self.levels);
        }
        let last = (plan.from + plan.steps) % 2;
        pass.set_pipeline(self.mips.wait());
        for (m, group) in self.states[last].mips.iter().enumerate() {
            let side = (self.size >> (m + 1)).max(1);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(side.div_ceil(8), side.div_ceil(8), self.levels + 1);
        }
    }
}

/// The cover in a field of 128² texels of a quarter of a metre on a river
/// flowing at `flow` (m/s), after each step of `run`: the white water a disc
/// about texel 32, 32 lays that step (0..1), and whether foam decays.
#[cfg(all(test, not(target_arch = "wasm32")))]
fn covers_on_a_river(flow: glam::Vec2, run: &[(f32, bool)]) -> Vec<Vec<f32>> {
    use super::block::{Placement, StepInput, foam_block, step_block};
    use super::{Drift, MAX_LEVELS};
    use bytemuck::Zeroable;
    const SIZE: u32 = 128;
    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let (device, queue) = (renderer.device(), renderer.queue());
    let texture = |side: u32, dimension, texels: &[[f32; 4]]| {
        let size = wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        let made = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water foam test"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: Some(dimension),
        });
        let halves: Vec<[u16; 4]> = (texels.iter())
            .map(|t| t.map(og_core::half::f32_to_f16))
            .collect();
        crate::traffic::write_texture(
            queue,
            made.as_image_copy(),
            bytemuck::cast_slice(&halves),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 8),
                rows_per_image: None,
            },
            size,
        );
        made.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(dimension),
            ..Default::default()
        })
    };
    let flat = wgpu::TextureViewDimension::D2;
    let none = texture(1, flat, &[[0.0; 4]]);
    let waves = texture(1, wgpu::TextureViewDimension::D2Array, &[[0.0; 4]]);
    let level = texture(SIZE, flat, &[[0.0; 4]; (SIZE * SIZE) as usize]);
    let at = Placement {
        levels: 2,
        size: SIZE,
        snaps: [[0; 2]; MAX_LEVELS],
        origin: glam::DVec2::ZERO,
        seconds: 0.0,
    };
    let drift = Drift {
        velocity: glam::Vec2::ZERO,
        along: glam::Vec2::X,
    };
    let mut field = Field::new(device, at.levels, SIZE);
    let mut covers = Vec::new();
    for (i, &(white, decays)) in run.iter().enumerate() {
        let texels: Vec<_> = (0..SIZE * SIZE)
            .map(|k| {
                let off = glam::Vec2::new((k % SIZE) as f32, (k / SIZE) as f32) - 32.0;
                let laid = if off.length() < 8.0 { white } else { 0.0 };
                [flow.x, flow.y, laid, 1.5]
            })
            .collect();
        // (Both levels' windows, one above the next: only the first is read.)
        let sources = texture(SIZE, flat, &texels);
        let input = StepInput {
            index: i as i64,
            dt: super::schedule::STEP as f32,
            field: 0.0,
            wind: glam::Vec2::ZERO,
            sea: None,
            sea_level: 0.0,
            sea_stirred: false,
            river: true,
            river_history: false,
            contacts: false,
            inland: glam::Vec2::ZERO,
            rain: 0.0,
            sigma: [0.0; MAX_LEVELS],
            seabed: None,
            stir: None,
        };
        let mut step = step_block(&at, (i > 0).then_some(at.snaps), &input);
        if !decays {
            // (A step divides by the decay.)
            step.decay[0] = 1e-6;
            step.decay[1] = 1e-6;
        }
        let block = StepUniform {
            waves: crate::systems::water::waves::WavesGpu::zeroed(),
            foam: foam_block(&at, at.levels + super::CARRIED, drift),
            step,
        };
        let views = StepViews {
            waves: &waves,
            seabed: &none,
            sources: &sources,
            heights: &level,
            contacts: &level,
            stir: &none,
        };
        field.prepare(device, queue, &[block], i % 2, &views);
        let read = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water foam test"),
                size: u64::from(SIZE * SIZE * 8),
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut encoder =
            crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
        field.encode(&mut encoder);
        encoder.copy_texture_to_buffer(
            field.textures()[(i + 1) % 2].as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 8),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = read.slice(..);
        crate::traffic::map_async(&slice, wgpu::MapMode::Read, |result| result.unwrap());
        renderer.wait_idle().unwrap();
        let view = slice.get_mapped_range().unwrap();
        let texels = bytemuck::cast_slice::<_, [u16; 4]>(&view);
        covers.push(
            (texels.iter())
                .map(|t| og_core::half::f16_to_f32(t[0]))
                .collect(),
        );
    }
    covers
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn a_river_carries_its_foam_whole_and_in_patches() {
    // Two seconds of white water, then four of a current alone, slantwise
    // through the texels.
    let run: Vec<_> = (0..180).map(|i| (f32::from(i < 60), i < 60)).collect();
    for degrees in [30.0f32, 45.0] {
        let flow = 1.2 * glam::Vec2::from_angle(degrees.to_radians());
        let covers = covers_on_a_river(flow, &run);
        let sum = |step: usize| covers[step].iter().sum::<f32>();
        let spread = |step: usize| {
            let squares = covers[step].iter().map(|c| c * c).sum::<f32>();
            squares / sum(step)
        };
        let (laid, carried) = (sum(59), sum(179));
        eprintln!("{degrees}: {laid} laid, {carried} carried");
        // Carried back by a bilinear read it would keep under half of this.
        let kept = spread(179) / spread(59);
        eprintln!("{degrees}: {kept} of its depth kept");
        if let Ok(to) = std::env::var("OG_FOAM_DUMP") {
            for step in [59, 119, 179] {
                let bytes: Vec<u8> = covers[step].iter().map(|c| (c * 255.0) as u8).collect();
                std::fs::write(format!("{to}-{degrees}-{step}.gray"), bytes).unwrap();
            }
        }
        // None is made. (A driver may round each write to a half down.)
        assert!(laid > 20.0 && (0.94..1.005).contains(&(carried / laid)));
        assert!(kept > 0.7, "{kept}");
    }
}
