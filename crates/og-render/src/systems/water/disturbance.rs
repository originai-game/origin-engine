//! The disturbance (`shaders/water_disturbance.wgsl`): a view-following
//! square over one body of water with the waves the tick raises on it
//! ([`WaterWakes::waves`]: what is in the water, falls in or strikes it), the
//! ripples local wind motors drive over them (eWave, linear deep water solved
//! per Fourier mode) and the foam of both, drawn on top of the body's own waves
//! ([`Stir`]): a clipmap's vertices are displaced by it, every surface's normal
//! and foam take its slopes and foam, whatever its form, an og.WaterSurface's
//! included. The waves are the tick's; the ripples and the foam are picture only.
//!
//! One square per active wake history, shared by a terrain's sub-bodies.
//! The history's epoch follows the water across changes in draw order.
//! Its side is `WaterQuality::disturbance`
//! points of [`CELL`]; a body nothing moves costs nothing, the square being
//! made with the first cut and at rest once its waves are gone. It lies
//! over the water the view looks at: centred where the view's middle meets
//! the body's level, no further from the eye than [`AHEAD`] of its side,
//! so the water before the camera is in it and the eye's own surroundings
//! stay inside its faded edge.
//!
//! It steps once per tick of the wakes, never by the wall clock: a frame
//! steps the ticks the world took since the last; a world that went back,
//! was restored or jumped further starts with no foam and no ripples. The square
//! follows the view in whole cells, moving its state with it at the next
//! step. Without compute (the GL tier) there is none.

use super::body::{WaterBody, WaterCut, WaterWakes};
use super::draw::Shape;
use super::pipelines::WaterPipelines;
use crate::Camera;
use crate::fields::window;
use glam::{DVec2, IVec2, Vec2, Vec3, Vec3Swizzles};
use og_env::draft::Draft;
use og_env::stir::StirKind;

mod stress;

/// The square's cell (m), the tick's.
const CELL: f32 = og_env::stir::WAVE_CELL;
/// The hulls one tick stirs it with at most.
const MAX_CUTS: usize = 64;
/// One uniform slot (the dynamic offset's alignment).
const SLOT: u64 = 256;
/// The og.WaterStirs one tick takes besides the hulls.
const MAX_STIRS: usize = 16;
/// The ripples' own damping (1/s): they fade over some 15 s.
const DAMPING: f32 = 0.07;
/// The highest crest drawn (m).
const CREST: f32 = 1.2;
/// The FFT clamps height to [-2 * CREST, CREST] before compose fades it.
/// Round outwards for the half-float texture sampled by stir_at.
pub(super) const MAX_LIFT: f32 = (2.0 * CREST).ceil();
/// How long its foam takes to thin to half (s): it is the foam field's
/// source, which carries and ages what it lays (a device with the square
/// has the field), so its own lasts only as the churn that lays it.
const FOAM_HALF_LIFE: f32 = 0.5;
/// The fraction of the square over which the waves fade out at its edge.
const EDGE_FADE: f32 = 0.15;
/// How long after the last wind the ripples are at rest (s): [`DAMPING`] has
/// taken the highest crest under a millimetre. Foam alone is gone in [`CLEARS`].
const QUIET: f32 = 120.0;
const CLEARS: f32 = 6.0;
/// How far ahead of the eye the square's centre lies at most, a share of
/// its side: the eye stays a fifth of the side inside its back edge, past
/// the [`EDGE_FADE`].
const AHEAD: f32 = 0.3;

/// The state's format: (the ripples' height and vertical velocity, foam).
const STATE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// What the surfaces draw: (height, its slopes along x and z, foam),
/// filterable.
const OUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const WGSL: &str = wgsl_library!("fft.wgsl", "water_disturbance.wgsl");

/// The module for a square of `side` points: its size prepended to the
/// library, fft.wgsl and water_disturbance.wgsl.
fn source(side: u32) -> String {
    format!(
        "const N: u32 = {side}u;\nconst LOGN: u32 = {}u;\nconst HALF: u32 = {}u;\n{WGSL}",
        side.trailing_zeros(),
        side / 2
    )
}

/// The disturbance's own modules for [`crate::shader_sources`]: its
/// compute at the largest square.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("water disturbance", source(256));
}

/// `Params` in water_disturbance.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    size: [f32; 4],
    shift: [f32; 4],
    centre: [f32; 4],
    foam: [f32; 4],
    stirs: [f32; 4],
}

/// `Cut` in water_disturbance.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CutGpu {
    frame: [f32; 4],
    extra: [f32; 4],
    stir: [f32; 4],
}

/// What [`Disturbance::prepare`] reads of a frame.
pub(crate) struct DisturbFrame<'a> {
    pub bodies: &'a [WaterBody],
    /// Where the sheets its cuts threw come down.
    pub parted: &'a super::parted::Parted,
    /// The square's points along its side (`WaterQuality::disturbance`; 0:
    /// none).
    pub side: u32,
    /// The view (frame coordinates).
    pub camera: &'a Camera,
    /// Where the frame's origin lies in the absolute world.
    pub origin: Vec3,
    pub motors: &'a [crate::WindMotor],
    /// The tick clock for scenes without a physics wake history.
    pub tick: u64,
    pub dt: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum History {
    Wakes(u64),
    Slot(usize),
}

impl History {
    fn of(i: usize, body: &WaterBody) -> Self {
        match &body.wakes {
            Some(w) if !w.ticks.is_empty() => Self::Wakes(w.epoch),
            _ => Self::Slot(i),
        }
    }
}

/// The disturbance a frame's body draws: its texture (water binding 7:
/// height, its slopes along x and z, foam; not scaled by the body's
/// `disturbance`, which the surface applies), the square's centre (frame
/// xz) and side (m).
pub(crate) struct Stir {
    history: History,
    pub view: wgpu::TextureView,
    pub centre: Vec2,
    pub side: f32,
}

impl Stir {
    pub(super) fn covers(&self, i: usize, body: &WaterBody) -> bool {
        self.history == History::of(i, body)
    }
}

/// See the module documentation.
pub(crate) struct Disturbance {
    compute: bool,
    kernels: Option<Kernels>,
    grids: std::collections::BTreeMap<History, Grid>,
}

impl Disturbance {
    /// The disturbance of a device with compute or without (none).
    pub fn new(compute: bool) -> Self {
        Disturbance {
            compute,
            kernels: None,
            grids: Default::default(),
        }
    }

    /// Asks for the kernels a frame over `bodies` may step with: the first
    /// hull or motor to cut the water makes no pipeline then.
    pub fn ahead(
        &mut self,
        device: &wgpu::Device,
        bodies: &[WaterBody],
        side: u32,
        motors: bool,
    ) -> bool {
        let cut = |b: &WaterBody| {
            b.disturbance > 0.0
                && (motors
                    || b.wakes.is_some()
                    || matches!(&b.form, super::body::WaterForm::River(r) if !r.course.falls().is_empty()))
        };
        !self.compute
            || side == 0
            || !bodies.iter().any(cut)
            || self.kernels(device, side).pipelines.ahead()
    }

    fn kernels(&mut self, device: &wgpu::Device, side: u32) -> &Kernels {
        let side = side.clamp(64, 256).next_power_of_two();
        if self.kernels.as_ref().is_none_or(|k| k.side != side) {
            self.grids.clear();
            self.kernels = Some(Kernels::new(device, side));
        }
        self.kernels.as_ref().expect("made above")
    }

    /// Step each history once, even if several surfaces draw it. A hull
    /// already afloat in one lake must not hide entries in another.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &DisturbFrame<'_>,
        pipelines: &WaterPipelines,
    ) -> Vec<Stir> {
        if !self.compute || frame.side == 0 || frame.bodies.is_empty() {
            self.grids.clear();
            return Vec::new();
        }
        self.kernels(device, frame.side);
        let kernels = self.kernels.as_ref().expect("made above");
        let side = kernels.side;
        let world = |v: Vec2| DVec2::new(f64::from(v.x), f64::from(v.y));
        let origin = world(frame.origin.xz());
        let mut active = Vec::new();
        let clock = std::cell::OnceCell::new();
        for (i, body) in frame
            .bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| b.disturbance > 0.0)
        {
            let history = History::of(i, body);
            if active.iter().any(|s: &Stir| s.history == history) {
                continue;
            }
            let previous = self.grids.get(&history).and_then(|grid| grid.at);
            let falls = matches!(&body.form, super::body::WaterForm::River(r) if !r.course.falls().is_empty());
            let wakes = if let Some(w) = body.wakes.as_deref().filter(|w| !w.ticks.is_empty()) {
                w
            } else if !falls && frame.motors.is_empty() && previous.is_none() {
                continue;
            } else {
                clock.get_or_init(|| wind_clock(frame.tick, frame.dt))
            };
            let at = body.transform.w_axis;
            let focus = focus(frame.camera, at.y, side as f32 * CELL);
            let centre = wakes.place;
            // No GPU allocation for distant traffic outside this view's square.
            let nearby = falls
                || previous.is_some()
                || !wakes.waves.is_empty()
                || wakes.ticks.iter().rev().any(|(_, cuts)| {
                    cuts.iter().any(|c| {
                        (centre + c.centre - focus).abs().max_element()
                            < side as f32 * CELL * 0.5 + c.half.length()
                    })
                });
            if !nearby && frame.motors.is_empty() {
                continue;
            }
            let target = window::camera_cell(world(focus) + origin, f64::from(CELL));
            let tick = wakes.ticks.last().expect("nonempty history").0;
            let stress = if previous == Some((wakes.epoch, tick)) {
                None
            } else {
                stress::pack(
                    frame,
                    history,
                    target,
                    side,
                    tick as f64 * f64::from(wakes.dt),
                )
                .or_else(|| falls.then(<stress::WindStress as bytemuck::Zeroable>::zeroed))
            };
            if !nearby && stress.is_none() {
                continue;
            }
            let grid = self
                .grids
                .entry(history)
                .or_insert_with(|| Grid::new(device, kernels, &pipelines.stress_layout));
            if !grid.update(
                queue,
                (wakes, body, frame.parted),
                target,
                centre,
                origin,
                stress.as_ref(),
            ) {
                continue;
            }
            active.push(Stir {
                history,
                view: grid.view.clone(),
                centre: grid.centre(origin),
                side: side as f32 * CELL,
            });
        }
        self.grids
            .retain(|history, _| active.iter().any(|s| s.history == *history));
        active
    }

    /// Reuse the body's surface bindings, drawing a plane rather than the
    /// view-dependent clipmap for a sea or rectangular lake.
    pub(super) fn bind_surface(
        &mut self,
        i: usize,
        body: &WaterBody,
        group: &wgpu::BindGroup,
        shape: Option<&Shape>,
        quad: &(wgpu::Buffer, wgpu::Buffer),
    ) {
        let Some(p) = self
            .grids
            .get_mut(&History::of(i, body))
            .and_then(|g| g.pending.as_mut())
            .filter(|p| p.wind)
        else {
            return;
        };
        let shape = match shape {
            Some(s @ Shape::Mesh { .. }) => s.clone(),
            _ if super::prepare::clip_drawn(body) => Shape::Mesh {
                vertices: quad.0.clone(),
                indices: quad.1.clone(),
                first_index: 0,
                count: 6,
                base: 0,
            },
            _ => return,
        };
        let falls = match &body.form {
            super::body::WaterForm::River(r) => r.fluids.iter().map(|f| f.key).collect(),
            _ => Vec::new(),
        };
        p.surfaces.push((group.clone(), shape, falls));
    }

    /// Records the steps [`Disturbance::prepare`] planned, before any pass
    /// that draws the water or steps the foam: nothing without them.
    pub fn encode(
        &mut self,
        encoder: &mut crate::Encoder,
        pipelines: &WaterPipelines,
        fluids: Option<&impl crate::fluid::FluidWater>,
    ) {
        if let Some(kernels) = &self.kernels {
            for grid in self.grids.values_mut() {
                grid.encode(encoder, kernels, pipelines, fluids);
            }
        }
    }
}

/// Where the square of `side` metres over water at `level` (frame y) is
/// centred for `camera` (frame xz): where the view's middle meets the
/// water, or straight ahead past it, at most [`AHEAD`] of the side from
/// the eye.
fn focus(camera: &Camera, level: f32, side: f32) -> Vec2 {
    let eye = camera.position;
    let forward = (camera.target - eye).normalize_or(Vec3::NEG_Y);
    let reach = AHEAD * side;
    let ahead = if forward.y < -1e-4 {
        forward.xz() * ((level - eye.y) / forward.y).max(0.0)
    } else {
        forward.xz().normalize_or_zero() * reach
    };
    eye.xz() + ahead.clamp_length_max(reach)
}

/// No physics: advance and let the waves die by the scene's ticks instead.
fn wind_clock(tick: u64, dt: f32) -> WaterWakes {
    let first = tick.saturating_sub(super::body::WAKE_TICKS as u64 - 1);
    WaterWakes {
        ticks: (first..=tick).map(|t| (t, Vec::new())).collect(),
        dt,
        ..Default::default()
    }
}

/// The tick's waves at the points of a square of `side` whose middle lies
/// `centre` cells from the water's place: their height and how much of each
/// breaks, read between the tick's own points.
fn over(wakes: &WaterWakes, centre: Vec2, side: usize) -> Vec<[f32; 2]> {
    let n = og_env::stir::WAVE_POINTS;
    let mut out = vec![[0.0f32; 2]; side * side];
    let corner = centre - 0.5 * (side as f32 - 1.0);
    let lo = corner.floor();
    let f = corner - lo;
    let lo = lo.as_ivec2();
    let weights = [
        (IVec2::ZERO, (1.0 - f.x) * (1.0 - f.y)),
        (IVec2::X, f.x * (1.0 - f.y)),
        (IVec2::Y, (1.0 - f.x) * f.y),
        (IVec2::ONE, f.x * f.y),
    ];
    let whole = IVec2::splat(side as i32);
    for t in &wakes.waves {
        let at = IVec2::from(t.at) * n as i32 - lo;
        if at.cmpgt(whole).any() || (at + n as i32).cmplt(IVec2::ZERO).any() {
            continue;
        }
        for (i, p) in t.points.iter().enumerate() {
            let q = at + IVec2::new((i % n) as i32, (i / n) as i32);
            for (d, w) in weights {
                let o = q - d;
                if o.cmpge(IVec2::ZERO).all() && o.cmplt(whole).all() {
                    let o = &mut out[o.y as usize * side + o.x as usize];
                    o[0] += w * p[0];
                    o[1] += w * p[1];
                }
            }
        }
    }
    out
}

/// What a frame steps: each new tick's cuts with the tick before's.
struct Plan<'a> {
    reset: bool,
    steps: Vec<(Option<&'a [WaterCut]>, &'a [WaterCut])>,
}

/// The ticks of `wakes` after `at` (the epoch and tick last stepped): all
/// of them when they follow it, else none and a reset (a new epoch, a world
/// that went back, or more ticks than the wakes keep).
fn plan(at: Option<(u64, u64)>, wakes: &WaterWakes) -> Plan<'_> {
    let calm = Plan {
        reset: true,
        steps: Vec::new(),
    };
    // On first contact the grid has no clock yet. Replay from the first
    // witnessed dry-to-wet transition, never from an already floating hull.
    let Some((epoch, last)) = at.or_else(|| {
        wakes
            .ticks
            .windows(2)
            .find(|pair| {
                pair[1].1.iter().any(|c| {
                    !pair[0]
                        .1
                        .iter()
                        .any(|p| p.entity == c.entity && p.part == c.part)
                })
            })
            .map(|pair| (wakes.epoch, pair[0].0))
    }) else {
        return calm;
    };
    let Some(&(newest, _)) = wakes.ticks.last() else {
        return calm;
    };
    if epoch != wakes.epoch || newest < last {
        return calm;
    }
    if newest == last {
        return Plan {
            reset: false,
            steps: Vec::new(),
        };
    }
    // The tick last stepped must still be in the window, so every tick
    // after it is.
    let Some(from) = wakes.ticks.iter().position(|(t, _)| *t == last) else {
        return calm;
    };
    let steps = (from + 1..wakes.ticks.len())
        .map(|i| {
            (
                Some(wakes.ticks[i - 1].1.as_slice()),
                wakes.ticks[i].1.as_slice(),
            )
        })
        .collect();
    Plan {
        reset: false,
        steps,
    }
}

/// The seconds since a body last cut the water or a wave ran on it (`waves`),
/// `quiet` of them before these `steps` of `dt` each.
fn unstirred(
    quiet: f32,
    steps: &[(Option<&[WaterCut]>, &[WaterCut])],
    waves: bool,
    dt: f32,
) -> f32 {
    if waves {
        return 0.0;
    }
    steps.iter().fold(
        quiet,
        |q, (_, now)| {
            if now.is_empty() { q + dt } else { 0.0 }
        },
    )
}

/// A stir as the shader reads it, at `at` (the body's centre, frame xz): one
/// under a cell bears with its share of it.
fn stir_gpu(c: &WaterCut, at: Vec2) -> Option<CutGpu> {
    let s = c.stir.as_ref()?;
    let centre = at + c.centre;
    let share = (2.0 * c.half.min_element() / CELL).min(1.0);
    let kind = match s.kind {
        StirKind::Disc => 0.0,
        StirKind::Ring => 1.0,
        StirKind::Strip => 2.0,
    };
    Some(CutGpu {
        frame: [centre.x, centre.y, c.axis.x, c.axis.y],
        extra: [c.half.x, c.half.y, 0.0, 0.0],
        stir: [kind, s.band.min(c.half.x), s.splash * share, 0.0],
    })
}

/// Where what fell in lays foam at `tick`, as stirs that only do that.
fn plunged<'a>(
    wakes: &'a WaterWakes,
    body: &'a WaterBody,
    tick: u64,
    at: Vec2,
) -> impl Iterator<Item = CutGpu> + 'a {
    let thrown = wakes
        .plunges
        .iter()
        .filter(move |p| p.tick <= tick && body.splash > 0.0);
    thrown.flat_map(move |p| {
        let age = (tick - p.tick) as f32 * wakes.dt;
        let lay = super::plunge::foam(p, wakes, body, age).into_iter();
        lay.map(move |(off, half, band, much)| {
            let centre = at + p.foot.xz() + off;
            let kind = if band > 0.0 { 1.0 } else { 2.0 };
            CutGpu {
                frame: [centre.x, centre.y, p.axis.x, p.axis.y],
                extra: [half.x, half.y, 0.0, 0.0],
                stir: [kind, band, much, 0.0],
            }
        })
    })
}

/// Where the sheets that were thrown aside lay foam at `tick`, as those do.
fn landed(
    wakes: &WaterWakes,
    parted: &super::parted::Parted,
    tick: u64,
    at: Vec2,
) -> impl Iterator<Item = CutGpu> {
    let down = parted.foam(wakes.epoch, tick, wakes.dt);
    down.map(move |(off, round, much)| {
        let centre = at + off;
        CutGpu {
            frame: [centre.x, centre.y, 1.0, 0.0],
            extra: [round, round, 0.0, 0.0],
            stir: [0.0, 0.0, much, 0.0],
        }
    })
}

/// The hulls of `now` as the shader reads them, at `at` (the body's
/// centre, frame xz), and over each one's cells its head and the speed it
/// strikes the water with (m/s, down), `Draft::CELLS` to a hull. What was dry
/// the tick `before` strikes: all of a body that falls in flat, a bow's own
/// share when it comes down on a sea.
fn cuts_gpu(
    before: Option<&[WaterCut]>,
    now: &[WaterCut],
    at: Vec2,
    dt: f32,
) -> (Vec<CutGpu>, Vec<[f32; 2]>) {
    let (mut hulls, mut presses) = (Vec::new(), Vec::new());
    let bodies = now.iter().enumerate().filter(|(_, c)| c.stir.is_none());
    for (i, c) in bodies.take(MAX_CUTS) {
        // A terrain's waters are one history: a body over two of them is once
        // in the water.
        if now[..i]
            .iter()
            .any(|p| p.entity == c.entity && p.part == c.part && p.centre == c.centre)
        {
            continue;
        }
        let was = before.and_then(|b| {
            // A ragdoll's bones are one entity's.
            let far = |p: &&WaterCut| (p.centre - c.centre).length_squared();
            b.iter()
                .filter(|p| p.entity == c.entity && p.part == c.part && p.stir.is_none())
                .min_by(|p, q| far(p).total_cmp(&far(q)))
        });
        let speed = was.map_or(0.0, |p| (c.centre - p.centre).length() / dt.max(1e-6));
        let count = c.draft.count();
        let cells = Vec2::new(f32::from(count[0]), f32::from(count[1]));
        // Cells finer than the square's fall between its points: as wide as
        // one, they press with their share.
        let half = c.half.max(0.5 * CELL * cells);
        let share = c.half.x * c.half.y / (half.x * half.y);
        let strike = c.speed.clamp(-8.0, 0.0) * share;
        let first = presses.len();
        presses.extend(c.draft.heads().iter().enumerate().map(|(k, &head)| {
            let dry = match was {
                Some(p) => p.draft.heads().get(k).is_some_and(|h| *h <= 0.0),
                None => before.is_some(),
            };
            [head * share, if dry && head > 0.0 { strike } else { 0.0 }]
        }));
        presses.resize(first + Draft::CELLS, [0.0; 2]);
        let centre = at + c.centre;
        hulls.push(CutGpu {
            frame: [centre.x, centre.y, c.axis.x, c.axis.y],
            extra: [half.x, half.y, 0.0, speed],
            stir: [cells.x, cells.y, 0.0, 0.0],
        });
    }
    (hulls, presses)
}

/// What [`Grid::encode`] records of a frame [`Grid::update`] planned.
struct Pending {
    wind: bool,
    /// The wind's ripples run: the transforms are worth their while.
    ripples: bool,
    surfaces: Vec<(wgpu::BindGroup, Shape, Vec<u64>)>,
    /// Both states are set calm first.
    calm: bool,
    /// The ticks stepped, each from its own slot of the uniform.
    steps: usize,
}

struct Kernels {
    side: u32,
    stress: wgpu::TextureView,
    layout: wgpu::BindGroupLayout,
    pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 6]>,
}

/// The square on the GPU: its two states and the spectrum
/// between its passes, what the surfaces read, and where it lies.
struct Grid {
    side: u32,
    /// `groups[0]` reads state A and writes B, `groups[1]` the other way.
    groups: [wgpu::BindGroup; 2],
    view: wgpu::TextureView,
    uniform: wgpu::Buffer,
    cuts: wgpu::Buffer,
    presses: wgpu::Buffer,
    waves: wgpu::Buffer,
    wind_group: wgpu::BindGroup,
    spectrum: wgpu::Buffer,
    /// The wakes' epoch and the last tick stepped.
    at: Option<(u64, u64)>,
    /// The square's centre cell (absolute world cells: its centre is
    /// `cell * CELL`).
    cell: Option<IVec2>,
    /// Whether both states were set calm since the last reset.
    cleared: bool,
    /// The seconds stepped since the water last moved, and since the wind last
    /// drove it.
    quiet: f32,
    calm_air: f32,
    /// Which state is the newest.
    front: usize,
    pending: Option<Pending>,
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    };
    let storage = |read_only| wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let store = |format| wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("water disturbance"),
        entries: &[
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                },
            ),
            entry(
                1,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(2, store(STATE_FORMAT)),
            entry(3, storage(true)),
            entry(4, storage(false)),
            entry(5, store(OUT_FORMAT)),
            entry(7, storage(true)),
            entry(8, storage(true)),
            entry(
                6,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
        ],
    })
}

impl Kernels {
    fn new(device: &wgpu::Device, side: u32) -> Self {
        let layout = layout(device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water disturbance"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = {
            let device = device.clone();
            let p = crate::deferred::Deferred::anywhere(move || {
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("water disturbance"),
                        source: wgpu::ShaderSource::Wgsl(source(side).into()),
                    },
                );
                ["press", "rows", "columns", "unrows", "compose", "calm"].map(|entry| {
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("water disturbance"),
                            layout: Some(&pl),
                            module: &module,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                })
            });
            p.start_at(crate::deferred::Priority::Background);
            p
        };
        // Grids run serially: each raster is consumed before the next one.
        let stress = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("water wind"),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        Self {
            stress,
            side,
            layout,
            pipelines,
        }
    }
}

impl Grid {
    fn new(device: &wgpu::Device, kernels: &Kernels, wind_layout: &wgpu::BindGroupLayout) -> Grid {
        let side = kernels.side;
        let texture = |format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("water disturbance"),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let states = [texture(STATE_FORMAT), texture(STATE_FORMAT)]
            .map(|t| t.create_view(&Default::default()));
        let view = texture(OUT_FORMAT).create_view(&Default::default());
        let spectrum = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water disturbance spectrum"),
                size: 16 * u64::from(side * side),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::UNIFORM,
                mapped_at_creation: false,
            },
        );
        // The FFT scratch is free until the first rows pass.
        let wind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water wind"),
            layout: wind_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 63,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &spectrum,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<stress::WindStress>() as u64),
                }),
            }],
        });
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water disturbance"),
                size: SLOT * (super::body::WAKE_TICKS as u64 + 1),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let cuts = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water disturbance cuts"),
                size: (std::mem::size_of::<CutGpu>()
                    * (MAX_CUTS + MAX_STIRS)
                    * super::body::WAKE_TICKS) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let presses = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water disturbance presses"),
                size: (std::mem::size_of::<[f32; 2]>()
                    * Draft::CELLS
                    * MAX_CUTS
                    * super::body::WAKE_TICKS) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let waves = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water waves"),
                size: 8 * u64::from(side * side),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = |from: usize| {
            let tex = wgpu::BindingResource::TextureView;
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water disturbance"),
                layout: &kernels.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: tex(&states[from]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: tex(&states[1 - from]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: cuts.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: spectrum.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: tex(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: tex(&kernels.stress),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: presses.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: waves.as_entire_binding(),
                    },
                ],
            })
        };
        Grid {
            side,
            groups: [group(0), group(1)],
            view,
            uniform,
            cuts,
            presses,
            waves,
            wind_group,
            spectrum,
            at: None,
            cell: None,
            cleared: false,
            quiet: 0.0,
            calm_air: f32::INFINITY,
            front: 0,
            pending: None,
        }
    }

    /// The square's centre in the frame (xz) at the scene's `origin`
    /// (absolute world xz).
    fn centre(&self, origin: DVec2) -> Vec2 {
        window::corner_from(self.cell.unwrap_or_default(), f64::from(CELL), origin)
    }

    /// Plans the steps of the ticks of `wakes` since the last frame and
    /// writes their uniforms, for [`Grid::encode`] to record, the square
    /// moved to `target` (absolute cells) at the first; `at` is the body's
    /// centre (frame xz) and `origin` the frame's (absolute world xz).
    /// False, with nothing planned and the square at rest, once nothing has
    /// cut the water for [`QUIET`]: there is nothing left to draw.
    fn update(
        &mut self,
        queue: &wgpu::Queue,
        (wakes, body, parted): (&WaterWakes, &WaterBody, &super::parted::Parted),
        target: IVec2,
        at: Vec2,
        origin: DVec2,
        stress: Option<&stress::WindStress>,
    ) -> bool {
        let mut ticks = plan(self.at, wakes);
        if ticks.reset {
            self.cleared = false;
            if stress.is_some()
                && let Some((_, cuts)) = wakes.ticks.last()
            {
                ticks.steps.push((None, cuts));
            }
        }
        self.at = wakes.ticks.last().map(|(t, _)| (wakes.epoch, *t));
        let passed = ticks.steps.len() as f32 * wakes.dt;
        self.calm_air = if stress.is_none() {
            self.calm_air + passed
        } else {
            0.0
        };
        let waves = !wakes.waves.is_empty();
        self.quiet = unstirred(self.quiet, &ticks.steps, waves, wakes.dt);
        let ripples = self.calm_air <= QUIET;
        if !ripples && self.quiet > CLEARS {
            return false;
        }
        // The cells the square moves at the first step (none without one:
        // it stays where the state is until the next).
        let mut shift = match self.cell {
            Some(c) if !ticks.steps.is_empty() => target - c,
            Some(_) => IVec2::ZERO,
            None => {
                self.cell = Some(target);
                IVec2::ZERO
            }
        };
        if shift.abs().max_element() >= self.side as i32 {
            self.cleared = false;
            shift = IVec2::ZERO;
        }
        if !ticks.steps.is_empty() {
            self.cell = Some(target);
        }
        let dt = wakes.dt.max(1e-6);
        let centre = self.centre(origin);
        let base = Params {
            size: [0.0, CELL, dt, DAMPING],
            shift: [0.0; 4],
            centre: [
                centre.x,
                centre.y,
                0.5f32.powf(dt / FOAM_HALF_LIFE),
                f32::from(u8::from(waves)),
            ],
            foam: [0.08, EDGE_FADE, 0.05, CREST],
            stirs: [0.0; 4],
        };
        // A frame planned and never recorded keeps its calm.
        let calm = !std::mem::replace(&mut self.cleared, true)
            || self.pending.as_ref().is_some_and(|p| p.calm);
        let mut params: Vec<u8> = Vec::new();
        let mut cuts: Vec<CutGpu> = Vec::new();
        let mut presses: Vec<[f32; 2]> = Vec::new();
        for (k, (before, now)) in ticks.steps.iter().enumerate() {
            let first = cuts.len();
            let ago = (ticks.steps.len() - 1 - k) as u64;
            let tick = self.at.map_or(0, |(_, t)| t.saturating_sub(ago));
            let stirred = now.iter().filter_map(|c| stir_gpu(c, at));
            cuts.extend(
                stirred
                    .chain(plunged(wakes, body, tick, at))
                    .chain(landed(wakes, parted, tick, at))
                    .take(MAX_STIRS),
            );
            let stirs = cuts.len() - first;
            let pressed = presses.len() / Draft::CELLS;
            let (hulls, heads) = cuts_gpu(*before, now, at, dt);
            cuts.extend(hulls);
            presses.extend(heads);
            let moved = if k == 0 { shift } else { IVec2::ZERO };
            let mut p = Params {
                shift: [
                    moved.x as f32,
                    moved.y as f32,
                    (first + stirs) as f32,
                    (cuts.len() - first - stirs) as f32,
                ],
                stirs: [first as f32, stirs as f32, pressed as f32, 0.0],
                ..base
            };
            // Only the present motor positions are known. Apply their impulse
            // once, before rows overwrites the spectrum with the first FFT.
            if k == 0
                && let Some(stress) = stress
            {
                p.size[0] = (dt * ticks.steps.len() as f32).min(0.1);
                crate::traffic::write_buffer(queue, &self.spectrum, 0, bytemuck::bytes_of(stress));
            }
            params.extend_from_slice(bytemuck::bytes_of(&p));
            params.resize(params.len().next_multiple_of(SLOT as usize), 0);
        }
        // The compose step's slot (no cuts).
        params.extend_from_slice(bytemuck::bytes_of(&base));
        crate::traffic::write_buffer(queue, &self.uniform, 0, &params);
        if !cuts.is_empty() {
            crate::traffic::write_buffer(queue, &self.cuts, 0, bytemuck::cast_slice(&cuts));
        }
        if !presses.is_empty() {
            crate::traffic::write_buffer(queue, &self.presses, 0, bytemuck::cast_slice(&presses));
        }
        if waves && !(ticks.steps.is_empty() && !ticks.reset) {
            let points = over(wakes, (centre - at) / CELL, self.side as usize);
            crate::traffic::write_buffer(queue, &self.waves, 0, bytemuck::cast_slice(&points));
        }
        self.pending = Some(Pending {
            wind: stress.is_some(),
            ripples,
            surfaces: Vec::new(),
            calm,
            steps: ticks.steps.len(),
        });
        true
    }

    /// Records the steps [`Grid::update`] planned: nothing without them.
    fn encode(
        &mut self,
        encoder: &mut crate::Encoder,
        kernels: &Kernels,
        pipelines: &WaterPipelines,
        fluids: Option<&impl crate::fluid::FluidWater>,
    ) {
        let Some(planned) = self.pending.take() else {
            return;
        };
        if planned.wind {
            stress::raster(
                encoder,
                &kernels.stress,
                pipelines,
                &self.wind_group,
                &planned.surfaces,
                fluids,
            );
        }
        let groups = self.side.div_ceil(8);
        let compose = (planned.steps as u64 * SLOT) as u32;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water disturbance"),
            timestamp_writes: None,
        });
        let [press, rows, columns, unrows, compose_p, calm] = kernels.pipelines.wait();
        if planned.calm {
            pass.set_pipeline(calm);
            for group in &self.groups {
                pass.set_bind_group(0, group, &[compose]);
                pass.dispatch_workgroups(groups, groups, 1);
            }
        }
        for k in 0..planned.steps {
            let slot = (k as u64 * SLOT) as u32;
            pass.set_bind_group(0, &self.groups[self.front], &[slot]);
            pass.set_pipeline(press);
            pass.dispatch_workgroups(groups, groups, 1);
            self.front = 1 - self.front;
            if planned.ripples {
                pass.set_bind_group(0, &self.groups[self.front], &[slot]);
                for pipeline in [rows, columns, unrows] {
                    pass.set_pipeline(pipeline);
                    pass.dispatch_workgroups(self.side, 1, 1);
                }
                self.front = 1 - self.front;
            }
        }
        pass.set_bind_group(0, &self.groups[self.front], &[compose]);
        pass.set_pipeline(compose_p);
        pass.dispatch_workgroups(groups, groups, 1);
    }
}

#[test]
fn entry_stirs_once_even_when_the_first_frame_spans_the_crossing() {
    let cut = WaterCut {
        entity: 7,
        min: -Vec2::ONE,
        max: Vec2::ONE,
        centre: Vec2::ZERO,
        half: Vec2::ONE,
        axis: Vec2::X,
        draft: Draft::even(Vec2::splat(2.0), 0.1),
        speed: -6.0,
        part: 0,
        through: Vec2::ZERO,
        rim: 0.0,
        level: 0.0,
        stir: None,
    };
    let mut wakes = WaterWakes {
        epoch: 2,
        dt: 1.0 / 60.0,
        ticks: vec![(40, vec![]), (41, vec![cut]), (42, vec![cut])],
        ..Default::default()
    };
    let speeds: Vec<_> = plan(None, &wakes)
        .steps
        .into_iter()
        .map(|(prev, now)| cuts_gpu(prev, now, Vec2::ZERO, wakes.dt).1[0][1])
        .collect();
    assert_eq!(speeds, [-6.0, 0.0]);
    assert!(plan(Some((2, 42)), &wakes).steps.is_empty());
    assert!(plan(Some((1, 40)), &wakes).steps.is_empty());
    wakes.ticks.remove(0);
    assert!(plan(None, &wakes).steps.is_empty());
    wakes.ticks[1].1.push(WaterCut { entity: 8, ..cut });
    let steps = plan(None, &wakes).steps;
    assert_eq!(steps.len(), 1);
    let hits = cuts_gpu(steps[0].0, steps[0].1, Vec2::ZERO, wakes.dt).1;
    assert_eq!([hits[0][1], hits[Draft::CELLS][1]], [0.0, -6.0]);
}
