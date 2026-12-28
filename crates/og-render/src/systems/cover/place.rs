//! A cover's copies placed on the GPU by the placement kernel (og-cover):
//! once per chunk as it comes into reach, into the chunk's slot of the
//! cull's pool (`scatter_cull::ChunkPool`), nothing read back. A chunk's
//! job holds every rule of its footprint chain (the covers placed before
//! it on the same terrain, then its own) over adjacent chunks grown by their
//! reach ([`og_cover::grid::reach`]), so it decides its copies exactly as
//! its neighbours and the CPU's [`og_cover::grid::place`] do: the same
//! copies on every device, whatever the camera did before. The kernel's
//! darts and resolve run for the rules whose cells can affect this chunk.
//! Only its own rule emits. Each mesh part then runs `cover_chunk` over
//! those same copies, in cell order, writing its own draws: all of them, or
//! those of the individual it is a part of
//! ([`TerrainScatter::individual`]).

use crate::scatter::TerrainScatter;
use crate::scatter_cull::{COPY_BYTES, MAX_CHUNK_COPIES};
use glam::Mat4;
use og_cover::fixed::UNITS;
use og_cover::gpu::{Job, MAX_RULES, PASS_DARTS, PASS_EMIT, PASS_RESOLVE, WORKGROUP};
use og_cover::grid::{Area, Grid};

/// Where a placed chunk's draws start in its buffer, past its copies
/// (cover_place.wgsl `COVER_TAIL`): an indexed indirect draw, then a plain
/// one (a card's).
pub(crate) const TAIL: u64 = MAX_CHUNK_COPIES as u64 * COPY_BYTES;
/// A placed chunk's copies and draws (its slot in the cull's pool).
pub(crate) const CHUNK_BYTES: u64 = TAIL + 48;
/// Cells per chunk side, in its own rule's grid. A chunk may begin part
/// way into a cell; its copies stand their radius (√2 cells) apart, so it
/// holds far fewer than [`MAX_CHUNK_COPIES`].
pub(crate) const CHUNK_CELLS: u32 = 32;
/// A step's slot in the step buffer (a dynamic offset's alignment).
const STEP_SLOT: u64 = 256;
/// The fewest bytes a job's binding holds: its header and a carried word.
const JOB_HEAD: u64 = og_cover::gpu::JOB_MIN_BYTES;

/// `CoverChunk` in cover_place.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct ChunkGpu {
    model: [[f32; 4]; 4],
    origin: [f32; 4],
    counts: [u32; 4],
    individual: [u32; 4],
}

/// The inputs common to one scatter's new chunks.
pub(crate) struct PlaceInput<'a> {
    /// The terrain's space to the frame's, less its place, and its ground
    /// as the kernel reads it (`cover/ground.rs`).
    pub model: Mat4,
    pub frame: super::ground::CoverFrame,
    pub ground: &'a super::ground::CoverGround,
    /// The rules of the covers placed before it, first placed first, then
    /// its own (`ScatterContext::rules`).
    pub rules: &'a [og_cover::rules::Rule],
    /// The terrain's water and clearings (`cover/clear.rs`).
    pub clear: &'a super::clear::Clear,
}

struct Plan {
    job: Job,
    target: usize,
}

/// Plans `input`'s job (`None`: its chain is longer than a job holds, which
/// `cover/limits.rs` names). Its
/// ground holds only the clearings and the water's texels its area
/// reaches, which decide it as the whole terrain's do.
fn plan(input: &PlaceInput, own: Area) -> Option<Plan> {
    let rules = input.rules;
    if rules.is_empty() || rules.len() > MAX_RULES {
        return None;
    }
    let area = own.grown(og_cover::grid::reach(rules) as i32 + 1);
    let ground = og_cover::rules::Ground {
        clearings: input.clear.clearings.clone(),
        water: input.clear.water.clone(),
        standing: input.clear.standing.clone(),
        road: input.clear.road.clone(),
        ..input.ground.ground.clone()
    }
    .crop(area);
    let mut job = og_cover::gpu::job(&ground, rules, &input.ground.rasters, area, own).ok()?;
    let k = job.order.iter().position(|&i| i == rules.len() - 1)?;
    chunk_grids(&mut job, rules, own, k);
    Some(Plan { job, target: k })
}

/// Work backwards from the roots the chunk emits. A round reads competing
/// darts within one radius and those darts read earlier winners within one
/// more. Each dart reads earlier rules' winners only across a nonzero gap
/// (grid.wgsl `cover_make_dart`). Canopy depends on rule data, not winners.
/// Keep the job area and absolute cell coordinates: clipping the grids
/// changes neither hashes nor the row/column tie break or emission order.
fn chunk_grids(job: &mut Job, rules: &[og_cover::rules::Rule], own: Area, target: usize) {
    let halos = halos(rules, &job.order, target);
    job.cells = 0;
    for i in (0..job.grids.len()).rev() {
        let grid = &mut job.grids[i];
        match halos[i] {
            Some(halo) => *grid = Grid::of(&rules[job.order[i]], own.grown(halo)),
            None => grid.size = [0; 2],
        }
        let gpu = &mut job.gpu.rules[i];
        gpu.grid = [
            grid.first[0],
            grid.first[1],
            grid.size[0] as i32,
            grid.size[1] as i32,
        ];
        gpu.place[0] = job.cells as u32;
        job.cells += grid.cells();
    }
}

/// How far past a chunk each rule's cells are placed for it, in placement
/// order (`None`: none are).
fn halos(
    rules: &[og_cover::rules::Rule],
    order: &[usize],
    target: usize,
) -> [Option<i32>; MAX_RULES] {
    let mut needed = [0; MAX_RULES];
    let mut halos = [None; MAX_RULES];
    needed[target] = 1; // same extra unit as the full job's halo
    for i in (0..order.len()).rev() {
        if needed[i] == 0 {
            continue;
        }
        let rule = &rules[order[i]];
        let halo = needed[i] + 2 * rule.rounds * rule.radius[1];
        halos[i] = Some(halo as i32);
        for (j, margin) in needed[..i].iter_mut().enumerate() {
            let gap = rule.footprint.max(rules[order[j]].footprint);
            if gap > 0 {
                *margin = (*margin).max(halo + gap);
            }
        }
    }
    halos
}

/// The cells placing chunk `own` alone visits: its rules' grids, then the
/// rows its copies are emitted from. The GPU's time follows their sum
/// (0.11 to 0.12 ms a thousand on an RTX 3090), not the chunks' number.
/// 0 for rules no job holds, which nothing places ([`plan`]).
pub(crate) fn work(rules: &[og_cover::rules::Rule], own: Area) -> u64 {
    if rules.is_empty()
        || rules.len() > MAX_RULES
        || rules.iter().any(|r| og_cover::grid::check(r).is_err())
    {
        return 0;
    }
    let order = og_cover::grid::order(rules);
    let last = rules.len() - 1;
    let Some(target) = order.iter().position(|&i| i == last) else {
        return 0;
    };
    let halos = halos(rules, &order, target);
    let grid = |i: usize| halos[i].map(|h| Grid::of(&rules[order[i]], own.grown(h)));
    let placed: usize = (0..order.len()).filter_map(grid).map(|g| g.cells()).sum();
    let stride = grid(target).map_or(0, |g| g.size[0]);
    placed as u64 + u64::from(stride) * u64::from(Grid::of(&rules[last], own).size[1])
}

impl Plan {
    fn steps(&self) -> Vec<og_cover::gpu::Step> {
        let mut steps = self.job.steps();
        steps.retain(|s| s.cells != 0 && (s.pass != PASS_EMIT || s.rule as usize == self.target));
        steps
    }

    /// Emit only the rows crossed by this chunk. Keep the shared stride and
    /// absolute cell indices for hashing. `own` clips the columns and restores
    /// the original origin for cover_shape's conversion to floating point.
    fn emission(&self, rule: &og_cover::rules::Rule, own: Area) -> (og_cover::gpu::JobGpu, u32) {
        let grid = self.job.grids[self.target];
        let rows = Grid::of(rule, own);
        let mut gpu = self.job.gpu;
        gpu.own = [own.lo[0], own.lo[1], own.hi[0], own.hi[1]];
        let target = &mut gpu.rules[self.target];
        target.grid[1] = rows.first[1];
        target.grid[3] = rows.size[1] as i32;
        target.place[0] += (rows.first[1] - grid.first[1]) as u32 * grid.size[0];
        (gpu, rows.size[1] * grid.size[0])
    }
}

/// A job recorded this frame.
struct Pending {
    terrain_draw: usize,
    /// Its job's offset in the job buffer.
    job: u32,
    emit_job: u32,
    first_step: u32,
    steps: Vec<og_cover::gpu::Step>,
    cells: u64,
    chunk: ChunkGpu,
    parts: Vec<wgpu::BindGroup>,
}

/// Places chunks on the GPU.
pub(crate) struct CoverPlace {
    kernel_layout: wgpu::BindGroupLayout,
    chunk_layout: wgpu::BindGroupLayout,
    /// The kernel's passes and the chunk's, over the terrain layout, asked
    /// for when a cover is in the scene (gpu/deferred.rs).
    pipelines: Option<crate::deferred::Deferred<[wgpu::ComputePipeline; 6]>>,
    growth: super::growth::Growth,
    growth_cache: crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, u64, wgpu::Buffer)>,
    jobs: wgpu::Buffer,
    job_cap: u64,
    /// The largest job this frame (its binding's size).
    job_size: u64,
    steps: wgpu::Buffer,
    step_cap: u64,
    /// The cells, darts and copies of the largest job this frame.
    scratch: [wgpu::Buffer; 3],
    scratch_cells: u64,
    pending: Vec<Pending>,
    frame_jobs: Vec<u8>,
    frame_steps: Vec<u8>,
    /// Persistent per-pending-slot chunk uniform + cached bind group (eliminates
    /// per-chunk `buffer_init` and `create_bind_group`).
    chunk_slots: Vec<(
        wgpu::Buffer,
        crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, u64)>,
    )>,
    /// Cached kernel bind group keyed by `(jobs, job_size, scratch, steps)`.
    kernel_cache: crate::gpu::bind_cache::SingleBindCache<(
        wgpu::Buffer,
        u64,
        [wgpu::Buffer; 3],
        wgpu::Buffer,
    )>,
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
        &og_cover::gpu::wgsl::grid_source(0, super::ground::WGSL),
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
    pub(crate) fn bytes(&self) -> u64 {
        self.jobs.size()
            + self.steps.size()
            + self.scratch.iter().map(wgpu::Buffer::size).sum::<u64>()
            + self.chunk_slots.iter().map(|s| s.0.size()).sum::<u64>()
    }

    pub(crate) fn new(device: &wgpu::Device, growth: super::growth::Growth) -> CoverPlace {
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
                        min_binding_size: wgpu::BufferSize::new(JOB_HEAD),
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
            jobs: buffer(device, "cover place jobs", JOB_HEAD * 4, storage_usage()),
            job_cap: JOB_HEAD * 4,
            job_size: JOB_HEAD,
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
            chunk_slots: Vec::new(),
            kernel_cache: Default::default(),
            growth,
            growth_cache: Default::default(),
        }
    }

    /// Starts a frame's jobs.
    pub(crate) fn begin(&mut self) {
        self.pending.clear();
        self.job_size = JOB_HEAD;
        self.frame_jobs.clear();
        self.frame_steps.clear();
    }

    pub(crate) fn start(&mut self, device: &wgpu::Device, terrain_layout: &wgpu::BindGroupLayout) {
        if self.pipelines.is_none() {
            self.growth.start(device, terrain_layout);
            self.pipelines = Some(self.make(device, terrain_layout));
        }
    }

    /// Whether its pipelines were asked for and are not made yet.
    pub(crate) fn compiling(&self) -> bool {
        (self.pipelines.as_ref()).is_some_and(|p| p.poll().is_none() || !self.growth.made())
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
        self.start(device, terrain_layout);
        self.pipelines.as_ref().is_some_and(|p| p.ready().is_some())
            && self.growth.ready().is_some()
    }

    /// Only emit chunks already admitted this frame. Their original halos
    /// are inside the shared job, so ground outside them cannot affect them.
    pub(crate) fn batch(
        &mut self,
        terrain_draw: usize,
        input: &PlaceInput,
        chunks: &mut [([u32; 2], Area)],
        record: &mut impl FnMut(u32, u32, usize),
    ) {
        let (mut lo, mut area) = chunks[0];
        let mut hi = lo;
        for &(at, rect) in &chunks[1..] {
            for i in 0..2 {
                lo[i] = lo[i].min(at[i]);
                hi[i] = hi[i].max(at[i]);
                area.lo[i] = area.lo[i].min(rect.lo[i]);
                area.hi[i] = area.hi[i].max(rect.hi[i]);
            }
        }
        // Bound the emit stride and avoid evaluating large empty gaps in
        // a camera's advancing rim. Cap shared scratch at 16 MiB per buffer.
        let [w, h] = [0, 1].map(|i| hi[i] - lo[i] + 1);
        if w <= 8 && h <= 8 && w * h <= 2 * chunks.len() as u32 {
            let Some(p) = plan(input, area) else { return };
            if chunks.len() == 1 || p.job.cells <= 1 << 20 {
                let job = self.write_job(&p.job.bytes());
                let mut steps = p.steps();
                let mut emit = steps.pop().expect("target emits");
                for &([x, z], own) in chunks.iter() {
                    let (gpu, cells) = p.emission(input.rules.last().unwrap(), own);
                    let origin = input.frame.metres(own.lo);
                    let chunk = ChunkGpu {
                        model: input.model.to_cols_array_2d(),
                        origin: [origin.x, 0., origin.y, 0.],
                        counts: [p.target as u32, cells, 0, p.job.cells as u32],
                        individual: [0, 1, 0, 0],
                    };
                    // Only the first chunk clears and resolves the shared grid.
                    // Emit and shape read just the header, not water or clearings.
                    let emit_job = self.write_job(bytemuck::bytes_of(&gpu));
                    emit.cells = cells;
                    steps.push(emit);
                    record(x, z, self.pending.len());
                    self.push(Pending {
                        terrain_draw,
                        job,
                        emit_job,
                        first_step: 0,
                        steps: std::mem::take(&mut steps),
                        cells: p.job.cells as u64,
                        chunk,
                        parts: Vec::new(),
                    });
                }
                return;
            }
        }
        let axis = usize::from(h > w);
        let mid = lo[axis].midpoint(hi[axis]);
        chunks.sort_unstable_by_key(|(at, _)| at[axis]);
        let n = chunks.partition_point(|(at, _)| at[axis] <= mid);
        let (a, b) = chunks.split_at_mut(n);
        self.batch(terrain_draw, input, a, record);
        self.batch(terrain_draw, input, b, record);
    }

    fn write_job(&mut self, bytes: &[u8]) -> u32 {
        let job = self.frame_jobs.len() as u32;
        self.job_size = self.job_size.max(bytes.len() as u64);
        self.frame_jobs.extend_from_slice(bytes);
        // The next job's offset aligned for storage's dynamic offsets.
        let next = self.frame_jobs.len().next_multiple_of(256);
        self.frame_jobs.resize(next, 0);
        job
    }

    fn push(&mut self, mut pending: Pending) {
        pending.first_step = (self.frame_steps.len() as u64 / STEP_SLOT) as u32;
        for s in &pending.steps {
            let at = self.frame_steps.len();
            self.frame_steps.resize(at + STEP_SLOT as usize, 0);
            let row = [s.rule, s.round, s.pass, s.cells];
            self.frame_steps[at..at + 16].copy_from_slice(bytemuck::bytes_of(&row));
        }
        self.pending.push(pending);
    }

    /// Each output still has its own pool slot, draw count and uniform.
    pub(crate) fn part(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        placement: usize,
        slot_idx: usize,
        (index_count, [which, of]): (u32, [u32; 2]),
        (buffer, offset): (&wgpu::Buffer, u64),
    ) {
        if self.chunk_slots.len() <= slot_idx {
            let uniform = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("cover place chunk"),
                    size: std::mem::size_of::<ChunkGpu>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.chunk_slots.push((uniform, Default::default()));
        }
        let (uniform, cache) = &mut self.chunk_slots[slot_idx];
        let pending = &mut self.pending[placement];
        let mut data = pending.chunk;
        data.counts[2] = index_count;
        data.individual = [which, of, 0, 0];
        crate::traffic::write_buffer(queue, uniform, 0, bytemuck::bytes_of(&data));
        let chunk_layout = &self.chunk_layout;
        let chunk = cache
            .get_or_insert_with((buffer.clone(), offset), || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cover place chunk"),
                    layout: chunk_layout,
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
                })
            })
            .clone();
        pending.parts.push(chunk);
    }

    fn make(
        &self,
        device: &wgpu::Device,
        terrain_layout: &wgpu::BindGroupLayout,
    ) -> crate::deferred::Deferred<[wgpu::ComputePipeline; 6]> {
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
            let make = |entry| {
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
            };
            [
                make("cover_clear"),
                make("cover_dart_sites"),
                make("cover_darts"),
                make("cover_resolve"),
                make("cover_emit"),
                make("cover_chunk"),
            ]
        });
        crate::deferred::Start::start(&pipelines);
        pipelines
    }

    /// Writes this frame's jobs and steps (after every [`Self::push`]).
    pub(crate) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.pending.is_empty() {
            return;
        }
        // The last job's binding reads its largest size from its offset.
        let bytes = (self.frame_jobs.len() as u64).max(
            self.pending
                .iter()
                .map(|p| u64::from(p.emit_job))
                .max()
                .unwrap_or(0)
                + self.job_size,
        );
        self.frame_jobs.resize(bytes as usize, 0);
        if self.job_cap < bytes {
            self.job_cap = bytes.next_power_of_two();
            self.jobs = buffer(device, "cover place jobs", self.job_cap, storage_usage());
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
        let Some([clear, sites, darts, resolve, emit, chunk]) =
            self.pipelines.as_ref().and_then(|p| p.ready())
        else {
            return;
        };
        let Some(growth) = self.growth.ready() else {
            return;
        };
        let kernel_key = (
            self.jobs.clone(),
            self.job_size,
            self.scratch.clone(),
            self.steps.clone(),
        );
        let kernel_layout = &self.kernel_layout;
        let jobs = &self.jobs;
        let job_size = self.job_size;
        let scratch = &self.scratch;
        let steps = &self.steps;
        let growth_group = self
            .growth_cache
            .get_or_insert_with((jobs.clone(), job_size, scratch[1].clone()), || {
                self.growth.group(device, jobs, job_size, &scratch[1])
            });
        let kernel = self
            .kernel_cache
            .get_or_insert_with(kernel_key, || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cover place"),
                    layout: kernel_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: jobs,
                                offset: 0,
                                size: wgpu::BufferSize::new(job_size),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: scratch[0].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: scratch[1].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: scratch[2].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: steps,
                                offset: 0,
                                size: wgpu::BufferSize::new(16),
                            }),
                        },
                    ],
                })
            })
            .clone();
        // A separate blit and compute pass per chunk can exhaust Metal's
        // command buffers before submission. Clear shared cells in dispatch order.
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cover place"),
            timestamp_writes: None,
        });
        for p in self.pending.drain(..) {
            let Some(td) = terrain_draws.get(p.terrain_draw) else {
                continue;
            };
            let job = p.job;
            pass.set_bind_group(1, td.group(), &[0]);
            pass.set_bind_group(2, &p.parts[0], &[]);
            if p.steps[0].pass != PASS_EMIT {
                let first = (u64::from(p.first_step) * STEP_SLOT) as u32;
                pass.set_bind_group(0, &kernel, &[job, first]);
                pass.set_pipeline(clear);
                let groups = (p.cells as u32).div_ceil(WORKGROUP).max(1);
                let x = groups.min(65_535);
                pass.dispatch_workgroups(x, groups.div_ceil(x), 1);
            }
            for (i, s) in p.steps.iter().enumerate() {
                let step = ((u64::from(p.first_step) + i as u64) * STEP_SLOT) as u32;
                let job = if s.pass == PASS_EMIT { p.emit_job } else { job };
                pass.set_bind_group(0, &kernel, &[job, step]);
                let groups = s.cells.div_ceil(WORKGROUP).max(1);
                let x = groups.min(65_535);
                if s.pass == PASS_DARTS {
                    pass.set_pipeline(sites);
                    pass.dispatch_workgroups(x, groups.div_ceil(x), 1);
                    pass.set_bind_group(0, growth_group, &[job]);
                    pass.set_pipeline(growth);
                    pass.dispatch_workgroups(x, groups.div_ceil(x), 1);
                    pass.set_bind_group(0, &kernel, &[job, step]);
                }
                pass.set_pipeline(match s.pass {
                    PASS_DARTS => darts,
                    PASS_RESOLVE => resolve,
                    PASS_EMIT => emit,
                    _ => continue,
                });
                pass.dispatch_workgroups(x, groups.div_ceil(x), 1);
            }
            pass.set_pipeline(chunk);
            for part in &p.parts {
                pass.set_bind_group(2, part, &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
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

pub(crate) use crate::fields::cover_field::FADE;

/// The cover frame's distance of `metres` (units).
pub(crate) fn units(metres: f32) -> u32 {
    (metres.max(0.0) * UNITS as f32) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_cover::rules::Rule;

    const OWN: Area = Area {
        lo: [-315, 22],
        hi: [81, 407],
    };

    fn placement(rules: &[Rule]) -> Plan {
        let area = OWN.grown(og_cover::grid::reach(rules) as i32 + 1);
        let mut job = og_cover::gpu::job(&Default::default(), rules, &[], area, OWN).unwrap();
        let target = rules.len() - 1;
        chunk_grids(&mut job, rules, OWN, target);
        Plan { job, target }
    }

    #[test]
    fn interior_chunk_emits_the_same_absolute_cells_in_row_order() {
        let rule = Rule {
            radius: [20; 2],
            ..Rule::default()
        };
        let p = placement(std::slice::from_ref(&rule));
        let own = Area {
            lo: [-159, 95],
            hi: [17, 201],
        };
        let (gpu, count) = p.emission(&rule, own);
        let shared = p.job.gpu.rules[0];
        let out = gpu.rules[0];
        assert_eq!(gpu.own, [-159, 95, 17, 201]);
        let at = |r: &og_cover::gpu::RuleGpu, i: u32| {
            let w = r.grid[2];
            (r.grid[0] + i as i32 % w, r.grid[1] + i as i32 / w)
        };
        let grid = Grid::of(&rule, own);
        let mut cells = Vec::new();
        for i in 0..count {
            let (x, z) = at(&out, i);
            assert_eq!((x, z), at(&shared, out.place[0] + i - shared.place[0]));
            if (grid.first[0]..grid.first[0] + grid.size[0] as i32).contains(&x) {
                cells.push((x, z));
            }
        }
        assert_eq!(cells.len(), grid.cells());
        for (i, cell) in cells.into_iter().enumerate() {
            assert_eq!(
                cell,
                (
                    grid.first[0] + i as i32 % grid.size[0] as i32,
                    grid.first[1] + i as i32 / grid.size[0] as i32
                )
            );
        }
    }

    #[test]
    fn canopy_without_a_gap_needs_its_rule_but_no_cells() {
        let canopy = Rule {
            radius: [100; 2],
            canopy: 32768,
            ..Rule::default()
        };
        let plant = Rule {
            radius: [10; 2],
            rounds: 2,
            shade: Some([0; 4]),
            ..Rule::default()
        };
        let alone = placement(std::slice::from_ref(&plant));
        let shaded = placement(&[canopy, plant]);
        assert_eq!(shaded.job.gpu.rules[0].place[1], 32768);
        assert_eq!(shaded.job.cells, alone.job.cells);
        assert_eq!(shaded.job.grids[1], alone.job.grids[0]);
        assert!(shaded.steps().iter().all(|s| s.rule == 1));
    }

    #[test]
    fn intervening_footprint_needs_both_neighbours_but_only_target_emits() {
        let rules = [
            Rule {
                radius: [20; 2],
                ..Rule::default()
            },
            Rule {
                radius: [40; 2],
                footprint: 13,
                ..Rule::default()
            },
            Rule {
                radius: [10; 2],
                rounds: 2,
                ..Rule::default()
            },
        ];
        let plan = placement(&rules);
        let steps = plan.steps();
        let passes = |rule| {
            steps
                .iter()
                .filter(|s| s.rule == rule)
                .map(|s| s.pass)
                .collect::<Vec<_>>()
        };
        assert_eq!(passes(0), [PASS_DARTS, PASS_RESOLVE]);
        assert_eq!(passes(1), [PASS_DARTS, PASS_RESOLVE]);
        assert_eq!(
            passes(2),
            [
                PASS_DARTS,
                PASS_RESOLVE,
                PASS_DARTS,
                PASS_RESOLVE,
                PASS_EMIT
            ]
        );
        // Two rounds at 10, then two footprint crossings and a round at
        // each of 40 and 20. Both crossings matter even with zero end gaps.
        let halo = 1 + 4 * 10 + 2 * 13 + 2 * (40 + 20);
        assert_eq!(plan.job.grids[0], Grid::of(&rules[0], OWN.grown(halo)));
        let mut offsets = plan
            .job
            .grids
            .iter()
            .enumerate()
            .map(|(i, g)| (plan.job.gpu.rules[i].place[0] as usize, g.cells()))
            .collect::<Vec<_>>();
        offsets.sort_unstable();
        let mut end = 0;
        for (start, cells) in offsets {
            assert_eq!(start, end);
            end += cells;
        }
        assert_eq!(end, plan.job.cells);
    }
}
