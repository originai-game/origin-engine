//! Fluids as others describe and read them, apart from the systems that
//! simulate and draw them: what a fluid to draw is ([`Fluid3d`]), what one
//! the renderer simulates is ([`VisualFluid`]) and the grid it takes
//! ([`Grid`]), and what its water did this frame, as the water it falls
//! into reads it on the GPU ([`FluidWater`]).

use crate::SceneCollider;
use glam::Vec3;
use std::sync::Arc;

/// A 3D particle fluid to draw. `systems/fluids/fluid3d.rs` draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Fluid3d {
    /// The particles' world positions.
    pub particles: Arc<[Vec3]>,
    /// Each particle's linear colour (`None`, or a different length:
    /// `color` for all).
    pub colors: Option<Arc<[Vec3]>>,
    /// Linear colour of the body.
    pub color: Vec3,
    /// The share of the light the body takes that it scatters back, linear
    /// rgb (`None`: `color`, a fluid milky with what it carries). Clear
    /// water absorbs nearly all of it.
    pub scattered: Option<Vec3>,
    /// How much of the light passing through one metre it takes (0: clear,
    /// towards 1: opaque).
    pub opacity: f32,
    /// The radius each particle is drawn with (m).
    pub radius: f32,
    /// The volume each particle stands for (m³): with `opacity` it gives
    /// the optical depth of a column of fluid.
    pub volume: f32,
    /// How much it reflects (scales the Fresnel term).
    pub reflectivity: f32,
    /// How far refraction shifts what is seen through it.
    pub refraction: f32,
    /// How much the surface is smoothed (times the drawn radius; 0: the
    /// spheres).
    pub smoothing: f32,
    /// Simulated by the renderer (og.Fluid3D's SIMULATION_VISUAL):
    /// `particles` is then empty and the GPU's are drawn.
    pub visual: Option<Arc<crate::VisualFluid>>,
}

impl Default for Fluid3d {
    fn default() -> Self {
        Fluid3d {
            particles: Arc::from(Vec::new()),
            colors: None,
            color: Vec3::new(0.2, 0.55, 0.9),
            scattered: None,
            opacity: 0.6,
            radius: 0.12,
            volume: 0.001,
            reflectivity: 1.0,
            refraction: 1.0,
            smoothing: 1.0,
            visual: None,
        }
    }
}

/// The most particles a visual fluid has.
pub const MAX_PARTICLES: u32 = 262_144;

/// A fluid the renderer simulates (og.Fluid3D's SIMULATION_VISUAL), in
/// the world this frame. Lengths in metres, rates per second.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualFluid {
    /// Which fluid it is across frames (the entity).
    pub key: u64,
    /// Particles spawned in the box `centre` ± `size / 2`.
    pub count: u32,
    pub centre: Vec3,
    pub size: Vec3,
    /// The container around `centre` (0 on an axis: three times `size`).
    pub bounds: Vec3,
    /// The grid's cell, about the particles' interaction radius.
    pub cell: f32,
    /// The pool: the most particles alive (`count` and the emitter's).
    pub max_count: u32,
    /// Multipliers of the solver's pressure and viscosity (1: water).
    pub stiffness: f32,
    pub viscosity: f32,
    pub gravity: Vec3,
    /// Steps per tick, at least (more when gravity needs them).
    pub substeps: u32,
    pub seed: u32,
    /// The emitter: particles a second, where, how spread and how fast.
    pub emit_rate: f32,
    pub emit_at: Vec3,
    pub emit_radius: f32,
    pub emit_velocity: Vec3,
    /// The sink box (min, max): particles entering it go back to the
    /// emitter, or out without one.
    pub sink: Option<(Vec3, Vec3)>,
    /// The emitter as a lip water runs over (a river's fall) in place of a
    /// nozzle: `emit_at` its middle, `emit_velocity` the mid-stream's.
    pub lip: Option<FluidLip>,
    /// Without walls: a particle that leaves the container goes back to the
    /// emitter, as one in the sink does.
    pub open: bool,
    /// Solids of its own, in the world with the scene's colliders: the
    /// channel a fall's pool lies in.
    pub solids: Vec<SceneCollider>,
}

/// Equal-width strips across the lip. The GPU binary search requires a power of two.
pub const LIP_THREADS: usize = 64;
const _: () = assert!(LIP_THREADS.is_power_of_two());

/// A lip water runs over ([`VisualFluid::lip`]): a line across the flow,
/// its water in threads of unequal depth.
#[derive(Clone, Debug, PartialEq)]
pub struct FluidLip {
    /// Receiving lattice in bank, vertical and downstream order.
    pub pool: [u32; 3],
    /// The amount of the spray suspended as mist.
    pub mist: f32,
    /// Along the lip (unit), and half its length (m).
    pub across: Vec3,
    pub half_width: f32,
    /// The water's depth at the brink mid-stream (m).
    pub brink: f32,
    /// Of each strip the cumulative discharge fraction at its left edge,
    /// its depth over the mid-stream's, and how far over the emitter its
    /// middle leaves (m). The final entry is the right bank.
    pub threads: [[f32; 3]; LIP_THREADS + 1],
}

impl Default for VisualFluid {
    fn default() -> Self {
        VisualFluid {
            key: 0,
            count: 2000,
            centre: Vec3::ZERO,
            size: Vec3::new(2.0, 1.0, 2.0),
            bounds: Vec3::ZERO,
            cell: 0.2,
            max_count: 8192,
            stiffness: 1.0,
            viscosity: 1.0,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            substeps: 2,
            seed: 0,
            emit_rate: 0.0,
            emit_at: Vec3::ZERO,
            emit_radius: 0.1,
            emit_velocity: Vec3::ZERO,
            sink: None,
            lip: None,
            open: false,
            solids: Vec::new(),
        }
    }
}

/// The most grid cells (each 32 bytes); a larger container takes larger cells.
const MAX_CELLS: f32 = 2_097_152.0;
/// Particles a cell holds at rest, at most and at least: the cell size is
/// kept between them (fewer and the grid is too fine for them to meet;
/// more and the grid loses the fluid's spatial detail).
const PER_CELL: (f32, f32) = (2.0, 8.0);
/// Upstream's gravity, cells per time unit², the largest it is stable at.
const MAX_GRAVITY: f32 = 0.3;
/// The fastest a particle moves, cells per time unit (`MAX_SPEED` in the
/// shader, which clamps there).
const MAX_SPEED: f32 = 3.0;
/// Upstream's step, in its time unit.
const STEP: f32 = 0.2;

/// Where a fluid's grid lies and how its time runs: everything the header
/// carries that does not change from frame to frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grid {
    /// Cells on each axis (three of padding each side).
    pub dims: [u32; 3],
    /// Metres a cell.
    pub cell: f32,
    /// Cell (0, 0, 0)'s corner in the world.
    pub origin: Vec3,
    /// The container's size (m), three cells in from that corner.
    pub container: Vec3,
    /// Steps a tick.
    pub substeps: u32,
    /// Seconds of upstream's time unit.
    pub unit: f32,
    /// The particles in the pool.
    pub n: u32,
    /// The spawn lattice: its first point, spacing, columns and depth.
    pub spawn_at: Vec3,
    pub spawn_step: Vec3,
    pub lattice: [u32; 2],
    /// Particles a cell at rest.
    pub rest_density: f32,
}

impl Grid {
    /// What a tick of it asks of the device, in passes over a particle or a
    /// cell.
    pub(crate) fn work(&self) -> f32 {
        let cells = self.dims.map(|d| d as f32).iter().product::<f32>();
        self.substeps as f32 * (4.0 * self.n as f32 + 2.0 * cells)
    }

    pub(crate) fn of(f: &VisualFluid, tick_dt: f32) -> Grid {
        let size = f.size.max(Vec3::splat(0.01));
        let container = Vec3::select(f.bounds.cmpgt(Vec3::ZERO), f.bounds, size * 3.0);
        let count = f.count.min(MAX_PARTICLES);
        let box_volume = size.x * size.y * size.z;
        let mut cell = f.cell.max(0.01);
        if count > 0 && f.lip.is_none() {
            let at = |per_cell: f32| (per_cell * box_volume / count as f32).cbrt();
            cell = cell.clamp(at(PER_CELL.0), at(PER_CELL.1));
        }
        let cells = |c: f32| (container / c).ceil() + Vec3::splat(6.0);
        let total = |c: f32| {
            let d = cells(c);
            d.x * d.y * d.z
        };
        // The padding makes the count no pure cube of the cell: grow it
        // until the grid fits.
        while total(cell) > MAX_CELLS {
            cell *= (total(cell) / MAX_CELLS).cbrt().max(1.01);
        }
        let d = cells(cell);
        let dims = [d.x as u32, d.y as u32, d.z as u32];
        let origin = f.centre - container * 0.5 - Vec3::splat(3.0 * cell);
        // Enough steps that gravity stays within upstream's stable range.
        let g = f.gravity.length() / cell;
        let mut substeps = f.substeps.clamp(1, 16);
        let unit = |s: u32| tick_dt / s as f32 / STEP;
        // And enough that the fastest the fluid can fall (from its emitter
        // or the top of its block to the bottom of the block, plus the
        // emitter's speed) stays under the shader's clamp, which would
        // otherwise hold falling water at a terminal speed and keep a pour
        // from thinning as it speeds up.
        let fastest = fastest_fall(f, size) * 1.1 / cell;
        // Limit dynamic pressure at impact to the Tait pressure at 20%
        // compression. Otherwise a dense first front rebounds off the bed.
        let limit = if f.lip.is_some() {
            (2.0 * 3.0 * f.stiffness * (1.2f32.powi(5) - 1.0) / 4.0)
                .sqrt()
                .min(MAX_SPEED)
        } else {
            MAX_SPEED
        };
        while substeps < 16
            && (g * unit(substeps).powi(2) > MAX_GRAVITY || fastest * unit(substeps) > limit)
        {
            substeps += 1;
        }
        let (lattice, spawn_step, rest_density) = if let Some(lip) = &f.lip {
            (
                [lip.pool[0], lip.pool[2]],
                Vec3::splat(cell / 4.0f32.cbrt()),
                4.0,
            )
        } else if count > 0 {
            let spacing = (box_volume / count as f32).cbrt();
            let cols = ((size.x / spacing).round() as u32).max(1);
            let deep = ((size.z / spacing).round() as u32).max(1);
            let rows = count.div_ceil(cols * deep).max(1);
            let step = Vec3::new(
                size.x / cols as f32,
                size.y / rows as f32,
                size.z / deep as f32,
            );
            let per_cell = count as f32 * cell.powi(3) / box_volume;
            ([cols, deep], step, per_cell)
        } else {
            ([1, 1], Vec3::splat(cell * 0.5), 4.0)
        };
        Grid {
            dims,
            cell,
            origin,
            container,
            substeps,
            unit: unit(substeps),
            n: f.max_count.max(count).clamp(1, MAX_PARTICLES),
            spawn_at: f.centre - size * 0.5 + spawn_step * 0.5,
            spawn_step,
            lattice,
            rest_density,
        }
    }
}

/// How fast (m/s) the fluid can fall: from the higher of its emitter and
/// its block's top to its block's bottom, along gravity, from the
/// emitter's speed.
fn fastest_fall(f: &VisualFluid, size: Vec3) -> f32 {
    let g = f.gravity.length();
    if !(g.is_finite() && g > 0.0) {
        return 0.0;
    }
    let up = -f.gravity / g;
    let half = (size * up).abs().dot(Vec3::ONE) * 0.5;
    let base = f.centre.dot(up);
    let emitting = (f.lip.is_some() || f.emit_rate > 0.0)
        && f.emit_velocity.is_finite()
        && f.emit_at.is_finite();
    let mut top = base + half;
    let mut v0 = 0.0f32;
    if emitting {
        top = top.max(f.emit_at.dot(up));
        v0 = f.emit_velocity.length();
    }
    (v0 * v0 + 2.0 * g * (top - (base - half)).max(0.0)).sqrt()
}

/// The fallback where the device does not simulate it: the spawn box's
/// lattice, still (what the GPU spawns, without its jitter).
pub fn at_rest(f: &VisualFluid) -> Vec<Vec3> {
    // Without compute the river already draws its own resting surface.
    if f.lip.is_some() {
        return Vec::new();
    }
    let g = Grid::of(f, 1.0 / 60.0);
    let [cols, deep] = g.lattice;
    (0..f.count.min(g.n))
        .map(|i| {
            let at = Vec3::new(
                (i % cols) as f32,
                (i / (cols * deep)) as f32,
                ((i / cols) % deep) as f32,
            );
            g.spawn_at + at * g.spawn_step
        })
        .collect()
}

/// What the frame's simulated falls tell the water they strike, as vertex
/// buffers with one instance a particle.
pub(crate) trait FluidWater {
    /// Each fall's crossings into water since they were last cleared, from
    /// [`ENTRY_OFFSET`] in [`ENTRY_LAYOUT`], and how many it can hold. The
    /// reader clears the buffer once it has drawn them.
    fn entries(&self) -> impl Iterator<Item = (&wgpu::Buffer, u32)>;

    /// The particles of the fall `key` ([`VisualFluid::key`]) with their
    /// last contacts, in [`CONTACT_LAYOUT`], and how many there are.
    fn contacts(&self, key: u64) -> Option<(&wgpu::Buffer, u32)>;
}

// Cursor's fixed prefix (tick, births, queue length, padding), followed
// by WaterEntry vertices. Share a binding to stay at eight storage buffers.
pub(crate) const ENTRY_OFFSET: u64 = 16;
pub(crate) const ENTRY_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 32,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
};

/// `Particle` in visual_fluid.wgsl: two vectors, a padded mat3, then
/// the contact (world position and age, incoming velocity and volume).
pub(crate) const CONTACT_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 112,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &[
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 80,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 96,
            shader_location: 1,
        },
    ],
};
