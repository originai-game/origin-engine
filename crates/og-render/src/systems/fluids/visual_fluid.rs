//! Visual fluids (og-physics' og.Fluid3D with SIMULATION_VISUAL): MLS-MPM
//! on the GPU for looks only, nothing read back, drawn by the screen-space
//! fluid ([`crate::Fluid3d`]). Ported from matsuoka-601/WebGPU-Ocean
//! (MIT); `shaders/visual_fluid.wgsl` and third_party/webgpu-ocean/ have
//! the method, the licence and the changes.
//!
//! The host hands in, each frame, where the fluid is and how it is set
//! ([`VisualFluid`]); the renderer owns its particles. Ticks drive it as
//! they drive visual bodies: a frame steps the ticks since the one it last
//! drew (up to [`crate::fields::MAX_CATCH_UP`]); a world that went
//! back, jumped further, or a fluid whose spawn changed starts again from
//! its spawn box (no preroll: the box falls as a dam breaks).
//!
//! Units: the solver works in grid cells and in upstream's time unit of
//! which one step is 0.2; a step is `1 / (tick rate · substeps)` seconds,
//! so gravity and the emitter's velocity are scaled into it, and enough
//! substeps are taken that gravity stays within upstream's stable range
//! and the fastest fall stays under the shader's speed clamp.
//!
//! Solids are one field on the grid (`write_solids`): the container's
//! walls, the scene's colliders and the fluid's own ([`VisualFluid::solids`])
//! are all written to it, with the velocity of those that move, whenever
//! they or the grid change, and the solver meets a solid nowhere else.
//! They are one solid, not several: where two touch or overlap, a node
//! inside them holds the way to the open, not the way out of the nearer
//! one into the other (`join_solids`). One too thin for the grid to hold its
//! inside, a leaf, parts the water on its two sides: each shares only the
//! nodes on its own (`side_of`). A gap is only as good as the cells across
//! it: two or more pass about the water they should (within a third of an
//! orifice's at one alignment or another), one passes from a fifth of it to
//! half as much again by where it falls on the grid, and under one none.
//! What must flow through a narrower one takes a finer [`VisualFluid::cell`].
//! What is not a solid stays an open boundary
//! of its own: the emitter, the sink, a fall's outlet and the edge of a
//! container without walls.
//!
//! Pressure and secondary drops sample the particle's last contact. The
//! foam field instead drains a queue of water crossings, independent of
//! particle recycling, solver ticks and interpolated frames.

use crate::fluid::{
    CONTACT_LAYOUT, ENTRY_LAYOUT, ENTRY_OFFSET, FluidWater, Grid, LIP_THREADS, MAX_PARTICLES,
    VisualFluid,
};
use crate::{Deferred, SceneCollider};
use glam::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) const WGSL: &str = wgsl_library!("visual_fluid.wgsl");
const COLLIDERS: &str = wgsl!("scene_colliders.wgsl");

/// The solver's source: the colliders, then the fluid.
pub(crate) fn source() -> String {
    let w = match std::env::var("OG_DIAG_VF").as_deref() {
        Ok("base") => { let x = WGSL.replacen("fn live_slot(k: u32) -> u32 {", "fn live_slot(k: u32) -> u32 { if k < head[N] { return k; } else { return NO_SLOT; }", 1); assert!(x != WGSL); x }
        Ok("append") => { let x = WGSL.replacen("fn block_word(p: vec3<f32>) -> u32 {", "fn block_word(p: vec3<f32>) -> u32 { if p.x > -9.0 { return live_word() + 1u; }", 1); assert!(x != WGSL); x }
        _ => WGSL.to_string(),
    };
    format!("{COLLIDERS}\n{w}")
}

// Matches the extra instances reserved by fluid3d.rs. Three vectors per
// secondary (at most 3 MiB); a non-lip needs only a valid binding.
const SECONDARY_STRIDE: u64 = 48;

fn secondary_count(lip: bool, n: u32) -> u32 {
    if lip { n.div_ceil(4) } else { 0 }
}

// A particle can enter at most once per tick. Reserve a catch-up batch,
// capped at 8 MiB per lip. Once full, discard new entries until drained;
// concurrent hits in the last substep compete for the remaining slots.
fn entry_capacity(n: u32) -> u32 {
    (n * crate::fields::MAX_CATCH_UP as u32).min(MAX_PARTICLES)
}

/// The radius of the drops falling water breaks into (m): a sheet tears
/// into ligaments and those into drops of a millimetre or two (the
/// capillary length of water is 2.7 mm; Villermaux, *Fragmentation*, Annu.
/// Rev. Fluid Mech. 39, 2007).
const DROP_RADIUS: f32 = 0.0015;

/// Header words (`shaders/visual_fluid.wgsl`).
mod h {
    pub const N: usize = 0;
    pub const COUNT: usize = 1;
    pub const RESET: usize = 2;
    pub const SEED: usize = 3;
    pub const DIMS: usize = 4;
    pub const H: usize = 7;
    pub const ORIGIN: usize = 8;
    pub const GRAVITY: usize = 11;
    pub const STIFFNESS: usize = 14;
    pub const VISCOSITY: usize = 15;
    pub const REST_DENSITY: usize = 16;
    pub const FIXED: usize = 17;
    pub const CONTAINER_MIN: usize = 18;
    pub const CONTAINER_MAX: usize = 21;
    pub const SPAWN_AT: usize = 24;
    pub const SPAWN_STEP: usize = 27;
    pub const LATTICE: usize = 30;
    pub const EMIT_AT: usize = 32;
    pub const EMIT_RADIUS: usize = 35;
    pub const EMIT_V: usize = 36;
    pub const DROP_RADIUS: usize = 39;
    pub const SINK_MIN: usize = 40;
    pub const SINK_MAX: usize = 43;
    pub const SINKING: usize = 46;
    pub const COLLIDER_LIST: usize = 47;
    pub const RADIUS: usize = 48;
    pub const DRAW_RADIUS: usize = 49;
    pub const COLOR: usize = 50;
    pub const DENSITY_K: usize = 53;
    pub const OUT: usize = 54;
    pub const FOAM_KEEP: usize = 55;
    pub const METRE_SPEED: usize = 56;
    pub const SUBSTEPS: usize = 57;
    pub const ACCEL_SCALE: usize = 58;
    pub const QUOTAS: usize = 59;
    pub const WHITE: usize = 60;
    pub const INSTANCE: usize = 61;
    pub const OPEN: usize = 62;
    pub const LIP: usize = 63;
    pub const LIP_ACROSS: usize = 64;
    pub const LIP_HALF: usize = 67;
    pub const LIP_BRINK: usize = 68;
    pub const LIP_TABLE: usize = 69;
    pub const ALIVE: usize = LIP_TABLE + 3 * (super::LIP_THREADS + 1);
    pub const QUOTA_TABLE: usize = ALIVE + crate::fields::MAX_CATCH_UP as usize + 1;
    /// The solid field's first word in the grid's buffer.
    pub const SOLID: usize = QUOTA_TABLE + crate::fields::MAX_CATCH_UP as usize;
    pub const SHIFT: usize = SOLID + 1;
    pub const CLOCK: usize = SHIFT + 3;
    pub const LEN: usize = CLOCK + 2;
}

/// Its buffers.
impl Grid {
    fn cells(&self) -> u32 {
        self.dims.iter().product()
    }

    /// The grid's buffer in words: a node's four values in two words each,
    /// for a fall the outstanding discharge and a pool mass per node, then
    /// the solid field (visual_fluid.wgsl `write_solids`), six words a
    /// node, from the word returned second; last the order its live
    /// particles are taken in (`order_live`): their number, one a block of
    /// 4 cells cubed, and their slots.
    fn words(&self, fall: bool) -> (u64, u32) {
        let cells = self.cells();
        let solid = if fall { cells * 9 + 1 } else { cells * 8 };
        let blocks: u32 = self.dims.iter().map(|d| d.div_ceil(4)).product();
        let order = 1 + u64::from(blocks) + u64::from(self.n);
        (u64::from(solid) + u64::from(cells) * 6 + order, solid)
    }
}

/// Integrate the actual discharge. Recomputing lifetime births from the
/// latest rate would retract live slots whenever a river slowed down.
#[derive(Default)]
struct Emission {
    ticks: u32,
    births: f64,
}

/// What a frame does with a fluid: start again, and the ticks it steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub reset: bool,
    pub steps: u32,
}

/// The frame's plan for a fluid last stepped to `last` (`None`: new) at
/// `tick`: the ticks since, or one tick from its spawn (no preroll).
pub(crate) fn plan(last: Option<u64>, tick: u64) -> Plan {
    let steps = crate::fields::catch_up::catch_up(last, tick, 1);
    Plan {
        reset: steps.restart,
        steps: steps.count as u32,
    }
}

/// The header for this frame.
#[allow(clippy::too_many_arguments)]
fn header(
    f: &VisualFluid,
    g: &Grid,
    plan: Plan,
    emission: &mut Emission,
    tick_dt: f32,
    list: u32,
    draw: (f32, Vec3, f32),
    out: u32,
) -> Vec<u32> {
    let mut w = vec![0u32; h::LEN];
    let put = |w: &mut [u32], at: usize, v: f32| w[at] = v.to_bits();
    let put3 = |w: &mut [u32], at: usize, v: Vec3| {
        for k in 0..3 {
            w[at + k] = v[k].to_bits();
        }
    };
    let cell = g.cell;
    let unit = g.unit;
    w[h::N] = g.n;
    w[h::COUNT] = f.count.min(g.n);
    w[h::RESET] = u32::from(plan.reset);
    w[h::SEED] = f.seed;
    w[h::DIMS..h::DIMS + 3].copy_from_slice(&g.dims);
    put(&mut w, h::H, cell);
    put3(&mut w, h::ORIGIN, g.origin);
    put3(&mut w, h::GRAVITY, f.gravity / cell * unit * unit);
    put(&mut w, h::STIFFNESS, 3.0 * f.stiffness.max(0.0));
    put(&mut w, h::VISCOSITY, 0.1 * f.viscosity.max(0.0));
    put(&mut w, h::REST_DENSITY, g.rest_density.max(0.5));
    // Keep low velocities, with headroom for pressure in each contribution.
    // The grid's two-word sums carry instead of wrapping at i32::MAX.
    put(&mut w, h::FIXED, 65536.0);
    put3(&mut w, h::CONTAINER_MIN, Vec3::splat(3.0));
    put3(
        &mut w,
        h::CONTAINER_MAX,
        Vec3::splat(3.0) + g.container / cell,
    );
    w[h::SOLID] = g.words(f.lip.is_some()).1;
    put3(&mut w, h::SPAWN_AT, g.spawn_at);
    put3(&mut w, h::SPAWN_STEP, g.spawn_step);
    w[h::LATTICE] = g.lattice[0];
    w[h::LATTICE + 1] = g.lattice[1];
    put3(&mut w, h::EMIT_AT, f.emit_at);
    put(&mut w, h::EMIT_RADIUS, f.emit_radius.max(0.0));
    let v = if f.emit_velocity.is_finite() {
        f.emit_velocity
    } else {
        Vec3::ZERO
    };
    put3(&mut w, h::EMIT_V, v * unit / cell);
    put(&mut w, h::DROP_RADIUS, DROP_RADIUS);
    if let Some((lo, hi)) = f.sink {
        put3(&mut w, h::SINK_MIN, lo);
        put3(&mut w, h::SINK_MAX, hi);
        w[h::SINKING] = u32::from(lo.cmplt(hi).all());
    }
    w[h::COLLIDER_LIST] = list;
    put(&mut w, h::RADIUS, cell * 0.3);
    put(&mut w, h::DRAW_RADIUS, draw.0);
    put3(&mut w, h::COLOR, draw.1);
    put(&mut w, h::DENSITY_K, draw.2);
    w[h::OUT] = out;
    // Foam fades with a time constant of 0.8 s.
    let step = tick_dt / g.substeps.max(1) as f32;
    put(&mut w, h::FOAM_KEEP, (-step / 0.8).exp());
    put(&mut w, h::METRE_SPEED, unit / cell);
    w[h::SUBSTEPS] = g.substeps;
    put(&mut w, h::ACCEL_SCALE, unit * unit / cell);
    // A particle's water once the air has broken it into drops: their
    // optical cross-section, 3 V / (2 r) for a volume V in drops of radius r
    // (geometric optics: twice their area).
    put(
        &mut w,
        h::WHITE,
        1.5 * cell.powi(3) / g.rest_density.max(0.5) / DROP_RADIUS,
    );
    w[h::INSTANCE] = crate::fluid3d::INSTANCE_VEC4S;
    w[h::OPEN] = u32::from(f.open);
    if plan.reset {
        *emission = Emission::default();
    }
    w[h::CLOCK] = emission.ticks;
    emission.ticks = emission.ticks.wrapping_add(plan.steps);
    if let Some(lip) = &f.lip {
        w[h::LIP] = 1;
        put(&mut w, h::CLOCK + 1, lip.mist.max(0.0));
        put3(&mut w, h::LIP_ACROSS, lip.across.normalize_or(Vec3::X));
        put(&mut w, h::LIP_HALF, lip.half_width.max(0.0));
        put(&mut w, h::LIP_BRINK, lip.brink.max(0.0));
        for (k, [fraction, depth, rise]) in lip.threads.iter().enumerate() {
            put3(
                &mut w,
                h::LIP_TABLE + 3 * k,
                Vec3::new(*fraction, depth.max(0.0), *rise),
            );
        }
    }
    // The alive counts: before the frame's first tick, then after each.
    let rate = if f.emit_rate.is_finite() {
        f.emit_rate.clamp(0.0, MAX_PARTICLES as f32)
    } else {
        0.0
    };
    let mut total = emission.births as u64;
    let allocated = |n: u64| n.saturating_add(u64::from(f.count)).min(u64::from(g.n)) as u32;
    w[h::ALIVE] = allocated(total);
    w[h::QUOTAS] = h::QUOTA_TABLE as u32;
    for k in 0..plan.steps as usize {
        emission.births += f64::from(rate) * f64::from(tick_dt);
        let next = emission.births as u64;
        w[h::ALIVE + k + 1] = allocated(next);
        let added = w[h::ALIVE + k + 1] - w[h::ALIVE + k];
        w[h::QUOTA_TABLE + k] = (next - total - u64::from(added)).min(u64::from(g.n)) as u32;
        total = next;
    }
    w
}

#[test]
fn interrupted_flow_keeps_live_slots_and_fractional_births() {
    let mut emission = Emission::default();
    for (rate, expected) in [(6., [0, 1]), (0., [1, 1]), (2., [1, 2])] {
        let f = VisualFluid {
            count: 0,
            max_count: 8,
            emit_rate: rate,
            ..Default::default()
        };
        let words = header(
            &f,
            &Grid::of(&f, 0.25),
            Plan {
                reset: false,
                steps: 1,
            },
            &mut emission,
            0.25,
            u32::MAX,
            (0.1, Vec3::ONE, 1.0),
            0,
        );
        assert_eq!(&words[h::ALIVE..][..2], &expected);
    }
}

#[test]
fn a_full_pool_keeps_recycling_across_the_four_billionth_birth() {
    let f = VisualFluid {
        count: 0,
        max_count: 128,
        emit_rate: 4096.0,
        ..Default::default()
    };
    let dt = 1.0 / 64.0;
    let grid = Grid::of(&f, dt);
    let words = header(
        &f,
        &grid,
        Plan {
            reset: false,
            steps: 3,
        },
        &mut Emission {
            ticks: (1 << 26) - 2,
            births: 4294967168.0,
        },
        dt,
        u32::MAX,
        (0.1, Vec3::ONE, 1.0),
        0,
    );
    assert_eq!(&words[h::ALIVE..][..4], &[128; 4]);
    assert_eq!(&words[h::QUOTA_TABLE..][..3], &[64; 3]);
}

#[test]
fn sparse_births_do_not_double_count_the_last_free_slot() {
    let f = VisualFluid {
        count: 0,
        max_count: 1,
        emit_rate: 2.0,
        ..Default::default()
    };
    let dt = 0.25;
    let words = header(
        &f,
        &Grid::of(&f, dt),
        plan(Some(1), 4),
        &mut Emission {
            ticks: 1,
            births: 0.5,
        },
        dt,
        u32::MAX,
        (0.1, Vec3::ONE, 1.0),
        0,
    );
    assert_eq!(&words[h::ALIVE..][..4], &[0, 1, 1, 1]);
    assert_eq!(&words[h::QUOTA_TABLE..][..3], &[0, 0, 1]);
}

#[test]
fn secondary_storage_preserves_the_foam_vertex_contract() {
    let module = naga::front::wgsl::parse_str(&source()).unwrap();
    let layout = |name: &str| {
        let ty = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap()
            .1;
        let naga::TypeInner::Struct { members, span } = &ty.inner else {
            panic!("{name} must be a struct");
        };
        (members, u64::from(*span))
    };
    for (ty, first, vertex) in [
        ("Particle", "contact", CONTACT_LAYOUT),
        ("WaterEntry", "hit", ENTRY_LAYOUT),
    ] {
        let (members, stride) = layout(ty);
        assert_eq!(stride, vertex.array_stride);
        for (name, attribute) in [first, "incoming"].into_iter().zip(vertex.attributes) {
            let field = members
                .iter()
                .find(|m| m.name.as_deref() == Some(name))
                .unwrap();
            assert_eq!(u64::from(field.offset), attribute.offset);
        }
    }
    let (cursor, _) = layout("Cursor");
    assert_eq!(cursor[2].offset, 8);
    assert_eq!(u64::from(cursor[3].offset), ENTRY_OFFSET);
    assert_eq!(layout("Secondary").1, SECONDARY_STRIDE);
}

#[test]
fn recycled_slots_fit_a_catch_up_until_the_memory_cap() {
    assert_eq!(entry_capacity(1), crate::fields::MAX_CATCH_UP as u32);
    assert_eq!(entry_capacity(MAX_PARTICLES), MAX_PARTICLES);
    assert_eq!(
        u64::from(entry_capacity(MAX_PARTICLES)) * ENTRY_LAYOUT.array_stride,
        8 << 20
    );
}

#[test]
fn secondary_pool_fits_the_reserved_instances() {
    assert_eq!(secondary_count(false, MAX_PARTICLES), 0);
    assert_eq!(secondary_count(true, 1), 1);
    assert_eq!(secondary_count(true, 5), 2);
    let max = secondary_count(true, MAX_PARTICLES);
    assert_eq!(SECONDARY_STRIDE * u64::from(max), 3 << 20);
}

// ---- GPU ----------------------------------------------------------------------

const ENTRIES: [&str; 14] = [
    "spawn",
    "clear_grid",
    "p2g_1",
    "p2g_2",
    "update_grid",
    "g2p",
    "secondary_step",
    "next_tick",
    "draw",
    "write_solids",
    "join_solids",
    "count_live",
    "rank_blocks",
    "order_live",
];

/// One fluid's buffers and clock.
struct Sim {
    dump_buffer: wgpu::Buffer,
    grid: Grid,
    shape: VisualFluid,
    head: wgpu::Buffer,
    particles: wgpu::Buffer,
    secondary: wgpu::Buffer,
    cells: wgpu::Buffer,
    cursor: wgpu::Buffer,
    group: crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, wgpu::Buffer, wgpu::Buffer)>,
    last: Option<u64>,
    emission: Emission,
    /// What the solid field was last written from: the colliders about the
    /// grid and where the grid lay.
    solids: Option<u64>,
}

impl Sim {
    fn bytes(&self) -> u64 {
        self.head.size()
            + self.particles.size()
            + self.secondary.size()
            + self.cells.size()
            + self.cursor.size()
    }
}

/// The frame's work for one fluid, after `prepare`.
struct Job {
    key: u64,
    plan: Plan,
    /// Its solids or its grid moved: the solid field is written again.
    solids: bool,
}

pub(crate) struct VisualFluids {
    layout: wgpu::BindGroupLayout,
    pipelines: Vec<Deferred<wgpu::ComputePipeline>>,
    colliders: crate::scene_colliders::ColliderBuffer,
    fields: wgpu::Buffer,
    sims: HashMap<u64, Sim>,
    jobs: Vec<Job>,
    origin: Vec3,
}

/// Whether two fluids spawn the same: a change starts it again.
fn same_spawn(a: &VisualFluid, b: &VisualFluid) -> bool {
    a.count == b.count
        && a.seed == b.seed
        && a.size == b.size
        && a.bounds == b.bounds
        && a.cell == b.cell
        && a.max_count == b.max_count
}

impl VisualFluids {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let entries: Vec<_> = (0..8)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage {
                        read_only: binding < 2 || binding == 6,
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visual fluid"),
            entries: &entries,
        });
        let module = Arc::new(std::sync::OnceLock::<wgpu::ShaderModule>::new());
        let pipelines = ENTRIES
            .iter()
            .map(|&entry| {
                let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
                Deferred::new(move || {
                    let module = module.get_or_init(|| {
                        crate::gpu::shader_module(
                            &device,
                            wgpu::ShaderModuleDescriptor {
                                label: Some("visual fluid"),
                                source: wgpu::ShaderSource::Wgsl(source().into()),
                            },
                        )
                    });
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some(entry),
                            layout: Some(&device.create_pipeline_layout(
                                &wgpu::PipelineLayoutDescriptor {
                                    label: Some("visual fluid"),
                                    bind_group_layouts: &[Some(&layout)],
                                    immediate_size: 0,
                                },
                            )),
                            module,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                })
            })
            .collect();
        VisualFluids {
            layout,
            pipelines,
            colliders: crate::scene_colliders::ColliderBuffer::new(
                device,
                "visual fluid colliders",
            ),
            fields: field_buffer(device, 64),
            sims: HashMap::new(),
            jobs: Vec::new(),
            origin: Vec3::ZERO,
        }
    }

    /// GPU memory its fluids hold.
    pub(crate) fn bytes(&self) -> u64 {
        self.sims.values().map(Sim::bytes).sum::<u64>()
            + self.colliders.buffer().size()
            + self.fields.size()
    }

    /// Plans the frame's fluids (`slots`: each with its draw and the first
    /// of its instances) at `tick`, writing their headers and binding them
    /// to the instance buffer `instances`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slots: &[crate::fluid3d::VisualSlot],
        colliders: &[SceneCollider],
        motion: &[crate::ColliderMotion],
        forces: &og_env::force::Forces,
        tick: u64,
        tick_rate: f32,
        origin: Vec3,
        instances: &wgpu::Buffer,
    ) {
        self.jobs.clear();
        let shift = self.origin - origin;
        self.origin = origin;
        for sim in self.sims.values_mut() {
            // Particles are in grid cells: moving the grid carries all of
            // them without touching their velocity, C, foam or lifetime.
            sim.grid.origin += shift;
            sim.grid.spawn_at += shift;
            sim.shape.centre += shift;
            sim.shape.emit_at += shift;
            sim.shape.sink = sim.shape.sink.map(|(lo, hi)| (lo + shift, hi + shift));
        }
        self.sims
            .retain(|key, _| slots.iter().any(|s| s.fluid.key == *key));
        if slots.is_empty() {
            return;
        }
        let tick_dt = if tick_rate > 0.0 {
            1.0 / tick_rate
        } else {
            1.0 / 60.0
        };
        let grids: Vec<Grid> = slots.iter().map(|s| Grid::of(&s.fluid, tick_dt)).collect();
        let mut plans = Vec::with_capacity(slots.len());
        let mut any_steps = false;
        for (slot, grid) in slots.iter().zip(grids) {
            let f = &slot.fluid;
            let sim = self
                .sims
                .entry(f.key)
                .or_insert_with(|| make(device, &grid, f));
            if sim.grid.n != grid.n
                || sim.grid.dims != grid.dims
                || sim.shape.lip.is_some() != f.lip.is_some()
            {
                *sim = make(device, &grid, f);
            }
            // Re-evaluating centre - padding after a large origin shift
            // can round differently from translating the cached corner.
            // Positions do not describe a grid's allocation or time scale.
            let mut previous = sim.grid.clone();
            previous.origin = grid.origin;
            previous.spawn_at = grid.spawn_at;
            let fresh =
                !same_spawn(&sim.shape, f) || sim.shape.centre != f.centre || previous != grid;
            let plan = plan(if fresh { None } else { sim.last }, tick);
            sim.last = Some(tick);
            sim.grid = grid;
            sim.shape = (**f).clone();
            any_steps |= plan.steps > 0;
            plans.push(plan);
        }
        // The scene's colliders, then each fluid's own solids: all of them
        // stand in the world, so a fluid meets its neighbour's too.
        let (lists, stamp) = if any_steps {
            let bounds: Vec<(Vec3, Vec3)> = slots
                .iter()
                .map(|slot| {
                    let g = &self.sims[&slot.fluid.key].grid;
                    let size = Vec3::from(g.dims.map(|d| d as f32)) * g.cell;
                    (g.origin, g.origin + size)
                })
                .collect();
            let solids = colliders
                .iter()
                .chain(slots.iter().flat_map(|slot| &slot.fluid.solids));
            self.colliders.write(device, queue, solids, motion, &bounds)
        } else {
            (vec![u32::MAX; slots.len()], 0)
        };
        if any_steps {
            let packed_fields = crate::particles_gpu::pack_fields(forces);
            let fbytes: &[u8] = bytemuck::cast_slice(&packed_fields);
            if fbytes.len() as u64 > self.fields.size() {
                self.fields = field_buffer(device, (fbytes.len() as u64).next_power_of_two());
            }
            crate::traffic::write_buffer(queue, &self.fields, 0, fbytes);
        }
        for ((slot, plan), list) in slots.iter().zip(plans).zip(lists) {
            let f = &slot.fluid;
            let sim = self.sims.get_mut(&f.key).expect("inserted above");
            let mut words = header(
                f,
                &sim.grid,
                plan,
                &mut sim.emission,
                tick_dt,
                list,
                (slot.radius, slot.color, slot.density),
                slot.first,
            );
            words[h::SHIFT..h::CLOCK].copy_from_slice(&shift.to_array().map(f32::to_bits));
            crate::traffic::write_buffer(queue, &sim.head, 0, bytemuck::cast_slice(&words));
            if plan.steps > 0 || shift != Vec3::ZERO {
                // Preserve count and payload across solves without a foam step.
                crate::traffic::write_buffer(queue, &sim.cursor, 0, &[0; 8]);
            }
            let key = (
                self.colliders.buffer().clone(),
                self.fields.clone(),
                instances.clone(),
            );
            let _ = sim.group.get_or_insert_with(key, || {
                let entries: Vec<_> = [
                    &sim.head,
                    self.colliders.buffer(),
                    &sim.particles,
                    &sim.cells,
                    &sim.cursor,
                    instances,
                    &self.fields,
                    &sim.secondary,
                ]
                .into_iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: b.as_entire_binding(),
                })
                .collect();
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("visual fluid"),
                    layout: &self.layout,
                    entries: &entries,
                })
            });
            // Every collider's bytes, the fluid's list of them and the grid
            // they are written to: one that moves is written every frame.
            let written = og_core::hash::hash_words(
                [stamp, u64::from(list), u64::from(f.open)]
                    .into_iter()
                    .chain(sim.grid.origin.to_array().map(|v| u64::from(v.to_bits())))
                    .chain([u64::from(sim.grid.cell.to_bits())]),
            );
            let solids = plan.steps > 0 && sim.solids != Some(written);
            if solids {
                sim.solids = Some(written);
            }
            self.jobs.push(Job {
                key: f.key,
                plan,
                solids,
            });
        }
    }

    /// Records the frame's ticks of every fluid, then writes its instances.
    pub(crate) fn encode(&self, encoder: &mut crate::Encoder) {
        if self.jobs.is_empty() {
            return;
        }
        for job in &self.jobs {
            if job.plan.reset {
                let sim = &self.sims[&job.key];
                encoder.clear_buffer(&sim.cursor, 0, None);
                if sim.shape.lip.is_some() {
                    encoder.clear_buffer(&sim.cells, u64::from(sim.grid.cells()) * 32, Some(4));
                }
            }
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("visual fluid"),
            timestamp_writes: None,
        });
        let groups = |n: u32| n.div_ceil(64);
        for job in &self.jobs {
            let sim = &self.sims[&job.key];
            let g = &sim.grid;
            let Some(group) = sim.group.get() else {
                continue;
            };
            let (particles, cells) = (groups(g.n), groups(g.cells()));
            let secondary = groups(secondary_count(sim.shape.lip.is_some(), g.n));
            pass.set_bind_group(0, group, &[]);
            let mut run = |entry: usize, count: u32| {
                pass.set_pipeline(self.pipelines[entry].wait());
                pass.dispatch_workgroups(count, 1, 1);
            };
            if job.solids {
                run(9, cells);
                run(10, cells);
            }
            for _ in 0..job.plan.steps {
                run(0, particles);
                if std::env::var("OG_DIAG_VF").as_deref() != Ok("base") {
                run(11, particles);
                run(12, 1);
                run(13, particles);
                }
                for _ in 0..g.substeps {
                    run(1, cells);
                    run(2, particles);
                    run(3, particles);
                    run(4, cells);
                    run(5, particles);
                }
                if secondary > 0 {
                    run(6, secondary);
                }
                run(7, 1);
            }
            run(8, particles);
        }
        drop(pass);
        let Ok(dir) = std::env::var("OG_FLUID_DUMP") else { return };
        let every: u32 = std::env::var("OG_FLUID_DUMP_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
        for job in &self.jobs {
            let sim = &self.sims[&job.key];
            let clock = sim.emission.ticks;
            if sim.shape.lip.is_none() || job.plan.steps == 0 || clock % every != 0 {
                continue;
            }
            let parts = [&sim.head, &sim.particles, &sim.secondary];
            let sizes = parts.map(|b| b.size());
            let read = sim.dump_buffer.clone();
            let mut at = 0;
            for (b, size) in parts.into_iter().zip(sizes) {
                encoder.copy_buffer_to_buffer(b, 0, &read, at, size);
                at += size;
            }
            let mapped = read.clone();
            let file = format!("{dir}/{:016x}-{clock:05}.bin", job.key);
            encoder.map_buffer_on_submit(&read, wgpu::MapMode::Read, .., move |result| {
                if result.is_ok() && let Ok(data) = mapped.slice(..).get_mapped_range() {
                    let mut out: Vec<u8> = sizes.iter().flat_map(|s| ((s / 4) as u32).to_le_bytes()).collect();
                    out.extend_from_slice(&data);
                    std::fs::write(&file, out).expect("fluid dump");
                    drop(data);
                    mapped.unmap();
                }
            });
        }
    }
}

impl FluidWater for VisualFluids {
    fn entries(&self) -> impl Iterator<Item = (&wgpu::Buffer, u32)> {
        self.jobs.iter().filter_map(|job| {
            let sim = &self.sims[&job.key];
            sim.shape.lip.as_ref()?;
            Some((&sim.cursor, entry_capacity(sim.grid.n)))
        })
    }

    fn contacts(&self, key: u64) -> Option<(&wgpu::Buffer, u32)> {
        let sim = self.sims.get(&key)?;
        sim.shape.lip.as_ref()?;
        Some((&sim.particles, sim.grid.n))
    }
}

fn field_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("visual fluid force fields"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

fn make(device: &wgpu::Device, grid: &Grid, f: &VisualFluid) -> Sim {
    let buffer = |label, size: u64| {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        )
    };
    Sim {
        grid: grid.clone(),
        shape: f.clone(),
        head: buffer("visual fluid header", h::LEN as u64 * 4),
        particles: crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("visual fluid particles"),
                size: u64::from(grid.n) * CONTACT_LAYOUT.array_stride,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        ),
        cells: buffer("visual fluid grid", grid.words(f.lip.is_some()).0 * 4),
        secondary: buffer(
            "visual fluid secondary particles",
            u64::from(secondary_count(f.lip.is_some(), grid.n).max(1)) * SECONDARY_STRIDE,
        ),
        cursor: crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("visual fluid cursor and water entries"),
                size: ENTRY_OFFSET
                    + u64::from(if f.lip.is_some() {
                        entry_capacity(grid.n)
                    } else {
                        1
                    }) * ENTRY_LAYOUT.array_stride,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::VERTEX,
                mapped_at_creation: false,
            },
        ),
        dump_buffer: crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("fluid dump"),
                size: h::LEN as u64 * 4
                    + u64::from(grid.n) * CONTACT_LAYOUT.array_stride
                    + u64::from(secondary_count(f.lip.is_some(), grid.n).max(1)) * SECONDARY_STRIDE,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        ),
        group: Default::default(),
        last: None,
        emission: Emission::default(),
        solids: None,
    }
}

/// The parcels of `fluid` after `ticks` on the GPU, among each tick's
/// colliders and their motion.
#[cfg(all(test, not(target_arch = "wasm32")))]
fn parcels_after(
    fluid: VisualFluid,
    ticks: u64,
    origin: impl Fn(u64) -> Vec3,
    solids: impl Fn(u64) -> (Vec<SceneCollider>, Vec<crate::ColliderMotion>),
) -> Vec<[f32; 16]> {
    use wgpu::BufferUsages as U;
    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let (device, queue) = (renderer.device(), renderer.queue());
    let mut slot = crate::fluid3d::VisualSlot {
        fluid: Arc::new(fluid.clone()),
        first: 0,
        radius: 0.03,
        color: Vec3::ONE,
        density: 1.0,
    };
    let bytes = u64::from(slot.fluid.max_count) * u64::from(crate::fluid3d::INSTANCE_VEC4S) * 16;
    let buffer = |usage| {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("visual fluid test"),
                size: bytes,
                usage,
                mapped_at_creation: false,
            },
        )
    };
    let instances = buffer(U::STORAGE | U::COPY_SRC);
    let read = buffer(U::MAP_READ | U::COPY_DST);
    let mut solver = VisualFluids::new(device);
    for tick in 0..=ticks {
        let (colliders, motion) = solids(tick);
        slot.fluid = Arc::new(VisualFluid {
            centre: fluid.centre - origin(tick),
            ..fluid.clone()
        });
        solver.prepare(
            device,
            queue,
            std::slice::from_ref(&slot),
            &colliders,
            &motion,
            &Default::default(),
            tick,
            60.0,
            origin(tick),
            &instances,
        );
        let mut enc = crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
        solver.encode(&mut enc);
        if tick == ticks {
            enc.copy_buffer_to_buffer(&instances, 0, &read, 0, bytes);
        }
        queue.submit([enc.finish()]);
    }
    let slice = read.slice(..);
    crate::traffic::map_async(&slice, wgpu::MapMode::Read, |result| result.unwrap());
    renderer.wait_idle().unwrap();
    let view = slice.get_mapped_range().unwrap();
    let parcels = bytemuck::cast_slice::<_, [f32; 16]>(&view);
    parcels.iter().filter(|p| p[3] > 0.0).copied().collect()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn a_moving_collider_carries_the_water_it_meets() {
    // A trough 4 m long with its floor at 0, the water dropped into it
    // settling half a metre deep, and a wall across it pushed along it at
    // 2 m/s for two thirds of a second.
    let fluid = VisualFluid {
        key: 1,
        count: 24_000,
        centre: Vec3::new(0.0, 1.0, 0.0),
        size: Vec3::new(4.0, 0.5, 1.0),
        bounds: Vec3::new(4.0, 2.0, 1.0),
        cell: 0.05,
        max_count: 24_000,
        ..Default::default()
    };
    let (settle, push, speed) = (150u64, 40u64, 2.0);
    let centre = |tick: u64| Vec3::X * (-1.6 + tick.saturating_sub(settle) as f32 * speed / 60.0);
    let face = centre(settle + push).x + 0.1;
    let slack = 0.5 * fluid.cell;
    let parcels = parcels_after(
        fluid,
        settle + push,
        |_| Vec3::ZERO,
        |tick| {
            let wall = SceneCollider::Box {
                transform: glam::Mat4::from_translation(centre(tick)),
                half_extents: Vec3::new(0.1, 2.0, 1.0),
            };
            let motion = crate::ColliderMotion {
                collider: 0,
                about: centre(tick),
                linear: Vec3::X * speed,
                angular: Vec3::ZERO,
            };
            (
                vec![wall],
                Vec::from(&[motion][..usize::from(tick > settle)]),
            )
        },
    );
    // The trough's own walls and the wall pushed along it are one field of
    // solids: no water is left outside the trough or inside the wall.
    let (mut low, mut high, mut inside) = (Vec3::MAX, Vec3::MIN, 0);
    for p in &parcels {
        let at = Vec3::new(p[0], p[1], p[2]);
        (low, high) = (low.min(at), high.max(at));
        inside += u32::from(at.x > face - 0.2 + slack && at.x < face - slack);
    }
    eprintln!("water from {low} to {high}, {inside} parcels inside the wall");
    assert!(low.x > -2.0 - slack && high.x < 2.0 + slack, "{low} {high}");
    assert!(
        low.y > -slack && low.z > -0.5 - slack && high.z < 0.5 + slack,
        "{low} {high}"
    );
    assert_eq!(inside, 0);
    // The water under the bore, within two cells of the wall's face.
    let ahead: Vec<f32> = parcels
        .iter()
        .filter(|p| p[0] > face && p[0] < face + 0.1 && p[1] < 0.3)
        .map(|p| p[12])
        .collect();
    assert!(ahead.len() > 100, "{} parcels ahead", ahead.len());
    let mean = ahead.iter().sum::<f32>() / ahead.len() as f32;
    eprintln!("{} parcels ahead of the wall at {mean} m/s", ahead.len());
    // Pushed out of the wall but not carried by it, the same water makes
    // 0.9 m/s: it is moved a tick late, by the pressure of being squeezed.
    assert!((0.6 * speed..1.2 * speed).contains(&mean), "{mean} m/s");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn water_does_not_pass_where_solids_meet() {
    // A column of water 0.9 m high let go against a wall standing on a
    // floor, the container's own side closing the corner. The nearest way
    // out of the wall's foot is down into the floor and the nearest out of
    // the floor is up into the wall: taken one solid at a time, the seam
    // lets water into the wall's foot within a third of a second, and
    // through it soon after.
    let fluid = VisualFluid {
        key: 1,
        count: 60_000,
        centre: Vec3::new(-1.0, 0.45, 0.0),
        size: Vec3::new(1.0, 0.9, 2.0),
        bounds: Vec3::new(5.0, 3.0, 2.0),
        cell: 0.05,
        max_count: 60_000,
        ..Default::default()
    };
    let slack = 0.5 * fluid.cell;
    let parcels = parcels_after(
        fluid,
        20,
        |_| Vec3::ZERO,
        |_| {
            let floor = SceneCollider::Plane {
                normal: Vec3::Y,
                offset: 0.0,
            };
            let wall = SceneCollider::Box {
                transform: glam::Mat4::from_translation(Vec3::new(-1.56, 0.45, 0.0)),
                half_extents: Vec3::new(0.06, 0.45, 1.12),
            };
            (vec![floor, wall], Vec::new())
        },
    );
    let past = parcels.iter().filter(|p| p[0] < -1.5 - slack).count();
    let under = parcels.iter().filter(|p| p[1] < -slack).count();
    assert_eq!((past, under), (0, 0), "of {} parcels", parcels.len());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn solids_hold_water_wherever_the_frame_stands() {
    // A column of water on a floor against a wall. The frame first moves half a metre
    // and the wall with it (a ship's own, whose colliders stay the same
    // bytes): the water runs after it. Then the frame leaves for a
    // kilometre off and the wall stays: the water stays behind it.
    let fluid = VisualFluid {
        key: 1,
        count: 60_000,
        centre: Vec3::new(-1.0, 0.45, 0.0),
        size: Vec3::new(1.0, 0.9, 2.0),
        bounds: Vec3::new(5.0, 3.0, 2.0),
        cell: 0.05,
        max_count: 60_000,
        ..Default::default()
    };
    let slack = 0.5 * fluid.cell;
    let (with_wall, alone, end) = (10, 52, 62);
    let origin = |tick: u64| match tick {
        t if t < with_wall => Vec3::ZERO,
        t if t < alone => Vec3::X * -0.5,
        _ => Vec3::new(1023.5, 0.0, 512.0),
    };
    let parcels = parcels_after(fluid, end, origin, |tick| {
        let floor = SceneCollider::Plane {
            normal: Vec3::Y,
            offset: 0.0,
        };
        let centre = Vec3::new(if tick < with_wall { -1.56 } else { -2.06 }, 1.5, 0.0);
        let wall = SceneCollider::Box {
            transform: glam::Mat4::from_translation(centre - origin(tick)),
            half_extents: Vec3::new(0.06, 1.5, 1.12),
        };
        (vec![floor, wall], Vec::new())
    });
    let x: Vec<f32> = parcels.iter().map(|p| p[0] + origin(end).x).collect();
    let past = x.iter().filter(|x| **x < -2.0 - slack).count();
    let followed = x.iter().filter(|x| **x < -1.6).count();
    eprintln!(
        "{past} past the wall, {followed} followed it, of {}",
        x.len()
    );
    assert_eq!(past, 0);
    assert!(followed > x.len() / 20, "{followed} of {}", x.len());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn a_solid_thinner_than_a_cell_holds_water() {
    // A block of water let fall a quarter of a metre onto a shelf across the
    // whole tank: halfway between two nodes and on one, level and tilted,
    // from a cell thick to a twenty-fifth of one.
    for (thick, rise, tilt) in [
        (0.05, 0.0, 0.0),
        (0.02, 0.0, 0.0),
        (0.02, 0.025, 0.0),
        (0.02, 0.01, 0.3),
        (0.002, 0.0, 0.0),
        (0.002, 0.01, 0.3),
    ] {
        let fluid = VisualFluid {
            key: 1,
            count: 20_000,
            centre: Vec3::new(0.0, 0.65, 0.0),
            size: Vec3::new(0.9, 0.3, 0.9),
            bounds: Vec3::new(1.0, 2.0, 1.0),
            cell: 0.05,
            max_count: 20_000,
            ..Default::default()
        };
        let turn = glam::Mat4::from_rotation_z(tilt);
        let shelf = Vec3::Y * rise;
        let parcels = parcels_after(
            fluid,
            90,
            |_| Vec3::ZERO,
            |_| {
                let shelf = SceneCollider::Box {
                    transform: glam::Mat4::from_translation(shelf) * turn,
                    half_extents: Vec3::new(1.0, 0.5 * thick, 1.0),
                };
                (vec![shelf], Vec::new())
            },
        );
        let up = turn.transform_vector3(Vec3::Y);
        let above = |p: &[f32; 16]| up.dot(Vec3::new(p[0], p[1], p[2]) - shelf);
        let under = parcels.iter().filter(|p| above(p) < 0.0).count();
        assert_eq!(under, 0, "{thick} m thick at {tilt}, of {}", parcels.len());
    }
}

/// How many of `parcels` more than three `cell`s under the top of their own
/// column are white, of how many there are.
#[cfg(all(test, not(target_arch = "wasm32")))]
fn white_below(parcels: &[[f32; 16]], cell: f32) -> (usize, usize) {
    let column = |p: &[f32; 16]| ((p[0] / cell).floor() as i32, (p[2] / cell).floor() as i32);
    let mut top = std::collections::HashMap::new();
    for p in parcels {
        let y = top.entry(column(p)).or_insert(p[1]);
        *y = p[1].max(*y);
    }
    let under = parcels
        .iter()
        .filter(|p| top[&column(p)] - p[1] > 3.0 * cell);
    let white = under.clone().filter(|p| p[8] > 0.5).count();
    (white, under.count())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn water_turns_white_where_it_meets_the_air_and_not_over_its_bed() {
    let still = VisualFluid {
        key: 1,
        count: 24_000,
        size: Vec3::new(6.0, 1.0, 1.0),
        bounds: Vec3::new(6.0, 4.0, 1.0),
        cell: 0.1,
        max_count: 24_000,
        ..Default::default()
    };
    // Rocked by a wall over a bed that slopes across the grid.
    let bed = SceneCollider::Plane {
        normal: Vec3::new(-0.1, 1.0, 0.0).normalize(),
        offset: -0.5,
    };
    let rocked = parcels_after(
        still.clone(),
        240,
        |_| Vec3::ZERO,
        |tick| {
            let phase = tick as f32 / 60.0 * std::f32::consts::PI;
            let wall = Vec3::X * (-3.3 - 0.2 * phase.cos());
            let wall = SceneCollider::Box {
                transform: glam::Mat4::from_translation(wall),
                half_extents: Vec3::new(0.5, 4.0, 1.0),
            };
            let motion = crate::ColliderMotion {
                collider: 0,
                about: Vec3::ZERO,
                linear: Vec3::X * (0.2 * std::f32::consts::PI * phase.sin()),
                angular: Vec3::ZERO,
            };
            (vec![wall, bed.clone()], vec![motion])
        },
    );
    let (white, under) = white_below(&rocked, 0.1);
    assert!(under > 5_000, "{under}");
    assert!(white * 200 < under, "{white} of {under} white in the body");
    // Let fall two metres onto the floor.
    let fallen = parcels_after(
        VisualFluid {
            count: 4_000,
            max_count: 4_000,
            centre: Vec3::new(0.0, 0.5, 0.0),
            size: Vec3::new(1.0, 1.0, 1.0),
            bounds: Vec3::new(6.0, 5.0, 1.0),
            ..still
        },
        65,
        |_| Vec3::ZERO,
        |_| (Vec::new(), Vec::new()),
    );
    let white = fallen.iter().filter(|p| p[8] > 0.5).count();
    assert!(white * 20 > fallen.len(), "{white} of {}", fallen.len());
}
