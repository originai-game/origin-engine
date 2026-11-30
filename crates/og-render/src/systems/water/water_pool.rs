//! The plunge pools' foam (`shaders/water_pool.wgsl`): per river, a square
//! of [`SIDE`]² texels around where each of its falls' jets lands (at most
//! [`POOLS`], a layer each), the foam made at the impact and carried on the
//! pool's radial outflow and down the channel, then decaying. The river's
//! surface reads it (water.wgsl `pool_foam`). Picture only: nothing reads it
//! back, and the tick never sees it.
//!
//! It steps at a fixed [`STEP`] for each step of the water's clock since
//! the last frame (at most [`MAX_STEPS`]). A clock that started, went back
//! or jumped further (a stall, a hidden tab, a replay that runs its ticks
//! and draws one frame) starts it from clear water and settles it over
//! [`WARM`] long steps first, so a pool stands as foamy on its first frame
//! as after minutes; restarting from clear and only [`MAX_STEPS`] short
//! steps, a pool's foam was gone after any jump (WebGPU captures, which
//! replay their ticks, showed the falls' pools bare where Vulkan's were
//! white).

use crate::water_fall::Jet;
use glam::{Mat4, Vec2, Vec3Swizzles};
use og_env::river::River;

/// Texels a side of a pool's square.
const SIDE: u32 = 128;
/// The most pools one river's field holds (water.wgsl's `pools`).
pub(crate) const POOLS: usize = 8;
/// The field's step (s), and the most steps one frame takes.
const STEP: f32 = 1.0 / 60.0;
const MAX_STEPS: u32 = 8;
/// The settling after a jump: [`WARM`] steps of [`WARM_STEP`] (s), five
/// half-lives of the foam ([`HALF_LIFE`]), to within 3 % of its settled
/// state. The advection is semi-Lagrangian, stable at any step, and the
/// foam's decay and making integrate exactly over a step.
const WARM: u32 = 50;
const WARM_STEP: f32 = 0.25;
/// How long the pool's foam takes to thin to half (s). The bubbles a
/// plunging jet carries down rise and burst within seconds; the foam
/// mats they leave last a few seconds more on a pool's surface.
const HALF_LIFE: f32 = 2.5;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// `Params` in water_pool.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    pools: [[[f32; 4]; 3]; POOLS],
    clock: [f32; 4],
}

/// The compute pipeline, made with the first river that falls.
pub(crate) struct PoolPipeline {
    layout: wgpu::BindGroupLayout,
    advect: wgpu::ComputePipeline,
}

impl PoolPipeline {
    pub(crate) fn new(device: &wgpu::Device) -> PoolPipeline {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water pools"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                    count: None,
                },
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("water pools"),
                source: wgpu::ShaderSource::Wgsl(WGSL.into()),
            },
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water pools"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let advect = crate::traffic::create_compute_pipeline(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("water pools"),
                layout: Some(&pl),
                module: &module,
                entry_point: Some("advect"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        PoolPipeline { layout, advect }
    }
}

/// One river's pools: their squares (the surface's frame) and the field.
pub(crate) struct Pools {
    /// Per pool: its square's centre (frame xz), its half side, 1.
    pub(crate) squares: [[f32; 4]; POOLS],
    records: [[[f32; 4]; 3]; POOLS],
    _state: [wgpu::Texture; 2],
    /// Per direction a group reading one state and writing the other, and
    /// the same over a zeroed uniform, which writes clear water.
    groups: [wgpu::BindGroup; 2],
    clears: [wgpu::BindGroup; 2],
    /// The same over the settling's uniform ([`WARM_STEP`]).
    warms: [wgpu::BindGroup; 2],
    _calm: wgpu::Buffer,
    warm: wgpu::Buffer,
    views: [wgpu::TextureView; 2],
    current: usize,
    uniform: wgpu::Buffer,
    /// The clock's step the field stands at.
    at: Option<i64>,
    /// The steps this frame planned and not yet recorded, and whether they
    /// start from clear water.
    pending: (u32, bool),
}

impl Pools {
    /// The pools of `river`'s falls in the frame `inverse` takes the world
    /// to; `None` without falls.
    pub(crate) fn new(
        device: &wgpu::Device,
        pipe: &PoolPipeline,
        river: &River,
        inverse: Mat4,
    ) -> Option<Pools> {
        let falls = river.falls();
        if falls.is_empty() {
            return None;
        }
        let mut squares = [[0.0; 4]; POOLS];
        let mut records = [[[0.0; 4]; 3]; POOLS];
        for (k, fall) in falls.iter().take(POOLS).enumerate() {
            let jet = Jet::new(*fall);
            let (centre, radius) = jet.pool();
            let c = inverse.transform_point3(centre).xz();
            let heading = inverse
                .transform_vector3(fall.heading.extend(0.0).xzy())
                .xz()
                .normalize_or(Vec2::X);
            let half = (radius * 1.6).clamp(2.0, 32.0);
            squares[k] = [c.x, c.y, half, 1.0];
            let below = river.speeds()[(fall.point + 1).min(river.speeds().len() - 1)];
            records[k] = [
                [c.x, c.y, half, 0.0],
                [heading.x, heading.y, jet.landing(), fall.impact()],
                // The wall current leaving the impact: a share of the jet's
                // speed striking the floor (Poreh et al. 1967: its peak
                // some half the jet's at the plunge point's edge).
                [0.5 * fall.impact(), below.max(0.2), radius, HALF_LIFE],
            ];
        }
        let state = [0, 1].map(|_| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("water pools"),
                size: wgpu::Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: POOLS as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
            })
        });
        let views = state.each_ref().map(|t| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        });
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water pools"),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let calm = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water pools calm"),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM,
                mapped_at_creation: false,
            },
        );
        let warm = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water pools warm"),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = |from: usize, params: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water pools"),
                layout: &pipe.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[from]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[1 - from]),
                    },
                ],
            })
        };
        Some(Pools {
            squares,
            records,
            groups: [group(0, &uniform), group(1, &uniform)],
            clears: [group(0, &calm), group(1, &calm)],
            warms: [group(0, &warm), group(1, &warm)],
            _calm: calm,
            warm,
            views,
            _state: state,
            current: 0,
            uniform,
            at: None,
            pending: (0, false),
        })
    }

    /// The newest state, as the surface reads it.
    pub(crate) fn view(&self) -> &wgpu::TextureView {
        &self.views[self.current]
    }

    /// Plans the steps from the last frame to the water's clock `seconds`.
    /// Every step reads the same uniform: the pools do not move and their
    /// eddies drift with the clock of the frame, so one write serves them.
    pub(crate) fn update(&mut self, queue: &wgpu::Queue, seconds: f64) {
        let now = (seconds / f64::from(STEP)).floor() as i64;
        let (steps, clear) = match self.at {
            Some(at) if now >= at && now - at <= i64::from(MAX_STEPS) => ((now - at) as u32, false),
            Some(at) if now == at => (0, false),
            // Started, rewound or jumped: from clear water, settled first.
            _ => (1, true),
        };
        self.at = Some(now);
        self.pending = (steps, clear);
        if steps == 0 && !clear {
            return;
        }
        let params = |step: f32| {
            let mut pools = self.records;
            for r in &mut pools {
                r[0][3] = if r[0][2] > 0.0 { step } else { 0.0 };
            }
            Params {
                pools,
                clock: [(seconds % 4096.0) as f32, 0.0, 0.0, 0.0],
            }
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&params(STEP)));
        if clear {
            crate::traffic::write_buffer(
                queue,
                &self.warm,
                0,
                bytemuck::bytes_of(&params(WARM_STEP)),
            );
        }
    }

    /// Records the steps [`Pools::update`] planned.
    pub(crate) fn encode(&mut self, encoder: &mut crate::Encoder, pipe: &PoolPipeline) {
        let (steps, clear) = std::mem::take(&mut self.pending);
        if steps == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water pools"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipe.advect);
        let groups = SIDE.div_ceil(8);
        if clear {
            // Both states set to clear water (a zero step writes none).
            for _ in 0..2 {
                pass.set_bind_group(0, &self.clears[self.current], &[]);
                pass.dispatch_workgroups(groups, groups, POOLS as u32);
                self.current = 1 - self.current;
            }
            for _ in 0..WARM {
                pass.set_bind_group(0, &self.warms[self.current], &[]);
                pass.dispatch_workgroups(groups, groups, POOLS as u32);
                self.current = 1 - self.current;
            }
        }
        for _ in 0..steps {
            pass.set_bind_group(0, &self.groups[self.current], &[]);
            pass.dispatch_workgroups(groups, groups, POOLS as u32);
            self.current = 1 - self.current;
        }
    }
}

pub(crate) const WGSL: &str = wgsl_library!("water_pool.wgsl");
