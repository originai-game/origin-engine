//! A cover's copies placed on the GPU by the placement kernel (og-cover):
//! once per chunk as it comes into reach, into the chunk's slot of the
//! cull's pool (`scatter_cull::ChunkPool`), nothing read back. A chunk's
//! job holds every rule of its footprint chain (the covers placed before
//! it on the same terrain, then its own) over the chunk grown by their
//! reach ([`og_cover::grid::reach`]), so it decides its copies exactly as
//! its neighbours and the CPU's [`og_cover::grid::place`] do: the same
//! copies on every device, whatever the camera did before. The kernel's
//! passes (darts and resolve per round, then emit) run per rule;
//! `cover_place.wgsl`'s `cover_chunk` then stands the chunk's own copies on
//! the ground, in cell order, and writes its draws.

use crate::scatter::TerrainScatter;
use crate::scatter_cull::{COPY_BYTES, MAX_CHUNK_COPIES};
use glam::{Mat4, Vec2, Vec3};
use og_cover::fixed::UNITS;
use og_cover::gpu::{Job, MAX_RULES, PASS_DARTS, PASS_EMIT, PASS_RESOLVE, WORKGROUP};
use og_cover::grid::Area;
use og_cover::raster::height_of;
use og_cover::rules::{Box, MAX_BOXES};

/// Where a placed chunk's draws start in its buffer, past its copies
/// (cover_place.wgsl `COVER_TAIL`): an indexed indirect draw, then a plain
/// one (a card's).
pub(crate) const TAIL: u64 = MAX_CHUNK_COPIES as u64 * COPY_BYTES;
/// A placed chunk's copies and draws (its slot in the cull's pool).
pub(crate) const CHUNK_BYTES: u64 = TAIL + 48;
/// Cells per chunk side, in its own rule's grid: one copy at most a cell,
/// so a chunk holds at most [`MAX_CHUNK_COPIES`].
pub(crate) const CHUNK_CELLS: u32 = 32;
/// The most water surfaces and clearings a job reads (og-cover's boxes).
pub(crate) const MAX_WATERS: usize = 8;
pub(crate) const MAX_CLEARINGS: usize = MAX_BOXES;
/// A step's slot in the step buffer (a dynamic offset's alignment).
const STEP_SLOT: u64 = 256;
/// A job's slot in the job buffer.
const JOB_SLOT: u64 = (std::mem::size_of::<og_cover::gpu::JobGpu>() as u64).next_multiple_of(256);

/// `CoverChunk` in cover_place.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct ChunkGpu {
    model: [[f32; 4]; 4],
    origin: [f32; 4],
    counts: [u32; 4],
}

/// One chunk to place over a terrain.
pub(crate) struct PlaceInput<'a> {
    /// The terrain's space to the frame's, less its place, and its ground
    /// as the kernel reads it (`cover/ground.rs`).
    pub model: Mat4,
    pub size: Vec2,
    pub ground: &'a super::ground::CoverGround,
    /// The covers placed before it, first placed first, then its own.
    pub chain: &'a [TerrainScatter],
    /// The chunk's rectangle in the terrain's space (metres).
    pub lo: Vec2,
    pub hi: Vec2,
    /// The waters (the terrain's space to each surface's, its local y 0,
    /// and their half extents) and the clearings (the terrain's space to
    /// each box's, and their half extents).
    pub waters: &'a [(Mat4, Vec2)],
    pub clearings: &'a [(Mat4, Vec3)],
    pub index_count: u32,
}

/// A chunk's job, ready to record.
pub(crate) struct Plan {
    job: Job,
    chunk: ChunkGpu,
    /// The rectangle of the terrain's space whose ground it reads.
    pub reads: (Vec2, Vec2),
}

/// A box of the terrain's space (`to_box` maps it to the box's frame,
/// centred at its origin) as the kernel's.
pub(crate) fn box_of(to_box: Mat4, half: Vec3, size: Vec2) -> Box {
    let from = to_box.inverse();
    let centre = from.transform_point3(Vec3::ZERO);
    let axis = from.transform_vector3(Vec3::X);
    let along = Vec2::new(axis.x, axis.z);
    let turn = along.normalize_or(Vec2::X);
    let scale = Vec3::new(
        along.length(),
        from.transform_vector3(Vec3::Y).length(),
        from.transform_vector3(Vec3::Z).length(),
    );
    let [x, z] = super::ground::units(Vec2::new(centre.x, centre.z), size);
    let units = |v: f32| (v * UNITS as f32).clamp(0.0, (1 << 30) as f32) as i32;
    Box {
        centre: [x, height_of(centre.y), z],
        turn: [(turn.x * 32767.0) as i32, (turn.y * 32767.0) as i32],
        half: [
            units(half.x * scale.x),
            height_of((half.y * scale.y).min(1e6)),
            units(half.z * scale.z),
        ],
    }
}

/// Plans `input`'s job (`None`: its chain is longer than a job holds).
pub(crate) fn plan(input: &PlaceInput) -> Option<Plan> {
    if input.chain.is_empty() || input.chain.len() > MAX_RULES {
        return None;
    }
    let rules: Vec<og_cover::rules::Rule> = input.chain.iter().map(|s| s.rule()).collect();
    let mut ground = input.ground.ground.clone();
    ground.waters = input
        .waters
        .iter()
        .take(MAX_WATERS)
        .map(|&(m, half)| box_of(m, Vec3::new(half.x, 0.0, half.y), input.size))
        .collect();
    ground.clearings = input
        .clearings
        .iter()
        .take(MAX_CLEARINGS)
        .map(|&(m, half)| box_of(m, half, input.size))
        .collect();
    let lo = super::ground::units(input.lo, input.size);
    let hi = super::ground::units(input.hi, input.size);
    let own = Area { lo, hi };
    let reach = og_cover::grid::reach(&rules) as i32 + 1;
    let area = own.grown(reach);
    let job = og_cover::gpu::job(&ground, &rules, &input.ground.rasters, area, own).ok()?;
    let k = job.order.iter().position(|&i| i == rules.len() - 1)?;
    let cells = job.grids[k].cells() as u32;
    let metres =
        |u: [i32; 2]| Vec2::new(u[0] as f32, u[1] as f32) / UNITS as f32 - input.size * 0.5;
    let origin = metres(own.lo);
    let chunk = ChunkGpu {
        model: input.model.to_cols_array_2d(),
        origin: [origin.x, 0.0, origin.y, 0.0],
        counts: [k as u32, cells, input.index_count, 0],
    };
    Some(Plan {
        job,
        chunk,
        reads: (metres(area.lo), metres(area.hi)),
    })
}

/// A job recorded this frame.
struct Pending {
    terrain_draw: usize,
    job: u32,
    first_step: u32,
    steps: Vec<og_cover::gpu::Step>,
    cells: u64,
    chunk: wgpu::BindGroup,
}

/// Places chunks on the GPU.
pub(crate) struct CoverPlace {
    kernel_layout: wgpu::BindGroupLayout,
    chunk_layout: wgpu::BindGroupLayout,
    /// The kernel's passes and the chunk's, over the terrain layout, asked
    /// for when a cover is in the scene (gpu/deferred.rs).
    pipelines: Option<crate::deferred::Deferred<[wgpu::ComputePipeline; 4]>>,
    jobs: wgpu::Buffer,
    job_cap: u64,
    steps: wgpu::Buffer,
    step_cap: u64,
    /// The cells, darts and copies of the largest job this frame.
    scratch: [wgpu::Buffer; 3],
    scratch_cells: u64,
    pending: Vec<Pending>,
    frame_jobs: Vec<u8>,
    frame_steps: Vec<u8>,
}

/// The placement's module over a terrain's group.
pub(crate) fn source() -> String {
    [
        crate::LIBRARY_WGSL,
        crate::foliage::WIND_WGSL,
        crate::foliage::WIND_LEAN_WGSL,
        crate::foliage::WGSL,
        crate::ground::GRASS_COMMON_WGSL,
        crate::ground::TERRAIN_WGSL,
        &og_cover::gpu::wgsl::placement_source(0, super::ground::WGSL),
        wgsl!("cover_place.wgsl"),
    ]
    .concat()
}

fn storage(read_only: bool, dynamic: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only },
        has_dynamic_offset: dynamic,
        min_binding_size: None,
    }
}

impl CoverPlace {
    pub(crate) fn new(device: &wgpu::Device) -> CoverPlace {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let kernel_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover place"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<
                            og_cover::gpu::JobGpu,
                        >() as u64),
                    },
                ),
                entry(1, storage(false, false)),
                entry(2, storage(false, false)),
                entry(3, storage(false, false)),
                entry(
                    4,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                ),
            ],
        });
        let chunk_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover place chunk"),
            entries: &[
                entry(0, storage(false, false)),
                entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        CoverPlace {
            jobs: buffer(device, "cover place jobs", JOB_SLOT * 4, storage_usage()),
            job_cap: 4,
            steps: buffer(device, "cover place steps", STEP_SLOT * 64, uniform_usage()),
            step_cap: 64,
            scratch: scratch(device, 1024),
            scratch_cells: 1024,
            kernel_layout,
            chunk_layout,
            pipelines: None,
            pending: Vec::new(),
            frame_jobs: Vec::new(),
            frame_steps: Vec::new(),
        }
    }

    /// Starts a frame's jobs.
    pub(crate) fn begin(&mut self) {
        self.pending.clear();
        self.frame_jobs.clear();
        self.frame_steps.clear();
    }

    /// Whether a chunk can be placed this frame: its pipelines, made over
    /// `terrain_layout` when first asked, are ready. A chunk placed once is
    /// kept, so one whose pipelines are not ready waits for a later frame
    /// rather than keep an empty placement (gpu/deferred.rs).
    pub(crate) fn ready(
        &mut self,
        device: &wgpu::Device,
        terrain_layout: &wgpu::BindGroupLayout,
    ) -> bool {
        if self.pipelines.is_none() {
            self.pipelines = Some(self.make(device, terrain_layout));
        }
        self.pipelines.as_ref().is_some_and(|p| p.ready().is_some())
    }

    /// Records `plan` for the chunk drawn over terrain draw `terrain_draw`,
    /// into [`CHUNK_BYTES`] from `offset` in `buffer` (its slot in the
    /// cull's pool), once [`Self::ready`]. Jobs run in the order recorded.
    pub(crate) fn push(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain_draw: usize,
        plan: Plan,
        buffer: &wgpu::Buffer,
        offset: u64,
    ) {
        let job = (self.frame_jobs.len() as u64 / JOB_SLOT) as u32;
        let at = self.frame_jobs.len();
        self.frame_jobs.resize(at + JOB_SLOT as usize, 0);
        let bytes = bytemuck::bytes_of(&plan.job.gpu);
        self.frame_jobs[at..at + bytes.len()].copy_from_slice(bytes);
        let steps = plan.job.steps();
        let first_step = (self.frame_steps.len() as u64 / STEP_SLOT) as u32;
        for s in &steps {
            let at = self.frame_steps.len();
            self.frame_steps.resize(at + STEP_SLOT as usize, 0);
            let row = [s.rule, s.round, s.pass, s.cells];
            self.frame_steps[at..at + 16].copy_from_slice(bytemuck::bytes_of(&row));
        }
        let uniform = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("cover place chunk"),
                contents: bytemuck::bytes_of(&plan.chunk),
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        let chunk = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover place chunk"),
            layout: &self.chunk_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset,
                        size: wgpu::BufferSize::new(CHUNK_BYTES),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        self.pending.push(Pending {
            terrain_draw,
            job,
            first_step,
            steps,
            cells: plan.job.cells as u64,
            chunk,
        });
    }

    fn make(
        &self,
        device: &wgpu::Device,
        terrain_layout: &wgpu::BindGroupLayout,
    ) -> crate::deferred::Deferred<[wgpu::ComputePipeline; 4]> {
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("cover place"),
                source: wgpu::ShaderSource::Wgsl(source().into()),
            },
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cover place"),
            bind_group_layouts: &[
                Some(&self.kernel_layout),
                Some(terrain_layout),
                Some(&self.chunk_layout),
            ],
            immediate_size: 0,
        });
        let device = device.clone();
        let pipelines = crate::deferred::Deferred::anywhere(move || {
            let device = &device;
            ["cover_darts", "cover_resolve", "cover_emit", "cover_chunk"].map(|entry| {
                crate::traffic::create_compute_pipeline(
                    device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("cover place"),
                        layout: Some(&layout),
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(device).as_ref(),
                    },
                )
            })
        });
        crate::deferred::Start::start(&pipelines);
        pipelines
    }

    /// Writes this frame's jobs and steps (after every [`Self::push`]).
    pub(crate) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.pending.is_empty() {
            return;
        }
        let jobs = self.frame_jobs.len() as u64 / JOB_SLOT;
        if self.job_cap < jobs {
            self.job_cap = jobs.next_power_of_two();
            self.jobs = buffer(
                device,
                "cover place jobs",
                JOB_SLOT * self.job_cap,
                storage_usage(),
            );
        }
        let steps = self.frame_steps.len() as u64 / STEP_SLOT;
        if self.step_cap < steps {
            self.step_cap = steps.next_power_of_two();
            self.steps = buffer(
                device,
                "cover place steps",
                STEP_SLOT * self.step_cap,
                uniform_usage(),
            );
        }
        let cells = self.pending.iter().map(|p| p.cells).max().unwrap_or(0);
        if self.scratch_cells < cells {
            self.scratch_cells = cells.next_power_of_two();
            self.scratch = scratch(device, self.scratch_cells);
        }
        crate::traffic::write_buffer(queue, &self.jobs, 0, &self.frame_jobs);
        crate::traffic::write_buffer(queue, &self.steps, 0, &self.frame_steps);
    }

    /// Whether any job waits to be encoded.
    pub(crate) fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Places this frame's chunks, before their cull and every pass that
    /// draws them: per job its cells cleared, the kernel's steps, then the
    /// chunk's copies.
    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        terrain_draws: &[impl crate::ground::GroundDraw],
    ) {
        let Some([darts, resolve, emit, chunk]) = self.pipelines.as_ref().and_then(|p| p.ready())
        else {
            return;
        };
        let kernel = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover place"),
            layout: &self.kernel_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.jobs,
                        offset: 0,
                        size: wgpu::BufferSize::new(
                            std::mem::size_of::<og_cover::gpu::JobGpu>() as u64
                        ),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.scratch[0].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.scratch[1].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.scratch[2].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.steps,
                        offset: 0,
                        size: wgpu::BufferSize::new(16),
                    }),
                },
            ],
        });
        for p in std::mem::take(&mut self.pending) {
            let Some(td) = terrain_draws.get(p.terrain_draw) else {
                continue;
            };
            encoder.clear_buffer(&self.scratch[0], 0, Some(p.cells * 16));
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cover place"),
                timestamp_writes: None,
            });
            let job = (u64::from(p.job) * JOB_SLOT) as u32;
            pass.set_bind_group(1, td.group(), &[0]);
            pass.set_bind_group(2, &p.chunk, &[]);
            for (i, s) in p.steps.iter().enumerate() {
                let step = ((u64::from(p.first_step) + i as u64) * STEP_SLOT) as u32;
                pass.set_bind_group(0, &kernel, &[job, step]);
                pass.set_pipeline(match s.pass {
                    PASS_DARTS => darts,
                    PASS_RESOLVE => resolve,
                    PASS_EMIT => emit,
                    _ => continue,
                });
                let groups = s.cells.div_ceil(WORKGROUP).max(1);
                let x = groups.min(65_535);
                pass.dispatch_workgroups(x, groups.div_ceil(x), 1);
            }
            let last = ((u64::from(p.first_step) + p.steps.len() as u64 - 1) * STEP_SLOT) as u32;
            pass.set_bind_group(0, &kernel, &[job, last]);
            pass.set_pipeline(chunk);
            pass.dispatch_workgroups(1, 1, 1);
        }
    }
}

fn storage_usage() -> wgpu::BufferUsages {
    wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST
}

fn uniform_usage() -> wgpu::BufferUsages {
    wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST
}

fn buffer(
    device: &wgpu::Device,
    label: &'static str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        },
    )
}

/// The cells, darts and copies of a job of `cells` cells.
fn scratch(device: &wgpu::Device, cells: u64) -> [wgpu::Buffer; 3] {
    [
        "cover place cells",
        "cover place darts",
        "cover place copies",
    ]
    .map(|label| buffer(device, label, cells * 16, storage_usage()))
}

/// How far a cover reaches from the camera (world metres): where a copy of
/// bounding radius `radius` shrinks to the budget's least size on screen,
/// held under its most copies (`systems/cover/budget.rs`).
pub(crate) fn reach(
    budget: &super::budget::VegetationBudget,
    s: &TerrainScatter,
    radius: f32,
    focal: f32,
) -> f32 {
    budget.reach(radius * s.scale[0].max(s.scale[1]), focal, s.density)
}

/// The share of its reach past which a cover's copies dither out.
pub(crate) const FADE: f32 = 0.15;

/// The cover frame's distance of `metres` (units).
pub(crate) fn units(metres: f32) -> u32 {
    (metres.max(0.0) * UNITS as f32) as u32
}
