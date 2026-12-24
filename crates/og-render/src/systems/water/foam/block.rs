//! The field's blocks: the surface's ([`FoamGpu`], `FoamBlock` in
//! water_foam.wgsl) and a step's ([`StepUniform`], `FoamStepUniform` in
//! water_foam_step.wgsl), and the levels' geometry they share.

use crate::systems::water::waves::WavesGpu;
use bytemuck::{Pod, Zeroable};
use glam::{DVec2, Vec2};

/// The most levels a field has.
pub(crate) const MAX_LEVELS: usize = 2;
/// A level's texel (m): the finest level's, each next this many times
/// coarser; a field of one level has [`SINGLE`] texels.
const FINEST: f64 = 0.25;
const RATIO: f64 = 8.0;
const SINGLE: f64 = 1.0;
/// The micro-structure's tiles (m): the clumps' and the web's (never
/// commensurate), and how many times longer than wide old foam is drawn
/// out along its drift.
const CLUMPS_TILE: f64 = 5.3;
const WEB_TILE: f64 = 3.1;
const STREAK: f32 = 5.0;
/// The windrows' cells (water_foam_step.wgsl foam_cells): the finer's and
/// the coarser's spacing across the wind (m), how many times longer than
/// wide they are, their noise's period (lattice cells), and how fast they
/// draw the surface in, a share of the wind's speed (Langmuir
/// circulation's convergence, some 1 %).
const CELLS_FINE: f64 = 9.0;
const CELLS_COARSE: f64 = 31.0;
const CELLS_LENGTH: f64 = 6.0;
const CELLS_PERIOD: f64 = 256.0;
const CELLS_SPEED: f32 = 0.01;

/// Level `level`'s texel (m) in a field of `levels` levels.
pub(super) fn texel(levels: u32, level: usize) -> f64 {
    if levels <= 1 {
        SINGLE
    } else {
        FINEST * RATIO.powi(level as i32)
    }
}

/// The camera's texel on each level (absolute world xz over the texel).
pub(super) fn snaps(levels: u32, eye: DVec2) -> [[i32; 2]; MAX_LEVELS] {
    std::array::from_fn(|l| crate::fields::window::camera_cell(eye, texel(levels, l)).to_array())
}

/// `FoamBlock` in water_foam.wgsl (its fields documented there).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct FoamGpu {
    pub head: [f32; 4],
    pub window: [[f32; 4]; MAX_LEVELS],
    pub place: [[f32; 4]; MAX_LEVELS],
    pub micro: [f32; 4],
    pub streak: [f32; 4],
    pub tiles: [f32; 4],
    pub carry: [f32; 4],
}

/// Where the field lies this frame: its levels and texels along an edge,
/// the camera's texel on each level its content was stepped about, the
/// frame's origin (absolute world xz) and the tick's time.
pub(super) struct Placement {
    pub levels: u32,
    pub size: u32,
    pub snaps: [[i32; 2]; MAX_LEVELS],
    pub origin: DVec2,
    pub seconds: f64,
}

/// The foam's drift: its velocity (m/s, frame xz) and the wind's
/// direction (unit, frame xz) the old foam is drawn out along.
#[derive(Clone, Copy)]
pub(super) struct Drift {
    pub velocity: Vec2,
    pub along: Vec2,
}

/// `x / tile` folded into a tile (f64, so a far point and a long game keep
/// their precision).
fn fold(x: f64, tile: f64) -> f32 {
    (x / tile).rem_euclid(1.0) as f32
}

/// The surface's block for field `at`, its micro-structure from layer
/// `micro`, carried by `drift` (the field holding no body's whitecaps:
/// see [`FoamGpu::for_body`]).
pub(super) fn foam_block(at: &Placement, micro: u32, drift: Drift) -> FoamGpu {
    let mut g = FoamGpu {
        head: [at.levels as f32, micro as f32, at.size as f32, 0.0],
        ..Default::default()
    };
    for l in 0..at.levels as usize {
        let ts = texel(at.levels, l);
        let edge = ts * f64::from(at.size);
        let snap = DVec2::new(f64::from(at.snaps[l][0]), f64::from(at.snaps[l][1]));
        let centre = snap * ts - at.origin;
        g.window[l] = [
            centre.x as f32,
            centre.y as f32,
            ts as f32,
            (edge * 0.5) as f32,
        ];
        g.place[l] = [
            fold(at.origin.x, edge),
            fold(at.origin.y, edge),
            (1.0 / edge) as f32,
            0.0,
        ];
    }
    let carried = at.origin - drift.velocity.as_dvec2() * at.seconds;
    g.micro = [
        fold(carried.x, CLUMPS_TILE),
        fold(carried.y, CLUMPS_TILE),
        fold(carried.x, WEB_TILE),
        fold(carried.y, WEB_TILE),
    ];
    let d = drift.along.as_dvec2();
    let e = DVec2::new(-d.y, d.x);
    g.streak = [
        fold(carried.dot(d), CLUMPS_TILE * f64::from(STREAK)),
        fold(carried.dot(e), CLUMPS_TILE),
        drift.along.x,
        drift.along.y,
    ];
    g.tiles = [CLUMPS_TILE as f32, WEB_TILE as f32, STREAK, f32::MAX];
    // (A node a metre.)
    let edge = f64::from(at.size);
    g.carry = [
        fold(at.origin.x, edge),
        fold(at.origin.y, edge),
        (1.0 / edge) as f32,
        at.seconds.rem_euclid(super::schedule::STEP) as f32,
    ];
    g
}

impl FoamGpu {
    /// The block for a body: `sea` when it is the sea the field steps (its
    /// whitecaps are the field's; every other body's are its own of the
    /// moment).
    pub(crate) fn for_body(mut self, sea: bool) -> FoamGpu {
        self.head[3] = f32::from(u8::from(sea));
        self
    }
}

/// `FoamStep` in water_foam_step.wgsl (its fields documented there).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct StepGpu {
    pub snap: [[i32; 4]; MAX_LEVELS],
    pub base: [[f32; 4]; MAX_LEVELS],
    pub cells: [[f32; 4]; MAX_LEVELS],
    pub rows: [f32; 4],
    pub clock: [f32; 4],
    pub drift: [f32; 4],
    pub wind: [f32; 4],
    pub decay: [f32; 4],
    pub seabed: [f32; 4],
    pub extent: [f32; 4],
    pub stir: [f32; 4],
    pub index: [u32; 4],
}

/// `FoamStepUniform` in water_foam_step.wgsl: the sea's waves at the
/// step's time, the surface's block and the step's.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct StepUniform {
    pub waves: WavesGpu,
    pub foam: FoamGpu,
    pub step: StepGpu,
}

/// What a step reads besides its waves: the field (stepped about
/// `at.snaps`, last stepped about `last`, `None` after a restart), the
/// step's index and length (s), the waves' field's weight, the wind
/// (m/s, frame xz: the sea's, else the world's), the foam's drift on the
/// sea and inland, the rain (0..1), each level's resolved Jacobian
/// deviation, the seabed (its texel (0, 0)'s centre, its texel and its
/// texels, if any) and the disturbance's square (its centre and side).
pub(super) struct StepInput {
    pub index: i64,
    pub dt: f32,
    pub field: f32,
    pub wind: Vec2,
    pub sea: Option<Vec2>,
    pub sea_level: f32,
    pub sea_stirred: bool,
    pub river: bool,
    /// No river history during synthetic warmup.
    pub river_history: bool,
    /// The last step alone consumes this frame's contact raster.
    pub contacts: bool,
    pub inland: Vec2,
    pub rain: f32,
    pub sigma: [f32; MAX_LEVELS],
    pub seabed: Option<([f32; 4], [u32; 2])>,
    pub stir: Option<(Vec2, f32)>,
}

/// A step's block for field `at` last stepped about `last`.
pub(super) fn step_block(
    at: &Placement,
    last: Option<[[i32; 2]; MAX_LEVELS]>,
    input: &StepInput,
) -> StepGpu {
    let far = 1 << 24;
    let mut g = StepGpu::default();
    let carried = input.sea.unwrap_or(input.inland);
    let along = input.wind.try_normalize().unwrap_or(Vec2::X);
    let d = along.as_dvec2();
    let e = DVec2::new(-d.y, d.x);
    let seconds = input.index as f64 * super::schedule::STEP;
    for l in 0..at.levels as usize {
        let ts = texel(at.levels, l);
        let now = at.snaps[l];
        let prev = last.map_or([now[0] + far, now[1] + far], |p| p[l]);
        g.snap[l] = [now[0], now[1], prev[0], prev[1]];
        let snap = DVec2::new(f64::from(now[0]), f64::from(now[1]));
        let base = snap * ts - at.origin;
        g.base[l] = [base.x as f32, base.y as f32, ts as f32, input.sigma[l]];
        // The cells at the window's first texel's corner, carried with the
        // surface since the tick began.
        let corner =
            (snap - DVec2::splat(f64::from(at.size / 2))) * ts - carried.as_dvec2() * seconds;
        let cell = |spacing: f64| {
            let length = spacing * CELLS_LENGTH;
            [
                (corner.dot(d) / length).rem_euclid(CELLS_PERIOD) as f32,
                (corner.dot(e) / spacing).rem_euclid(CELLS_PERIOD) as f32,
            ]
        };
        let [a0, c0] = cell(CELLS_FINE);
        let [a1, c1] = cell(CELLS_COARSE);
        g.cells[l] = [a0, c0, a1, c1];
    }
    g.rows = [
        CELLS_FINE as f32,
        CELLS_COARSE as f32,
        CELLS_LENGTH as f32,
        CELLS_PERIOD as f32,
    ];
    g.clock = [
        input.dt,
        input.field,
        input.rain.clamp(0.0, 1.0),
        CELLS_SPEED * input.wind.length(),
    ];
    let sea = input.sea.unwrap_or(input.inland);
    g.drift = [sea.x, sea.y, input.inland.x, input.inland.y];
    g.wind = [
        along.x,
        along.y,
        f32::from(u8::from(input.sea.is_some())),
        f32::from(u8::from(input.seabed.is_some())),
    ];
    g.decay = [
        super::schedule::DECAY,
        super::schedule::LACE_DECAY,
        super::schedule::GROWTH,
        0.0,
    ];
    if let Some((at, size)) = input.seabed {
        g.seabed = [at[0], at[1], at[2], 0.0];
        g.extent[0] = size[0] as f32;
        g.extent[1] = size[1] as f32;
    }
    g.extent[3] = input.sea_level;
    if let Some((centre, side)) = input.stir {
        g.extent[2] = 1.0;
        g.stir = [
            centre.x,
            centre.y,
            1.0 / side.max(1e-3),
            f32::from(u8::from(input.sea_stirred)),
        ];
    }
    g.index = [
        input.index as u32,
        u32::from(input.river),
        u32::from(input.river_history),
        u32::from(input.contacts),
    ];
    g
}
