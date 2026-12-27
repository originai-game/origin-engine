//! The simulated wind field every vegetation tier reads (G2): grass blades,
//! scattered copies and their impostor cards, meshlet trees and swaying
//! models lean by one camera-centred field on the GPU instead of each
//! evaluating its own analytic wind (`shaders/wind_field.wgsl`).
//!
//! Two levels of [`N`]² cells, [`FINE_CELL`] and [`COARSE_CELL`] metres,
//! snapped to their cells around the camera, hold a velocity advanced by a
//! stable-fluids step (Stam 1999) towards og.Wind's travelling gusts,
//! stirred by curl-noise turbulence (og.Wind.turbulence) and pushed by
//! [`WindMotor`]s (Rockenbeck, *Blowing from the West*, GDC 2021), and a
//! lean driven by it through a damped spring per cell, so gusts arrive and
//! settle. Grass blades are generated afresh each frame and keep no state,
//! so the spring lives in the field's cells rather than on each blade;
//! each blade still sways on its own on top of it.
//!
//! The field also remembers how far its gusts, eddies and motors carried the
//! air off the mean wind's path, and how much denser that left it: what the
//! fog's patches ([`crate::FogPatches`]) are drifted by, so a scene with
//! patchy fog runs the field in still air too.
//!
//! The field steps once per tick, never per frame: a frame at the tick
//! already drawn advances no physics. Every frame interpolates the last
//! two spring states and keeps the lean it showed for motion vectors.
//! Each tick's step reads that tick's
//! wind, so the same ticks draw the same field on every run. A first frame,
//! a jump back or one of more than [`crate::fields::MAX_CATCH_UP`] ticks starts the field
//! from the wind's target and runs [`WARM_STEPS`] ticks up to the tick
//! drawn. Visual only: nothing reads it back, and the tick never sees it
//! (og.Wind's analytic lean stays what gameplay may read).
//!
//! Without compute (`RenderCapabilities.compute` false) the field never
//! runs and every tier keeps og.Wind's analytic lean, as before.

use crate::fields::catch_up::catch_up;
use crate::fields::window;
use crate::gpu::copy::GpuCopy;
use glam::{DVec2, IVec2, Vec3};

/// wind_field.wgsl, after wind_common.wgsl.
pub(crate) fn source() -> String {
    format!(
        "{}{}{}{}",
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        wgsl!("wind_motor.wgsl"),
        wgsl!("wind_field.wgsl")
    )
}

/// Cells a side of each level.
pub const N: u32 = 128;
/// The fine level's cell (m): 256 m across.
pub const FINE_CELL: f64 = 2.0;
/// The coarse level's cell (m): 2 km across.
pub const COARSE_CELL: f64 = 16.0;
/// The most motors a frame drives the field with (the nearest first).
pub const MAX_MOTORS: usize = 16;
/// Jacobi iterations of the pressure per step (even: it ends in `pressure`).
/// Pressure is warm-started and scrolled across camera shifts, so 10
/// iterations per tick converges cleanly without excess compute cost.
const JACOBI: u32 = 10;
/// Ticks run from the wind's target when the field starts (bounded so a
/// first frame or jump stays well under TDR budgets).
pub const WARM_STEPS: u64 = 24;
/// Ticks the field keeps stepping after its last driver (og.Wind or a
/// motor) went, so vegetation springs back and the air calms rather than
/// snapping still: 3 s at 60 Hz.
pub const SETTLE_TICKS: u64 = 180;
/// What a cell leans by per m/s without og.Wind (motors in still air).
const CALM_LEAN: f32 = crate::Wind::LEAN_PER_MPS;
/// One step's uniform, padded to the dynamic offset's alignment.
const SLOT: u64 = (std::mem::size_of::<SimGpu>() as u64).next_multiple_of(256);

/// The most a cell of the field leans (wind_field.wgsl WIND_MAX_LEAN).
pub const MAX_LEAN: f32 = 1.5;

/// The most anything leans in og.Wind `wind` (strength above 0), the field
/// running or not, with motors in the scene or not: og.Wind's gusts, plus
/// the turbulence's curl (at most about 2.1 times its share of the speed,
/// the value noise's steepest slope on both axes) and the spring's
/// overshoot (under 20 % at its damping), capped as the field caps it;
/// motors can push a cell to the cap. What culling bounds widen by.
pub fn lean_cap(wind: Option<crate::Wind>, motors: bool) -> f32 {
    let analytic = wind.map_or(0.0, |w| {
        w.strength.max(0.0) * (1.0 + w.gust.clamp(0.0, 1.0))
    });
    let field = wind.map_or(0.0, |w| {
        w.strength.max(0.0)
            * (1.0 + w.gust.clamp(0.0, 1.0) + 2.1 * w.turbulence.clamp(0.0, 1.0))
            * 1.2
    });
    analytic
        .max(field.min(MAX_LEAN))
        .max(if motors { MAX_LEAN } else { 0.0 })
}

/// A local push on the wind field (og.WindMotor), in the scene's space,
/// and how it pushes: the air's own motor (`og_env::air`), the one the
/// tick moves ropes, cloths and bodies with. The field is a sheet over the
/// ground, so it takes a motor's horizontal part.
pub use og_env::air::{Motor as WindMotor, MotorKind as WindMotorKind};

/// `Sim` in wind_field.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SimGpu {
    corner: [[f32; 4]; 2],
    shift: [[i32; 4]; 2],
    wind: crate::wind::WindFieldGpu,
    drive: [f32; 4],
    step: [f32; 4],
    motors: [[f32; 4]; 3 * MAX_MOTORS],
}

/// The field's grid as the tiers read it (`WindField.grid`, `grid_outer`):
/// the fine level's corner from the scene's origin, its cell and 1 when
/// it runs; the coarse level's corner, cell and cells a side.
pub type WindGrid = [[f32; 4]; 2];

/// The grid of a field that does not run: every tier leans analytically.
pub const NO_GRID: WindGrid = [[0.0; 4], [0.0, 0.0, 0.0, N as f32]];

/// The field's level cells: each level's first cell, in whole cells of
/// the world (absolute, so the origin moving does not move them).
fn level_cells(camera: DVec2) -> [IVec2; 2] {
    [FINE_CELL, COARSE_CELL].map(|cell| window::first_cell(camera, cell, N))
}

/// The tiers' [`WindGrid`] for level cells `cells`, the scene's origin at
/// `origin` (world).
fn grid_of(cells: [IVec2; 2], origin: DVec2) -> WindGrid {
    let fine = window::corner_from(cells[0], FINE_CELL, origin);
    let coarse = window::corner_from(cells[1], COARSE_CELL, origin);
    [
        [fine.x, fine.y, FINE_CELL as f32, 1.0],
        [coarse.x, coarse.y, COARSE_CELL as f32, N as f32],
    ]
}

struct Gpu {
    /// Asked for when the field is made; nothing steps until they are
    /// ready (gpu/deferred.rs).
    pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 6]>,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    slots: u64,
    /// The field's state (velocity, lean, pressure and their steps), kept
    /// for a presentation checkpoint's copy.
    buffers: [wgpu::Buffer; 7],
}

/// A calm frame is known history even though it needed no GPU buffers.
#[derive(Clone, Copy)]
enum LastField {
    Unknown,
    Calm(u64),
    Active(u64, [IVec2; 2]),
}

/// [`WindFieldSim::save`].
pub(crate) struct WindSave {
    copy: Option<GpuCopy>,
    last: LastField,
    drive: Option<Drive>,
}

impl WindSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.copy.as_ref().map_or(0, GpuCopy::bytes)
    }
}

/// The field: its GPU state, and what it last stepped.
pub(crate) struct WindFieldSim {
    gpu: Option<Gpu>,
    layout: Option<wgpu::BindGroupLayout>,
    _lean: wgpu::Texture,
    pub(crate) lean_view: wgpu::TextureView,
    last: LastField,
    /// What it has stepped to once this frame's steps are recorded: a frame
    /// planned and left leaves them to the next.
    pending: Option<LastField>,
    /// This frame's steps (uniform slots) to encode.
    steps: u32,
    /// This frame's grid.
    grid: [WindGrid; 2],
    /// The last tick something drove the field, the most it could lean
    /// then and its lean per m/s: what it settles with after.
    drive: Option<Drive>,
    /// The most anything leans this frame ([`lean_cap`]; 0: the field is off).
    cap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drive {
    tick: u64,
    cap: f32,
    lean_per_ms: f32,
}

/// Whether the field runs at `tick`: driven now (`driven`), or settling
/// within [`SETTLE_TICKS`] after the last tick it was driven.
fn runs(driven: bool, last_driven: Option<u64>, tick: u64) -> bool {
    driven || last_driven.is_some_and(|t| tick >= t && tick - t <= SETTLE_TICKS)
}

impl WindFieldSim {
    /// The field, run on the GPU when `compute` (else only its texture, which
    /// no tier reads: their grid says it does not run).
    pub(crate) fn new(device: &wgpu::Device, compute: bool) -> WindFieldSim {
        let lean = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wind field"),
            size: wgpu::Extent3d {
                width: N,
                height: 6 * N,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: if compute {
                wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST
            } else {
                wgpu::TextureUsages::TEXTURE_BINDING
            },
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let lean_view = lean.create_view(&Default::default());
        let layout = compute.then(|| {
            let storage = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            };
            let mut entries = vec![wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<SimGpu>() as u64),
                },
                count: None,
            }];
            entries.extend((1..8).map(storage));
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 8,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba16Float,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            });
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("wind field"),
                entries: &entries,
            })
        });
        WindFieldSim {
            gpu: None,
            layout,
            _lean: lean,
            lean_view,
            last: LastField::Unknown,
            pending: None,
            steps: 0,
            grid: [NO_GRID; 2],
            drive: None,
            cap: 0.0,
        }
    }

    /// This frame's grid (`WindField.grid`, `grid_outer`).
    pub(crate) fn grids(&self) -> [WindGrid; 2] {
        self.grid
    }

    /// The most anything leans this frame, the field driven or settling
    /// ([`lean_cap`]): what culling bounds widen by.
    pub(crate) fn lean_cap(&self) -> f32 {
        self.cap
    }

    /// Start the solver without stepping it or advancing its tick history.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn start(&mut self, device: &wgpu::Device, scene: &crate::RenderScene) {
        if scene.atmosphere.wind.is_some_and(|w| w.strength > 0.0)
            || !scene.atmosphere.wind_motors.is_empty()
        {
            self.gpu(device, WARM_STEPS + 1);
        }
    }

    /// The pipelines and buffers, made on the first frame that runs the
    /// field, with `slots` uniform slots at least.
    fn gpu(&mut self, device: &wgpu::Device, slots: u64) -> Option<&Gpu> {
        let layout = self.layout.as_ref()?;
        if self.gpu.as_ref().is_some_and(|g| g.slots >= slots) {
            return self.gpu.as_ref();
        }
        let slots = slots.next_power_of_two().max(16);
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("wind field"),
                source: wgpu::ShaderSource::Wgsl(source().into()),
            },
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("wind field"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let device_ = device.clone();
        let pipelines = crate::deferred::Deferred::anywhere(move || {
            let device = &device_;
            [
                "advect",
                "divergence_pass",
                "jacobi_a",
                "jacobi_b",
                "project",
                "present",
            ]
            .map(|entry| {
                crate::traffic::create_compute_pipeline(
                    device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("wind field"),
                        layout: Some(&pl),
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(device).as_ref(),
                    },
                )
            })
        });
        crate::deferred::Start::start(&pipelines);
        let cells = 2 * u64::from(N) * u64::from(N);
        // Both levels share air pressure but keep separate blade and crown springs.
        let spring_bytes = cells * 2 * 16;
        let buffer = |label, size| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    // Copied for a presentation checkpoint (renderer/history.rs).
                    usage: wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_SRC
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let buffers = [
            buffer("wind velocity", spring_bytes),
            buffer("wind lean", spring_bytes),
            buffer("wind velocity step", spring_bytes),
            buffer("wind lean step", spring_bytes),
            buffer("wind pressure", cells * 4),
            buffer("wind pressure step", cells * 4),
            buffer("wind divergence", cells * 4),
        ];
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("wind field"),
                size: SLOT * slots,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform,
                offset: 0,
                size: wgpu::BufferSize::new(std::mem::size_of::<SimGpu>() as u64),
            }),
        }];
        entries.extend(
            buffers
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry {
                    binding: i as u32 + 1,
                    resource: b.as_entire_binding(),
                }),
        );
        entries.push(wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::TextureView(&self.lean_view),
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wind field"),
            layout,
            entries: &entries,
        });
        self.gpu = Some(Gpu {
            pipelines,
            group,
            uniform,
            slots,
            buffers,
        });
        self.gpu.as_ref()
    }

    /// Plans this frame's steps and writes their uniforms: the ticks since
    /// the last one stepped, each with that tick's wind. Nothing to encode
    /// when the field does not run (no compute, or neither wind nor
    /// motors), and then its grid says so.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        previous: Option<crate::wind::WindSample>,
    ) {
        self.steps = 0;
        self.pending = None;
        let wind = scene.atmosphere.wind.filter(|w| w.strength > 0.0);
        let motors_on = !scene.atmosphere.wind_motors.is_empty();
        let patchy =
            (scene.atmosphere.fog).is_some_and(|f| f.patches.iter().any(crate::FogPatches::shows));
        let driven = wind.is_some() || motors_on;
        let off = |me: &mut Self| {
            me.grid = [NO_GRID; 2];
            me.last = LastField::Calm(scene.frame.tick);
            me.drive = None;
            me.cap = lean_cap(wind, motors_on);
        };
        if self.layout.is_none() {
            return off(self);
        }
        let sref = |w: crate::Wind| w.speed.max(1.0);
        if driven {
            self.drive = Some(Drive {
                tick: scene.frame.tick,
                cap: lean_cap(wind, motors_on),
                lean_per_ms: wind.map_or(CALM_LEAN, |w| w.strength / sref(w)),
            });
        }
        let leaning = runs(driven, self.drive.map(|d| d.tick), scene.frame.tick);
        if !leaning && !patchy {
            return off(self);
        }
        self.cap = if driven {
            lean_cap(wind, motors_on)
        } else if leaning {
            self.drive.map_or(0.0, |d| d.cap)
        } else {
            0.0
        };
        self.step(device, queue, scene, wind, previous);
    }

    /// [`WindFieldSim::prepare`]'s steps once the field runs: its pipelines
    /// and buffers, made the first time, and the steps' uniforms.
    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[inline(never)]
    fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        wind: Option<crate::Wind>,
        previous: Option<crate::wind::WindSample>,
    ) {
        let sref = |w: crate::Wind| w.speed.max(1.0);
        let lean_per_ms = self.drive.map_or(CALM_LEAN, |d| d.lean_per_ms);
        let origin = scene.frame.origin.as_dvec3();
        let eye = scene.frame.camera.position.as_dvec3() + origin;
        let camera_cells = level_cells(DVec2::new(eye.x, eye.z));
        // The buffers are made once, with a slot for every warm-up tick;
        // new buffers hold nothing, so the field starts again.
        let Some(gpu) = self.gpu(device, WARM_STEPS + 1) else {
            self.grid = [NO_GRID; 2];
            return;
        };
        // Its state is kept from step to step: while its pipelines are not
        // ready nothing steps (and nothing leans by it), and the first
        // frame that runs catches up the ticks since.
        if gpu.pipelines.ready().is_none() {
            self.grid = [NO_GRID; 2];
            self.last = LastField::Unknown;
            return;
        }
        let uniform = gpu.uniform.clone();
        // A gust after still air starts with a resting spring. Seed one
        // calm step instead of replaying the new wind before it existed.
        let tick = scene.frame.tick;
        let (last, previous_cells, calm) = match self.last {
            LastField::Active(t, cells) => (Some(t), cells, None),
            LastField::Calm(t) if tick >= t && tick - t <= crate::fields::MAX_CATCH_UP => {
                (None, camera_cells, Some(t))
            }
            _ => (None, camera_cells, None),
        };
        let steps = catch_up(last, tick, calm.map_or(WARM_STEPS, |t| tick - t + 1));
        let (restart, first, count) = (steps.restart, steps.first, steps.count);
        let cells = if count == 0 {
            previous_cells
        } else {
            camera_cells
        };
        self.grid = [cells, previous_cells].map(|c| grid_of(c, DVec2::new(origin.x, origin.z)));
        if last.is_none() {
            self.grid[1] = NO_GRID;
        }
        let motors = (count != 0).then(|| motors_gpu(scene, eye));
        let mut bytes = vec![0u8; (SLOT * (count + 1)) as usize];
        for k in 0..count {
            let motors = motors.as_ref().expect("stepping the field");
            let tick = first + k;
            let seed_calm = Some(tick) == calm;
            let wind = wind.filter(|_| !seed_calm);
            let w = wind.unwrap_or(crate::Wind {
                strength: 0.0,
                turbulence: 0.0,
                ..crate::Wind::default()
            });
            let sref = sref(w);
            let shift = |level: usize| {
                let d = if k == 0 {
                    cells[level] - previous_cells[level]
                } else {
                    IVec2::ZERO
                };
                [d.x, d.y, i32::from(restart && k == 0), 0]
            };
            let corner = |level: usize, cell: f64| {
                let c = window::corner(cells[level], cell);
                [c.x as f32, c.y as f32, cell as f32, 0.0]
            };
            let sim = SimGpu {
                corner: [corner(0, FINE_CELL), corner(1, COARSE_CELL)],
                shift: [shift(0), shift(1)],
                wind: crate::wind::field_gpu_at(
                    crate::wind::WindSample::at(
                        w,
                        tick as f64 / f64::from(scene.frame.tick_rate.max(1e-3)),
                        scene
                            .atmosphere
                            .wind_drift
                            .before((scene.frame.tick - tick) as f64),
                        previous,
                    ),
                    Vec3::ZERO,
                    NO_GRID,
                ),
                drive: [
                    sref,
                    lean_per_ms,
                    w.turbulence.clamp(0.0, 1.0),
                    w.gust_size.max(1.0),
                ],
                step: [
                    1.0 / scene.frame.tick_rate.max(1e-3),
                    0.0,
                    if seed_calm { 0.0 } else { motors.1 as f32 },
                    N as f32,
                ],
                motors: motors.0,
            };
            let at = (SLOT * k) as usize;
            bytes[at..at + std::mem::size_of::<SimGpu>()].copy_from_slice(bytemuck::bytes_of(&sim));
        }
        // The presentation slot also runs on repeated ticks. It never advances the solver.
        let mut present: SimGpu = bytemuck::Zeroable::zeroed();
        present.corner = [FINE_CELL, COARSE_CELL].map(|cell| [0.0, 0.0, cell as f32, 0.0]);
        present.step = [
            scene.frame.tick_fraction(),
            f32::from(last.is_some()),
            0.0,
            N as f32,
        ];
        let at = (SLOT * count) as usize;
        bytes[at..at + std::mem::size_of::<SimGpu>()].copy_from_slice(bytemuck::bytes_of(&present));
        crate::traffic::write_buffer(queue, &uniform, 0, &bytes);
        self.steps = count as u32;
        self.pending = Some(LastField::Active(scene.frame.tick, cells));
    }

    /// The field as the last frame left it, copied for a presentation
    /// checkpoint (`renderer/history.rs`): its buffers and lean (when
    /// made), the tick and cells it last stepped and its drive.
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> WindSave {
        WindSave {
            copy: self.gpu.as_ref().map(|g| {
                let buffers: Vec<&wgpu::Buffer> = g.buffers.iter().collect();
                GpuCopy::of(device, encoder, &[&self._lean], &buffers)
            }),
            last: self.last,
            drive: self.drive,
        }
    }

    /// Brings back [`WindFieldSim::save`]'s field; true when it came back
    /// (or neither had one). Otherwise the field starts again, as after a
    /// jump back.
    pub(crate) fn restore(&mut self, encoder: &mut wgpu::CommandEncoder, saved: &WindSave) -> bool {
        let back = match (&saved.copy, &self.gpu) {
            (Some(c), Some(g)) => {
                let buffers: Vec<&wgpu::Buffer> = g.buffers.iter().collect();
                c.back(encoder, &[&self._lean], &buffers)
            }
            (None, None) => true,
            (None, Some(_)) => !matches!(saved.last, LastField::Active(..)),
            (Some(_), None) => false,
        };
        if back {
            self.last = saved.last;
            self.drive = saved.drive;
        } else {
            self.last = LastField::Unknown;
            self.drive = None;
        }
        back
    }

    /// Whether the wind field has GPU compute steps to encode this frame.
    #[inline]
    pub(crate) fn has_work(&self) -> bool {
        self.gpu.is_some() && self.grid[0] != NO_GRID
    }

    /// Records this frame's steps, before any pass that reads the field.
    pub(crate) fn encode(&mut self, encoder: &mut crate::Encoder) {
        let Some(gpu) = self.gpu.as_ref().filter(|_| self.grid[0] != NO_GRID) else {
            return;
        };
        if let Some(stepped) = self.pending.take() {
            self.last = stepped;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("wind field"),
            timestamp_writes: None,
        });
        let groups = N.div_ceil(8);
        let [advect, divergence, jacobi_a, jacobi_b, project, present] = gpu.pipelines.wait();
        for k in 0..self.steps {
            pass.set_bind_group(0, &gpu.group, &[(SLOT * u64::from(k)) as u32]);
            let mut run = |p: &wgpu::ComputePipeline| {
                pass.set_pipeline(p);
                pass.dispatch_workgroups(groups, groups, 2);
            };
            run(advect);
            run(divergence);
            for _ in 0..JACOBI / 2 {
                run(jacobi_a);
                run(jacobi_b);
            }
            run(project);
        }
        pass.set_bind_group(0, &gpu.group, &[(SLOT * u64::from(self.steps)) as u32]);
        pass.set_pipeline(present);
        pass.dispatch_workgroups(groups, groups, 2);
    }
}

/// The scene's motors nearest the eye (world `eye`), at most
/// [`MAX_MOTORS`], as wind_field.wgsl's rows (absolute x, z), and how many.
fn motors_gpu(scene: &crate::RenderScene, eye: glam::DVec3) -> ([[f32; 4]; 3 * MAX_MOTORS], usize) {
    let origin = scene.frame.origin.as_dvec3();
    let mut near: Vec<&WindMotor> = scene
        .atmosphere
        .wind_motors
        .iter()
        .filter(|m| m.radius > 0.0 && m.strength.is_finite() && m.strength != 0.0)
        .collect();
    let d = |m: &WindMotor| (m.position.as_dvec3() + origin - eye).length_squared();
    near.sort_by(|a, b| d(a).total_cmp(&d(b)));
    let mut rows = [[0.0; 4]; 3 * MAX_MOTORS];
    let mut n = 0;
    for m in near {
        let at = m.position.as_dvec3() + origin;
        let dy = ground_delta(scene, m.position).unwrap_or(-at.y as f32);
        if dy.abs() >= m.radius {
            continue;
        }
        let kind = match m.kind {
            WindMotorKind::Omni => 0.0,
            WindMotorKind::Directional => 1.0,
            WindMotorKind::Vortex => 2.0,
        };
        rows[3 * n] = [at.x as f32, at.z as f32, m.radius, m.strength];
        rows[3 * n + 1] = m.direction.extend(kind).to_array();
        rows[3 * n + 2] = [dy, m.band_width, 0.0, 0.0];
        n += 1;
        if n == MAX_MOTORS {
            break;
        }
    }
    (rows, n)
}

// The field is horizontal. Sample the nearest resident surface once per
// motor, not per cell, so moving uphill doesn't weaken a ground-level gust.
fn ground_delta(scene: &crate::RenderScene, position: Vec3) -> Option<f32> {
    use crate::ground::{Ground, TerrainSource, TileGround};
    scene
        .world
        .terrains
        .iter()
        .filter_map(|terrain| {
            let source = scene.terrain_sources().0.get(terrain.terrain.index())?;
            let layout = source.layout().ok()?;
            let local = terrain.transform.inverse().transform_point3(position);
            let p = glam::Vec2::new(local.x, local.z);
            if (p.abs() * 2.0).cmpgt(layout.size).any() {
                return None;
            }
            let tiles;
            let ground: &dyn Ground = match source {
                TerrainSource::Data(data, ..) => data,
                TerrainSource::Stream {
                    tiles: resident, ..
                } => {
                    tiles = TileGround {
                        layout,
                        tiles: resident,
                    };
                    &tiles
                }
            };
            if ground.hole(p)? {
                return None;
            }
            Some((ground.height(p)? - local.y) * terrain.transform.y_axis.y)
        })
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
}
