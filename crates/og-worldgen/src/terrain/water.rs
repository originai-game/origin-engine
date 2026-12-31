//! The terrain's water: lakes where the ground holds water, rivers traced
//! down the drainage from where enough ground drains to them, their
//! channels carved, and the distance to water every material band reads.
//!
//! **Drainage.** One solve over the whole terrain ([`crate::hydrology`]),
//! the priority flood, D∞ directions and lakes erosion routes on too. A
//! lake is an 8-connected run of flooded samples at one spill level, kept
//! when at least `lake_depth` deep and `lake_area` wide; all of its water
//! leaves by its outlet, so a lake rivers run into gathers their water
//! where its own river starts.
//!
//! **Rivers.** A sample whose drainage (times a cell's area) reaches
//! `source` starts a river, and the river runs down the main receivers to
//! the sea, the edge, a lake or a larger river: at each confluence the
//! branch carrying more water goes on. A kept lake's outlet starts a river.
//! Along it the river widens and deepens with its catchment by the
//! hydraulic-geometry exponents of Leopold & Maddock (1953, *The Hydraulic
//! Geometry of Stream Channels*): width as `Q^0.5`, depth as `Q^0.4`, the
//! catchment's area standing for `Q`. Its current is Manning's,
//! `v = R^⅔ S^½ / n` (Chow, *Open-Channel Hydraulics*, 1959, §5-6), with
//! Jarrett's roughness on steep reaches, and where the Froude number
//! `v / √(g·d)` passes 1, the water breaks white. A reach as steep as a
//! step-pool channel drops in steps with pools between ([`step_pools`]):
//! falls where its risers are tall, chutes where they are low.
//!
//! **Centrelines.** The route's samples are eased and laid as a Catmull-Rom
//! curve through every one of them, then drawn into the valley floor: each
//! station moves across toward the lowest ground under the water, a few
//! passes eased between, so easing the lattice's steps never lifts a river
//! onto the spur of a bend. The water stands `freeboard` below the lowest
//! ground across its channel and never rises downstream. A tributary ends
//! on its river's waterline at its river's level, and a river enters and
//! leaves a lake at the lake's level where the lake's surface begins, each
//! running on a little under the other body's surface.
//!
//! **Falls.** Where the water drops steeper than 45° it leaves the lip as a
//! jet thrown level at the brink's speed (the brink's depth 0.715 of the
//! critical depth, Rouse 1936) and lands in its pool the ballistic range on,
//! `v·√(2H/g)`: the course runs from lip to foot in one step, the ground
//! under the jet is cut clear of it and its pool scoured as Veronese (1937)
//! found plunge pools scour, `1.9 H^0.225 q^0.54`.
//!
//! **Channels.** One profile per sample ([`Carve`]), shared by the water
//! stage and a tiled terrain's fine re-carve: a bowl bed meeting the
//! waterline at the river's width, each bank cut back until it meets the
//! ground, at about 35° through gentle ground and up to about 62° through
//! ground that stands steep itself, worn into scallops and slumps
//! ([`WEAR`]), and within a levee's width of the waterline the ground
//! raised to the water's level and up to `freeboard` over it where it lay
//! lower: the water never hangs over lower ground, and its edge always
//! meets rising ground. Under a fall's jet the bed is the pool's, up to the
//! wall under the lip, and the pool is scoured.
//!
//! Every number here is the stage's; IEEE `+ - * /`, `sqrt` and
//! comparisons only, in a fixed order, so every host gives the same bits.

use og_core::glam::Vec3;
use og_timeline::{Path, PathDesc, PathKind};

use super::falls::{self as asked, Fall, Fed, LEDGE};
use crate::hydrology::{Drainage, NONE};
use crate::spline;

/// The mean current of a river that fills its channel at its source (m/s):
/// with the channel's size there, the water its ground gives it.
const CURRENT: f32 = 1.0;

/// The water stage's numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    /// Square metres of ground draining to a sample before a river starts there.
    pub source: f32,
    /// A river's width at its source (m); it widens as `√` of its catchment.
    pub width: f32,
    /// The widest a river grows (m).
    pub max_width: f32,
    /// A river's depth at its source (m); it deepens as its catchment `^0.4`.
    pub depth: f32,
    /// The deepest a river grows (m).
    pub max_depth: f32,
    /// The bank's run from the water's edge to the ground at the source
    /// (m), growing with the width.
    pub bank: f32,
    /// How far the water stands below the lower ground across it (m).
    pub freeboard: f32,
    /// Manning's roughness `n` of the channel (s/m^⅓).
    pub roughness: f32,
    /// Headwater streams shorter than this are left out (m).
    pub min_length: f32,
    /// The shallowest basin kept as a lake, at its deepest (m).
    pub lake_depth: f32,
    /// The smallest basin kept as a lake (m²).
    pub lake_area: f32,
    /// Falls to have, each fed the water it lacks ([`asked`]).
    pub falls: Vec<Fall>,
}

impl Water {
    /// The depth of a river draining `ratio` times the ground of its source (m).
    pub(super) fn depth_at(&self, ratio: f32) -> f32 {
        // ratio^0.4 = (ratio²)^(1/5).
        (self.depth * root(ratio * ratio, 5)).min(self.max_depth)
    }

    /// The water of a river draining `area` m² of ground (m³/s).
    pub(super) fn flow(&self, area: f32) -> f32 {
        CURRENT * (2.0 / 3.0) * self.width * self.depth * (area / self.source)
    }
}

impl Default for Water {
    fn default() -> Self {
        Water {
            source: 20_000.0,
            width: 2.5,
            max_width: 40.0,
            depth: 0.5,
            max_depth: 4.0,
            bank: 3.0,
            freeboard: 0.35,
            roughness: 0.035,
            min_length: 40.0,
            lake_depth: 1.0,
            lake_area: 600.0,
            falls: Vec::new(),
        }
    }
}

/// One point of a river's centreline, in the lattice's frame (metres from
/// sample `[0, 0]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RiverPoint {
    pub x: f32,
    pub z: f32,
    /// The water's level (m).
    pub level: f32,
    /// The water's width at its waterline (m), where its surface meets the
    /// banks.
    pub width: f32,
    /// The water's depth over the bed mid-stream (m).
    pub depth: f32,
    /// The current mid-stream (m/s).
    pub speed: f32,
    /// How white the water breaks (0 to 1): its Froude number past 1.
    pub white: f32,
    /// Its cut banks, right and left looking downstream with z to the right
    /// of x.
    pub banks: [Bank; 2],
    /// The water it carries (m³/s): at `source` what fills its channel, a
    /// parabola's two thirds of width by depth, and from there on as the
    /// ground draining to it, stepping up where a tributary joins.
    pub flow: f32,
}

impl RiverPoint {
    /// How far past the waterline its banks are cut (m): the longer one's
    /// run.
    pub fn bank(&self) -> f32 {
        self.banks[0].run.max(self.banks[1].run)
    }
}

/// A river's cut bank on one side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bank {
    /// Metres from the waterline to where it meets the ground.
    pub run: f32,
    /// Its rise per metre.
    pub rise: f32,
}

/// One river from its source (or a lake's outlet) to its mouth: a corridor
/// whose section is its channel ([`Reach::section`]), widening and
/// deepening down its stations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    /// Its centreline from its source down.
    pub stations: Vec<RiverPoint>,
    /// Its waterline's width and its depth at its mouth (m).
    pub width: f32,
    pub depth: f32,
    /// The kept lake it leaves by that lake's outlet.
    pub from: Option<u32>,
}

impl Reach {
    /// The reach along `stations`, leaving lake `from`.
    pub fn new(stations: Vec<RiverPoint>, from: Option<u32>) -> Reach {
        let mouth = stations.last().copied().unwrap_or_default();
        Reach {
            width: mouth.width,
            depth: mouth.depth,
            stations,
            from,
        }
    }

    /// Its channel at station `j`, a corridor section laid under its water
    /// ([`Under::Shaped`](crate::corridor::Under::Shaped)): a bowl of two
    /// `bed` parts from its depth mid-stream to the waterline (the
    /// parabola `depth·(1 − u²)` at u = 0, 0.6 and 1), then a `bank` part
    /// a levee wide rising up to `rise` over the water, so the water never
    /// stands over lower ground beside it; past that the bank is cut as the
    /// station's longer one, and filled where the ground falls away. `small` is the stage's spacing,
    /// the narrowest a levee is.
    pub fn section(&self, j: usize, rise: f32, small: f32) -> crate::corridor::Section {
        channel(&self.stations[j], rise, small)
    }
}

/// How far past the waterline a channel `half` wide each way keeps the
/// ground up to its water (m).
fn levee(half: f32, small: f32) -> f32 {
    (2.0 * small).max(0.5 * half)
}

/// The channel section under `p` ([`Reach::section`]).
fn channel(p: &RiverPoint, rise: f32, small: f32) -> crate::corridor::Section {
    use crate::corridor::{Beside, On, Part, Section, Under};
    let half = (0.5 * p.width).max(1e-3);
    let levee = levee(half, small);
    let [a, b] = p.banks;
    let bank = if a.run > b.run { a } else { b };
    let part = |name: &str, width: f32, top: [f32; 2]| Part {
        name: name.into(),
        width,
        top,
        layer: None,
        on: On::All,
        beside: Beside::Any,
    };
    Section {
        parts: vec![
            part("bed", 0.6 * half, [-p.depth, -0.64 * p.depth]),
            part("bed", 0.4 * half, [-0.64 * p.depth, 0.0]),
            part("bank", levee, [0.0, (levee / BANK_RUN).min(rise)]),
        ],
        clearance: 0.0,
        under: Under::Shaped,
        cut: bank.rise,
        fill: LEVEE_FALL,
        reach: (bank.run - levee).max(0.0),
        round: small,
        lower: true,
        raise: true,
    }
}

/// A basin of still water at its spill level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lake {
    pub level: f32,
    /// Its surface (m²).
    pub area: f32,
    /// Its deepest point below the level (m).
    pub depth: f32,
    /// Where all its water leaves (lattice metres): its spill point, the
    /// pass at its level its river starts on; none where it spills off the
    /// terrain's edge or into the sea.
    pub outlet: Option<[f32; 2]>,
}

/// The rivers and lakes a water stage made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waters {
    /// Each river from its source down.
    pub rivers: Vec<Reach>,
    pub lakes: Vec<Lake>,
    /// Per sample: the lake it lies in, plus one (0: none).
    pub lake_map: Vec<u32>,
    pub columns: usize,
    pub rows: usize,
    pub cell: [f32; 2],
}

/// The water stage's outputs.
pub(super) struct Made {
    pub heights: Vec<f32>,
    pub waters: Waters,
    /// Metres from each sample to the nearest water (0 in it): a river,
    /// a lake or the sea.
    pub shore: Vec<f32>,
    /// The rivers' length (m along their centrelines).
    pub length: f32,
}

/// How far under a body a river's end that runs into it lies, so where the
/// two overlap the body's surface is the one seen (m); and the metres over
/// which it slips under, ending level with the body where it meets it.
const UNDER: f32 = 0.03;
const TUCK: f32 = 1.5;
/// Gravity (m/s²).
const G: f32 = 9.81;
/// The run per metre of rise of a bank cut through gentle ground: 1.4 m per
/// metre is about 35°, a soil bank's angle of repose.
pub(crate) const BANK_RUN: f32 = 1.4;
/// The rise per metre of a bank cut through rock (about 62°), and the rise
/// of the ground itself from which it is all rock (55°): soil lies on
/// nothing so steep.
const ROCK_RISE: f32 = 1.9;
const ROCK_GROUND: f32 = 1.43;
/// How a cut bank is worn: the metres from one scallop, slump or hump to the
/// next, and how far each goes back into the bank and out of it (m), on a bank
/// [`WEAR_RUN`] long or more.
const WEAR: [[f32; 2]; 3] = [[10.0, 2.6], [3.7, 0.9], [1.6, 0.3]];
const WEAR_RUN: f32 = 5.0;
/// The fall per metre of the ground a channel's levee is filled out to
/// where the ground beside it lies lower: 2 m per metre (about 63°), a
/// natural levee's steep outer face, so the fill stays near the water.
const LEVEE_FALL: f32 = 2.0;
/// The slowest and fastest current drawn (m/s): Manning's law has no
/// floor on a dead-flat reach, and above some 6 m/s natural channels
/// armour and widen rather than run faster.
const SPEED: [f32; 2] = [0.05, 6.0];
/// The lowest drop a river leaves as a fall (m): below it the water steps
/// and breaks white over the ledge instead of leaving it.
const FALL_DROP: f32 = 0.5;

/// Whether a river's course falls from one point to the next, `drop`
/// metres over a `run` across, as a fall: a jet leaving its lip. The water
/// stage lays each fall as one step from its lip to where its jet lands,
/// always nearer than the drop; every other step of a course is no steeper
/// than 45° or drops less than [`FALL_DROP`].
pub fn is_fall(drop: f32, run: f32) -> bool {
    drop >= FALL_DROP && drop >= run
}

/// `x^(1/n)` for `x ≥ 0` by Newton's method from a power of two, in IEEE
/// arithmetic only.
fn root(x: f32, n: u32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let e = ((x.to_bits() >> 23) & 0xff) as i32 - 127;
    let mut y = f32::from_bits(((e / n as i32 + 127) as u32) << 23);
    for _ in 0..40 {
        let mut p = 1.0f32;
        for _ in 0..n - 1 {
            p *= y;
        }
        y = ((n - 1) as f32 * y + x / p) / n as f32;
    }
    y
}

/// The ground at lattice metres `(x, z)`, clamped to the grid: on the
/// triangle the terrain draws there (`og_core::math::heightfield_triangle`),
/// so a level read off it is the level of the ground drawn.
fn sample(h: &[f32], cols: usize, rows: usize, cell: [f32; 2], x: f32, z: f32) -> f32 {
    let u = (x / cell[0]).clamp(0.0, (cols - 1) as f32);
    let v = (z / cell[1]).clamp(0.0, (rows - 1) as f32);
    let (c, r) = (
        (u.floor() as usize).min(cols - 2),
        (v.floor() as usize).min(rows - 2),
    );
    let at = |c: usize, r: usize| h[r * cols + c];
    let corners = [at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1)];
    og_core::math::heightfield_triangle(corners, u - c as f32, v - r as f32).0
}

/// How a traced route ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// At the terrain's edge (its last cell its own).
    Edge,
    /// In the sea at its last cell.
    Sea,
    /// In lake `k` at its last cell.
    Lake(usize),
    /// Into the river whose route owns its last cell.
    Join,
}

struct Route {
    cells: Vec<usize>,
    /// The lake it drains, when it starts at a lake's outlet.
    from: Option<usize>,
    end: End,
    /// The river it joins, for `End::Join`.
    target: Option<usize>,
}

/// Exact squared Euclidean distance in one dimension (Felzenszwalb &
/// Huttenlocher 2012): `f` the squared distances so far along a line of
/// samples `step` metres apart, written back as the lower envelope.
fn edt_line(f: &mut [f64], step: f64, v: &mut [usize], z: &mut [f64], d: &mut [f64]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let at = |q: usize| q as f64 * step;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + at(q) * at(q)) - (f[p] + at(p) * at(p))) / (2.0 * (at(q) - at(p)));
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                // k == 0 and the new parabola covers everything.
                v[0] = q;
                z[0] = f64::NEG_INFINITY;
                z[1] = f64::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f64::INFINITY;
            break;
        }
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < at(q) {
            k += 1;
        }
        let p = v[k];
        *out = (at(q) - at(p)) * (at(q) - at(p)) + f[p];
    }
    f.copy_from_slice(&d[..n]);
}

/// Metres from every sample to the nearest wet one (0 on it).
fn distance(wet: &[bool], cols: usize, rows: usize, cell: [f32; 2]) -> Vec<f32> {
    const FAR: f64 = 1.0e18;
    if !wet.iter().any(|&w| w) {
        return vec![1.0e6; wet.len()];
    }
    let mut f: Vec<f64> = wet.iter().map(|&w| if w { 0.0 } else { FAR }).collect();
    let m = cols.max(rows);
    let (mut v, mut z, mut d) = (vec![0; m], vec![0.0; m + 1], vec![0.0; m]);
    let mut line = vec![0.0f64; m];
    for c in 0..cols {
        for r in 0..rows {
            line[r] = f[r * cols + c];
        }
        edt_line(
            &mut line[..rows],
            f64::from(cell[1]),
            &mut v,
            &mut z,
            &mut d,
        );
        for r in 0..rows {
            f[r * cols + c] = line[r];
        }
    }
    for r in 0..rows {
        edt_line(
            &mut f[r * cols..(r + 1) * cols],
            f64::from(cell[0]),
            &mut v,
            &mut z,
            &mut d,
        );
    }
    f.iter()
        .map(|&x| (x.min(1.0e12).sqrt() as f32).min(1.0e6))
        .collect()
}

/// Smooths a polyline with `passes` of the (1, 2, 1) / 4 kernel, its ends fixed.
fn smooth(points: &mut [[f32; 2]], passes: u32) {
    let n = points.len();
    if n < 3 {
        return;
    }
    let mut next = points.to_vec();
    for _ in 0..passes {
        for i in 1..n - 1 {
            for k in 0..2 {
                next[i][k] = (points[i - 1][k] + 2.0 * points[i][k] + points[i + 1][k]) * 0.25;
            }
        }
        points[1..n - 1].copy_from_slice(&next[1..n - 1]);
    }
}

pub(super) fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    (dx * dx + dz * dz).sqrt()
}

/// One vertex of a river while it is built.
#[derive(Clone, Copy, Default)]
struct Vertex {
    at: [f32; 2],
    /// Metres down the curve from its source.
    along: f32,
    /// Half the water's width at the waterline (m).
    half: f32,
    depth: f32,
    level: f32,
    banks: [Bank; 2],
    flow: f32,
    /// A fall's lip or foot.
    fall: bool,
}

impl Vertex {
    fn lerp(a: &Vertex, b: &Vertex, t: f32) -> Vertex {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Vertex {
            at: [l(a.at[0], b.at[0]), l(a.at[1], b.at[1])],
            along: l(a.along, b.along),
            half: l(a.half, b.half),
            depth: l(a.depth, b.depth),
            level: l(a.level, b.level),
            banks: Bank::lerp(a.banks, b.banks, t),
            // A tributary's water comes all at once, where it joins.
            flow: if t < 1.0 { a.flow } else { b.flow },
            fall: false,
        }
    }
}

/// A river's vertices: a Catmull-Rom curve through every point of `at`,
/// laid as spline stations at most `step` apart, each with the width and
/// depth its catchment (`areas`, per point of `at`) gives by hydraulic
/// geometry, and at least 1.5 `step` wide: narrower, the spacing's samples
/// straddled the water and the ground stood through it.
fn stations(at: &[[f32; 2]], areas: &[f32], step: f32, p: &Water) -> Vec<Vertex> {
    let picked: Vec<Vec3> = at.iter().map(|a| Vec3::new(a[0], 0.0, a[1])).collect();
    let line = Path::new(PathDesc {
        points: picked,
        closed: false,
        kind: PathKind::CatmullRom,
        tension: 0.5,
    })
    .and_then(|path| {
        spline::Line::new(
            &path,
            &spline::Profile::default(),
            None,
            f64::from(step),
            &[],
        )
    });
    // The polyline's own length to each point, to read its catchment at a
    // station by how far down the river it is.
    let mut cum = vec![0.0f32; at.len()];
    for j in 1..at.len() {
        cum[j] = cum[j - 1] + dist(at[j - 1], at[j]);
    }
    let total = cum[at.len() - 1].max(1e-6);
    let vertex = |x: f32, z: f32, along: f32, share: f32| {
        let d = share * total;
        let j = cum.partition_point(|&c| c < d).min(at.len() - 1);
        let ratio = (areas[j] / p.source).max(0.25);
        Vertex {
            at: [x, z],
            along,
            // Never narrower than a channel the spacing can carve.
            half: (0.5 * (p.width * ratio.sqrt()).min(p.max_width)).max(0.75 * step),
            depth: p.depth_at(ratio),
            flow: p.flow(areas[j]),
            ..Default::default()
        }
    };
    match line {
        Ok(line) if line.stations.len() >= 2 => {
            let length = line.stations[line.stations.len() - 1].distance.max(1e-9);
            line.stations
                .iter()
                .map(|s| {
                    vertex(
                        s.at[0] as f32,
                        s.at[2] as f32,
                        s.distance as f32,
                        (s.distance / length) as f32,
                    )
                })
                .collect()
        }
        // Too short for a curve: the points as they are.
        _ => at
            .iter()
            .zip(&cum)
            .map(|(a, &c)| vertex(a[0], a[1], c, c / total))
            .collect(),
    }
}

/// Each vertex's unit tangent across the ground, from its neighbours.
fn tangent(line: &[Vertex], j: usize) -> [f32; 2] {
    let (a, b) = (
        line[j.saturating_sub(1)].at,
        line[(j + 1).min(line.len() - 1)].at,
    );
    let l = dist(a, b).max(1e-6);
    [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
}

/// Draws a centreline into its valley's floor: each vertex but the ends
/// moves across, at most its half width and a sample, to the lowest ground
/// within that reach, the moves eased along over three passes so the line
/// stays a curve. Eased off the lattice's steps alone, a bend's line cut
/// across its inside spur, and the water stood on the spur above its floor.
fn valley_floor(line: &mut [Vertex], h: &[f32], cols: usize, rows: usize, cell: [f32; 2]) {
    let m = line.len();
    if m < 3 {
        return;
    }
    let small = cell[0].min(cell[1]);
    let mut shift = vec![0.0f32; m];
    let normals: Vec<[f32; 2]> = (0..m)
        .map(|j| {
            let t = tangent(line, j);
            [-t[1], t[0]]
        })
        .collect();
    for j in 1..m - 1 {
        let v = line[j];
        let reach = v.half + small;
        let steps = ((reach / (0.5 * small)).ceil() as i32).max(1);
        let mut best = (f32::MAX, 0.0f32);
        for s in -steps..=steps {
            let o = reach * s as f32 / steps as f32;
            // The centre wins a tie.
            let g = sample(
                h,
                cols,
                rows,
                cell,
                v.at[0] + normals[j][0] * o,
                v.at[1] + normals[j][1] * o,
            ) + 1e-4 * o.abs();
            if g < best.0 {
                best = (g, o);
            }
        }
        shift[j] = best.1;
    }
    let mut next = shift.clone();
    for _ in 0..3 {
        for j in 1..m - 1 {
            next[j] = (shift[j - 1] + 2.0 * shift[j] + shift[j + 1]) * 0.25;
        }
        shift.copy_from_slice(&next);
    }
    for j in 1..m - 1 {
        line[j].at[0] += normals[j][0] * shift[j];
        line[j].at[1] += normals[j][1] * shift[j];
    }
    remeasure(line);
}

/// The vertices of `line` at least `gap` metres from the last kept one,
/// and its last: drawn into the valley floor, a bend's stations gathered
/// onto the same low ground a few centimetres apart.
fn respace(line: Vec<Vertex>, gap: f32) -> Vec<Vertex> {
    let m = line.len();
    let mut out: Vec<Vertex> = Vec::with_capacity(m);
    for (j, v) in line.into_iter().enumerate() {
        match out.last() {
            Some(l) if j + 1 < m && dist(l.at, v.at) < gap => {}
            Some(l) if j + 1 == m && out.len() > 1 && dist(l.at, v.at) < gap => {
                *out.last_mut().expect("a vertex") = v;
            }
            _ => out.push(v),
        }
    }
    remeasure(&mut out);
    out
}

/// How far down the course (in widths) a loop is cut off at its neck, and
/// the tightest bend a channel takes, its radius in widths: no tighter than
/// one width, where its inner bank would cross over itself (a river's bends
/// run some two to three widths, Leopold & Wolman 1960).
const LOOP_REACH: f32 = 8.0;
const BEND: f32 = 1.0;

/// A centreline no channel can fold over: a loop whose two legs come
/// within a width of each other is cut off at its neck (on a terrace's flat
/// bench the floor's lowest line wandered out and back, legs a few metres
/// apart under a channel ten wide, and the surface lay over itself in
/// shards), and its bends eased ([`ease_bends`]).
fn untangle(line: Vec<Vertex>) -> Vec<Vertex> {
    let m = line.len();
    if m < 3 {
        return line;
    }
    let mut out: Vec<Vertex> = Vec::with_capacity(m);
    let mut j = 0;
    while j < m {
        out.push(line[j]);
        let width = 2.0 * line[j].half;
        let neck = (j + 2..m)
            .take_while(|&k| line[k].along - line[j].along <= LOOP_REACH * width)
            .filter(|&k| {
                let d = dist(line[j].at, line[k].at);
                d < width && line[k].along - line[j].along > 2.0 * d.max(1e-3)
            })
            .last();
        j = neck.unwrap_or(j + 1);
    }
    remeasure(&mut out);
    ease_bends(&mut out);
    out
}

/// Slides each lip of `line` along its brink, half a river's width at most, to
/// where the course from a width above it to the foot runs straight over: the
/// ledge a river was led to lies wherever the lattice has it, and water that
/// swerves to it leaves askew of the wall it falls down. Only as far as the
/// `ground` there stands as high and falls away as soon.
fn face_falls(line: &mut [Vertex], ground: impl Fn(f32, f32) -> f32) {
    for j in 1..line.len().saturating_sub(1) {
        let (lip, foot) = (line[j], line[j + 1]);
        if !(lip.fall && is_fall(lip.level - foot.level, dist(lip.at, foot.at))) {
            continue;
        }
        let from = lip.along - 2.0 * lip.half;
        let up = line[..j].partition_point(|v| v.along < from).min(j - 1);
        // Not past the foot of a fall above it.
        let up = (up..j).rev().take_while(|&i| !line[i].fall).last();
        let Some(up) = up.map(|i| line[i].at) else {
            continue;
        };
        let flow = [foot.at[0] - up[0], foot.at[1] - up[1]];
        let long = dist(up, foot.at).max(1e-6);
        let across = [flow[1] / long, -flow[0] / long];
        let off = (up[0] - lip.at[0]) * across[0] + (up[1] - lip.at[1]) * across[1];
        let off = off.clamp(-lip.half, lip.half);
        // The ground at the lip, and under the jet half way to its foot.
        let stands = |off: f32| {
            let at = [0, 1].map(|k| lip.at[k] + across[k] * off);
            let under = [0, 1].map(|k| 0.5 * (at[k] + foot.at[k]));
            (at, ground(at[0], at[1]), ground(under[0], under[1]))
        };
        let (_, brink, below) = stands(0.0);
        let slack = 0.1 * (lip.level - foot.level);
        let slid = (1..=4u8).rev().map(|k| stands(off * 0.25 * f32::from(k)));
        let fits = |s: &([f32; 2], f32, f32)| s.1 >= brink - slack && s.2 <= below + slack;
        if let Some((at, ..)) = { slid }.find(fits) {
            line[j].at = at;
        }
    }
    remeasure(line);
}

/// Eases every bend of `line` tighter than [`BEND`] widths out over a
/// width either side, its ends and its falls' lips and feet held where
/// they are (a fall's foot lies where its jet lands, and the course leaving
/// its pool turns from the jet's heading over a width, not at the foot).
fn ease_bends(line: &mut [Vertex]) {
    let m = line.len();
    for _ in 0..8 {
        // The bend at each vertex: its radius over half a width either side.
        let tight: Vec<bool> = (0..m)
            .map(|j| {
                if j == 0 || j + 1 == m {
                    return false;
                }
                let (v, half) = (line[j].along, line[j].half);
                let i0 = line.partition_point(|p| p.along < v - half).min(j - 1);
                let i1 = line
                    .partition_point(|p| p.along <= v + half)
                    .clamp(j + 1, m - 1);
                let dir = |a: [f32; 2], b: [f32; 2]| {
                    let l = dist(a, b).max(1e-6);
                    [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
                };
                let (a, b) = (dir(line[i0].at, line[j].at), dir(line[j].at, line[i1].at));
                let turn =
                    og_core::math::atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])
                        .abs();
                (line[i1].along - line[i0].along) < turn * BEND * 2.0 * half
            })
            .collect();
        if !tight.contains(&true) {
            break;
        }
        // Each vertex within a width of a tight one moves to the mean of
        // the line within a width of it.
        let eased: Vec<[f32; 2]> = (0..m)
            .map(|j| {
                let w = 2.0 * line[j].half;
                let (lo, hi) = (
                    line.partition_point(|p| p.along < line[j].along - w),
                    line.partition_point(|p| p.along <= line[j].along + w),
                );
                if j == 0 || j + 1 == m || line[j].fall || !tight[lo..hi].contains(&true) {
                    return line[j].at;
                }
                let n = (hi - lo) as f32;
                let s = line[lo..hi]
                    .iter()
                    .fold([0.0, 0.0], |s, p| [s[0] + p.at[0], s[1] + p.at[1]]);
                [s[0] / n, s[1] / n]
            })
            .collect();
        for (v, at) in line.iter_mut().zip(eased) {
            v.at = at;
        }
        remeasure(line);
    }
}

fn remeasure(line: &mut [Vertex]) {
    for j in 1..line.len() {
        line[j].along = line[j - 1].along + dist(line[j - 1].at, line[j].at);
    }
}

/// Manning's mid-stream speed of a channel `width` × `depth` falling
/// `slope` (m/m), with Jarrett's (1984) roughness on steep streams, which
/// lose their head to steps, boulders and pools: n = 0.39 S^0.38 R^-0.16
/// (here S^⅜ R^-⅙), the channel's own roughness the least.
fn manning(width: f32, depth: f32, slope: f32, roughness: f32) -> f32 {
    let slope = slope.max(1.0e-4);
    let hydraulic = width * depth / (width + 2.0 * depth).max(1e-6);
    let s38 = {
        let e = slope.sqrt().sqrt().sqrt();
        e * e * e
    };
    let n = roughness.max(0.39 * s38 / root(hydraulic.sqrt(), 3).max(1e-3));
    (root(hydraulic * hydraulic, 3) * slope.sqrt() / n).clamp(SPEED[0], SPEED[1])
}

/// The water's slope around vertex `j`, over `k` vertices either way.
fn slope_at(line: &[Vertex], j: usize, k: usize) -> f32 {
    let (u, w) = (j.saturating_sub(k), (j + k).min(line.len() - 1));
    let run = (line[w].along - line[u].along).max(1e-3);
    (line[u].level - line[w].level) / run
}

/// `x^(a/b)` for `x ≥ 0`: the `b`th root, `a` times over.
fn power(x: f32, a: u32, b: u32) -> f32 {
    let r = root(x, b);
    (0..a).fold(1.0, |p, _| p * r)
}

/// The mean over a lip's width of the water going over a metre of it, over
/// mid-stream's (og-env's river sends its flow over a lip by the same).
const LIP_SHARE: f32 = 0.826;

/// How far the jet of water leaves its `lip` before it falls `drop` metres
/// (m): thrown level at the brink's speed (the brink stands at 0.715 of the
/// critical depth, Rouse 1936, so the water leaves it at `q / 0.715 y_c`),
/// over `√(2 H / g)` of free fall. It is the water the river carries that
/// flies, over the lip at its critical depth; a channel shallower than that
/// takes it runs over at its own depth and `speed` m/s. Short of the drop by
/// a hundredth: a fall is steeper than 45° lip to foot ([`is_fall`]),
/// wherever in the world its points are rounded.
fn jet_range(lip: &Vertex, speed: f32, drop: f32) -> f32 {
    let critical = |q: f32| root(q * q / G, 3);
    let carried = lip.flow / (LIP_SHARE * 2.0 * lip.half);
    let q = if carried > 0.0 && 1.5 * critical(carried) < lip.depth {
        carried
    } else {
        speed * lip.depth
    };
    let critical = critical(q);
    let brink = if critical > 0.0 {
        q / (0.715 * critical).min(lip.depth)
    } else {
        speed
    };
    let most = 0.99 * drop;
    (brink * (2.0 * drop / G).sqrt()).clamp(0.25f32.min(most), most)
}

/// The depth a plunging jet scours below its pool's surface (m): Veronese
/// (1937), `1.9 H^0.225 q^0.54`, `q` the discharge per metre of width.
fn scour(drop: f32, q: f32) -> f32 {
    1.9 * power(drop, 9, 40) * power(q, 27, 50)
}

/// The steepest reach still read as plane bed (Montgomery & Buffington
/// 1997: step-pool channels from some 3 %); and the reach over which a
/// step-pool's slope is taken, in widths.
const STEP_SLOPE: f32 = 0.03;
const STEP_REACH: f32 = 3.0;

/// A steep stream's course as the steps and pools it drops its head in.
/// Above [`STEP_SLOPE`] a channel does not run as a continuous chute: it
/// steps, with still pools between (Montgomery & Buffington 1997), a
/// wavelength apart that shortens with the slope (Chin 1999: L ∝ S^-1.2).
/// A pool takes one to four widths (Grant, Swanson & Wolman 1990), most of
/// them near one and a few near four: where steps would crowd closer, a long
/// pool gathers the head of several at one lip, among short ones that keep
/// their own. Taken evenly from one to four, every step of a gentle stream
/// was a fall of much the same height. Each pool is level at its step's lip,
/// and the water drops from it to the next pool: over a riser [`FALL_DROP`] or
/// taller as a fall ([`falls`] lays its jet), over a lower one down a chute
/// `1.5 H` long. The water is only ever lowered, so it stays under the
/// banks and never rises downstream; a pool that would reach over a drop
/// steeper than 45° is not laid, which leaves that drop to stand as its own
/// fall.
fn step_pools(line: &[Vertex], river: u64) -> Vec<Vertex> {
    let m = line.len();
    if m < 3 {
        return line.to_vec();
    }
    let along: Vec<f32> = line.iter().map(|v| v.along).collect();
    // The line between its vertices at `a` metres down it.
    let at = |a: f32| {
        let j = along.partition_point(|&x| x <= a).clamp(1, m - 1);
        let t = (a - along[j - 1]) / (along[j] - along[j - 1]).max(1e-6);
        Vertex::lerp(&line[j - 1], &line[j], t.clamp(0.0, 1.0))
    };
    let slope = |j: usize| {
        let half = 0.5 * STEP_REACH * 2.0 * line[j].half;
        let (a, b) = (at(along[j] - half), at(along[j] + half));
        let run = b.along - a.along;
        if run > 1e-3 {
            ((a.level - b.level) / run).max(0.0)
        } else {
            0.0
        }
    };
    let steep = |a: f32, b: f32| {
        (0..m - 1).any(|j| {
            along[j + 1] > a
                && along[j] < b
                && line[j].level - line[j + 1].level > dist(line[j].at, line[j + 1].at)
        })
    };
    // Each step: where its pool begins, its lip, and the riser's run.
    let mut lips: Vec<[f32; 3]> = Vec::new();
    let (mut from, mut k) = (along[0], 0u64);
    let mut j = 0;
    while j < m {
        let s = slope(j);
        let h = og_core::hash::mix64(river.wrapping_mul(og_core::hash::GOLDEN64) ^ k);
        let u = og_core::hash::unit24_of64(h);
        let spacing = (0.12 / s.max(STEP_SLOPE)) * (0.7 + 0.6 * u);
        let gap = 2.0 * line[j].half * spacing.max(1.0 + 3.0 * u * u * u);
        k += 1;
        let lip = from + gap;
        if lip >= along[m - 1] {
            break;
        }
        if s > STEP_SLOPE && !steep(from, lip + 1.0) && lip + 1.0 < along[m - 1] {
            lips.push([from, lip, 0.0]);
        }
        from = lip;
        while j < m && along[j] < from {
            j += 1;
        }
    }
    if lips.is_empty() {
        return line.to_vec();
    }
    // Each riser's run from its height: down to the next pool where one
    // follows on, else to the course as it was.
    for i in 0..lips.len() {
        let next = match lips.get(i + 1) {
            Some(n) if n[0] == lips[i][1] => at(n[1]).level,
            _ => at(lips[i][1]).level,
        };
        let drop = at(lips[i][1]).level - next;
        lips[i][2] = if drop >= FALL_DROP {
            0.05 * drop
        } else {
            (1.5 * drop).max(0.01)
        };
    }
    // The level the steps leave at `a`: its pool's, or down its riser.
    let pooled = |a: f32| {
        lips.iter()
            .find(|l| a > l[0] && a <= l[1])
            .map_or(at(a).level, |l| at(l[1]).level)
    };
    let level = |a: f32| match lips.iter().find(|l| a > l[1] && a < l[1] + l[2]) {
        Some(l) => {
            let (top, low) = (pooled(l[1]), pooled(l[1] + l[2]));
            top + (low - top) * (a - l[1]) / l[2].max(1e-6)
        }
        None => pooled(a),
    };
    let mut out: Vec<Vertex> = line
        .iter()
        .copied()
        .filter(|v| !lips.iter().any(|l| v.along > l[1] && v.along < l[1] + l[2]))
        .chain(lips.iter().flat_map(|l| [at(l[1]), at(l[1] + l[2])]))
        .collect();
    out.sort_by(|a, b| a.along.total_cmp(&b.along));
    out.dedup_by(|b, a| b.along - a.along < 1e-3);
    let mut last = f32::MAX;
    for v in out.iter_mut() {
        v.level = level(v.along).min(at(v.along).level).min(last);
        last = v.level;
    }
    out
}

/// Each drop of the water steeper than 45° that falls [`FALL_DROP`] or more
/// in one run of steep vertices becomes one fall: its lip, then the point
/// its jet lands ([`jet_range`] on, at the level below the drop), the
/// vertices between dropped. Every other steep run drops less than a fall
/// at each vertex, so [`is_fall`] names exactly these.
fn falls(line: &[Vertex], p: &Water) -> Vec<Vertex> {
    let m = line.len();
    let steep = |a: usize| line[a].level - line[a + 1].level > dist(line[a].at, line[a + 1].at);
    let mut out = Vec::with_capacity(m);
    let mut j = 0;
    while j < m {
        out.push(line[j]);
        if j + 1 < m && steep(j) {
            let mut b = j + 1;
            while b + 1 < m && steep(b) {
                b += 1;
            }
            let lip = line[j];
            let k =
                ((2.0 * lip.half / dist(lip.at, line[j + 1].at).max(1e-3)).ceil() as usize).max(2);
            let up = slope_at(&line[..=j], j, k).max(0.0);
            let speed = manning(2.0 * lip.half, lip.depth, up, p.roughness);
            // A steep run starting under the jet or within half a width of
            // where it lands joins the fall: the water leaves the lip once
            // (left a step of its own, a fall over a terrace's riser landed
            // on its foot's last metre and fell again, a second white band).
            let (drop, landing) = loop {
                let drop = lip.level - line[b].level;
                let landing = lip.along + jet_range(&lip, speed, drop);
                let reach = landing + lip.half.max(0.5);
                match (b..m - 1).find(|&a| line[a].along > reach || steep(a)) {
                    Some(a) if line[a].along <= reach => {
                        b = a + 1;
                        while b + 1 < m && steep(b) {
                            b += 1;
                        }
                    }
                    _ => break (drop, landing),
                }
            };
            if drop >= FALL_DROP {
                // The vertex the jet lands at, between two of the line's: over
                // a slope longer than it flies, in the pool cut into it.
                let next = (j + 1..m).find(|&i| line[i].along > landing);
                let foot = match next {
                    Some(i) => {
                        let (a, c) = (&line[i - 1], &line[i]);
                        let t = (landing - a.along) / (c.along - a.along).max(1e-6);
                        let mut v = Vertex::lerp(a, c, t);
                        v.level = v.level.min(line[b].level);
                        v
                    }
                    None => line[m - 1],
                };
                // The foot stays on the course where the jet lands: moved
                // onto the straight line from the lip, the course doubled
                // back at the next vertex and its surface folded over the
                // pool in shards.
                let mut foot = foot;
                // The pool its floods scour, never deeper than the fall: they
                // fill the channel.
                let q = speed * lip.depth;
                foot.depth = foot.depth.max(scour(drop, q).min(drop));
                foot.fall = true;
                out.last_mut().expect("the lip").fall = true;
                out.push(foot);
                // Past the landing, a vertex too close to it is dropped.
                j = match next {
                    Some(i) if i < b => b,
                    Some(i) if dist(line[i].at, foot.at) > 0.25 => i,
                    Some(i) => i + 1,
                    None => m,
                };
                continue;
            }
        }
        j += 1;
    }
    remeasure(&mut out);
    out
}

/// Whether the water of `line` reaches to within `gap` metres of `lip` and
/// stands lower there.
fn lies_by(line: &[Vertex], lip: &Vertex, gap: f32) -> bool {
    line.windows(2).any(|w| {
        let [a, b] = [w[0].at, w[1].at];
        let run = [b[0] - a[0], b[1] - a[1]];
        let along = (lip.at[0] - a[0]) * run[0] + (lip.at[1] - a[1]) * run[1];
        let long = (run[0] * run[0] + run[1] * run[1]).max(1e-6);
        let v = Vertex::lerp(&w[0], &w[1], (along / long).clamp(0.0, 1.0));
        v.level < lip.level && dist(v.at, lip.at) <= v.half + gap
    })
}

/// River `k`, beginning with a fall into lower water already round its lip,
/// another river's within `gap` metres or a lake's (`lakes_by`), begins at the
/// foot: no water comes to that lip. With none by it, it is a spring that
/// leaves the rock there and keeps its fall.
fn begin_in_water(
    lines: &mut [Vec<Vertex>],
    k: usize,
    gap: f32,
    lakes_by: impl Fn(&Vertex) -> bool,
) {
    let [lip, foot, _, ..] = lines[k][..] else {
        return;
    };
    let mut others = lines.iter().enumerate().filter(|(j, _)| *j != k);
    if lip.fall && foot.fall && (others.any(|(_, l)| lies_by(l, &lip, gap)) || lakes_by(&lip)) {
        let line = &mut lines[k];
        line.remove(0);
        line[0].depth = line[1].depth;
        remeasure(line);
    }
}

/// Lowers the levels within `run` metres of the line's start (`from`) or
/// end toward `level - UNDER`, so the river slips under the body it leaves
/// or enters: level with it `run` metres off, under it at the end.
fn tuck(line: &mut [Vertex], level: f32, run: f32, from: bool) {
    let m = line.len();
    let total = line[m - 1].along;
    for v in line.iter_mut() {
        let d = if from { v.along } else { total - v.along };
        if d < run {
            v.level = v.level.min(level - UNDER * (1.0 - d / run.max(1e-6)));
        }
    }
}

impl Bank {
    fn lerp(a: [Bank; 2], b: [Bank; 2], t: f32) -> [Bank; 2] {
        [0, 1].map(|k| Bank {
            run: a[k].run + (b[k].run - a[k].run) * t,
            rise: a[k].rise + (b[k].rise - a[k].rise) * t,
        })
    }

    /// Metres past the waterline it lets go of the ground by: past its run,
    /// where it met it, over a sample's width and more the longer it is.
    fn end(&self, small: f32) -> f32 {
        self.run + self.fade(small)
    }

    fn fade(&self, small: f32) -> f32 {
        (2.0 * small).max(0.35 * self.run)
    }
}

/// Sets the banks of a river's `line`: each side cut back until it meets the
/// `ground`, no shorter than `least` answers for its vertex. Its rise is the
/// mean of what the ground it goes through stands at, soil's or rock's; both
/// are evened along the course between one fall and the next, so a bank
/// neither flutes nor carries over a fall.
fn cut_banks(
    line: &mut [Vertex],
    small: f32,
    ground: impl Fn(f32, f32) -> f32,
    least: impl Fn(&Vertex) -> f32,
) {
    let m = line.len();
    let soil = 1.0 / BANK_RUN;
    // The metres to where a bank meets the ground and its height there,
    // `rise` its rise given the steepest the ground has risen till there.
    let meet = |line: &[Vertex], j: usize, side: f32, rise: &dyn Fn(f32) -> f32| {
        let (v, t) = (line[j], tangent(line, j));
        let at = |o: f32| {
            let o = side * (v.half + o);
            ground(v.at[0] - t[1] * o, v.at[1] + t[0] * o)
        };
        let (mut out, mut top, mut before) = (0.0, v.level, at(0.0));
        let mut steepest = f32::MIN;
        // Past the lattice the ground is level, so every bank meets it.
        loop {
            // The first step is the rounded toe's, half as high.
            let step = if out == 0.0 { 0.5 * small } else { small };
            out += small;
            let g = at(out);
            // Behind a rock face the bank is still in the rock.
            steepest = steepest.max(g - before);
            top += step * rise(steepest / small);
            if g <= top {
                return (out, top - v.level);
            }
            before = g;
        }
    };
    let falls: Vec<bool> = line
        .windows(2)
        .map(|w| is_fall(w[0].level - w[1].level, dist(w[0].at, w[1].at)))
        .collect();
    // The vertices within two samples of each along the course, no fall
    // between.
    let near: Vec<std::ops::Range<usize>> = (0..m)
        .map(|j| {
            let close = |i: usize| (line[i].along - line[j].along).abs() <= 2.0 * small;
            let a = (0..j).rev().take_while(|&i| close(i) && !falls[i]).last();
            let b = (j + 1..m).take_while(|&i| close(i) && !falls[i - 1]).last();
            a.unwrap_or(j)..b.unwrap_or(j) + 1
        })
        .collect();
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let natural = |ground: f32| {
            let rock = smoothstep((ground - soil) / (ROCK_GROUND - soil));
            soil + (ROCK_RISE - soil) * rock
        };
        let met: Vec<(f32, f32)> = (0..m).map(|j| meet(line, j, side, &natural)).collect();
        let rises: Vec<f32> = (met.iter())
            .map(|(run, up)| up / (run - 0.5 * small))
            .collect();
        let rises: Vec<f32> = near
            .iter()
            .map(|r| rises[r.clone()].iter().sum::<f32>() / r.len() as f32)
            .collect();
        // Under a valley side about as steep as that mean, a bank would run on
        // and on just below the ground and plane the hill off: it stands
        // steeper the more it cuts past where it met the ground.
        let rises: Vec<f32> = (0..m)
            .map(|j| {
                let up = meet(line, j, side, &|_| rises[j]).1;
                let past = smoothstep(up / met[j].1.max(small) - 1.0);
                rises[j] + (ROCK_RISE - rises[j]).max(0.0) * past
            })
            .collect();
        let rises: Vec<f32> = (near.iter())
            .map(|r| rises[r.clone()].iter().copied().fold(0.0, f32::max))
            .collect();
        let runs: Vec<f32> = (0..m)
            .map(|j| meet(line, j, side, &|_| rises[j]).0.max(least(&line[j])))
            .collect();
        for (j, r) in near.iter().enumerate() {
            line[j].banks[k] = Bank {
                run: runs[r.clone()].iter().copied().fold(0.0, f32::max),
                rise: rises[j],
            };
        }
    }
}

/// One segment of a river's channel, between two of its points.
#[derive(Clone, Copy, Debug)]
struct Segment {
    ends: [[f32; 2]; 2],
    points: [RiverPoint; 2],
    /// The river it is of, and its stretch between two falls (a fall is one
    /// of its own), counted over all of them.
    river: usize,
    stretch: usize,
    fall: bool,
    /// The metres from its centreline within which it can be the nearest
    /// one to ground a bank of its river is cut over.
    near: f32,
}

impl Segment {
    /// How far down it the nearest point to `(x, z)` lies (0 to 1), the
    /// metres to it, and those `(x, z)` lies past its end along it.
    fn nearest(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let [a, e] = self.ends;
        let (dx, dz) = (e[0] - a[0], e[1] - a[1]);
        let l2 = dx * dx + dz * dz;
        let along = if l2 > 0.0 {
            ((x - a[0]) * dx + (z - a[1]) * dz) / l2
        } else {
            0.0
        };
        let t = along.clamp(0.0, 1.0);
        let (px, pz) = (a[0] + dx * t - x, a[1] + dz * t - z);
        (t, (px * px + pz * pz).sqrt(), (along - t).abs() * l2.sqrt())
    }

    /// Its channel `t` of the way down it. Under a fall's jet it is the pool's:
    /// a bed running down from the lip would stand before the wall behind it.
    /// Behind the lip it is the lip's, where a river may begin.
    fn at(&self, t: f32) -> RiverPoint {
        let [p, q] = self.points;
        if self.fall && t > 0.0 {
            return q;
        }
        let lerp = |u: f32, v: f32| u + (v - u) * t;
        RiverPoint {
            level: lerp(p.level, q.level),
            width: lerp(p.width, q.width),
            depth: lerp(p.depth, q.depth),
            banks: Bank::lerp(p.banks, q.banks, t),
            ..p
        }
    }
}

/// The rivers' channels as one profile per sample ([`Carve::at`]), each
/// the cross-section of its reach's corridor ([`Reach::section`]) graded
/// by the corridor's own rules ([`crate::corridor::Section`]: its shaped
/// bed, its rounded cut and fill banks and their fade past the reach).
/// The water stage carves its heights with it, and a tiled terrain's
/// detail level carves its fine samples with the same channels, so the two
/// agree wherever they both stand.
#[derive(Clone, Debug, Default)]
pub(crate) struct Carve {
    segments: Vec<Segment>,
    /// The levee's height over the water (m): the freeboard.
    rise: f32,
    /// The water stage's spacing (m).
    small: f32,
    /// A grid of bins over the segments' reach, each listing the segments
    /// that reach into it, in order.
    bin: f32,
    origin: [f32; 2],
    size: [usize; 2],
    start: Vec<u32>,
    items: Vec<u32>,
}

/// What [`Carve::at`] finds at a point: the ground there and the metres
/// to the nearest waterline (negative under the water; infinite past every
/// channel's reach), and the least metres past a river's bed: its water and
/// [`BESIDE`] of its width past each waterline (infinite past every hold).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Carved {
    pub height: f32,
    pub edge: f32,
    pub past_bed: f32,
}

/// The share of a river's width past each waterline that is still its bed:
/// the surface laid over it reads the ground there.
const BESIDE: f32 = 0.25;
/// The share of a pool's half width, in from its edge, that gives way to the
/// higher water its course runs along beside it: the rest carries the river.
const GIVES: f32 = 0.25;
/// Metres past a river's bed the detail steps' hold fades out over.
pub(crate) const BANK_HOLD: f32 = 4.0;

impl Carve {
    /// The channels of `rivers`, their levees `rise` metres over the water;
    /// `small` is the water stage's spacing, the finest a bank fades over.
    pub fn new(rivers: &[Reach], rise: f32, small: f32) -> Carve {
        let mut segments: Vec<Segment> = Vec::new();
        let mut stretch = 0;
        for (river, reach) in rivers.iter().enumerate() {
            stretch += 1;
            let first = segments.len();
            for w in reach.stations.windows(2) {
                let ends = [[w[0].x, w[0].z], [w[1].x, w[1].z]];
                let fall = is_fall(w[0].level - w[1].level, dist(ends[0], ends[1]));
                stretch += usize::from(fall);
                let reach = |p: &RiverPoint| {
                    0.5 * p.width + p.banks[0].end(small).max(p.banks[1].end(small))
                };
                segments.push(Segment {
                    ends,
                    points: [w[0], w[1]],
                    river,
                    stretch,
                    fall,
                    near: reach(&w[0]).max(reach(&w[1])),
                });
                stretch += usize::from(fall);
            }
            // Ground a bank reaches may lie nearer to a segment twice as far
            // off, which has to be found there.
            let own: Vec<f32> = segments[first..].iter().map(|s| s.near).collect();
            for (k, reach) in own.iter().enumerate() {
                let from = segments[first + k].ends[0];
                for s in &mut segments[first..] {
                    if dist(s.ends[0], from) <= 2.0 * *reach {
                        s.near = s.near.max(*reach);
                    }
                }
            }
        }
        let mut c = Carve {
            segments,
            rise,
            small,
            bin: 32.0f32.max(4.0 * small),
            ..Default::default()
        };
        c.index();
        c
    }

    /// The stretch of a river whose bed and banks shape a point, of the
    /// segments near it: the nearest, whose water runs there. But a course
    /// that turns back by its fall runs along over its own pool, and the
    /// pool's edge gives way ([`GIVES`]) to the ground the higher water, and
    /// the levee beside it, stands on.
    fn stretch<'a>(
        &self,
        near: impl Iterator<Item = (&'a Segment, f32, f32, f32)> + Clone,
    ) -> Option<usize> {
        let half = |s: &Segment, t: f32| {
            0.5 * (s.points[0].width + (s.points[1].width - s.points[0].width) * t)
        };
        let level =
            |s: &Segment, t: f32| s.points[0].level + (s.points[1].level - s.points[0].level) * t;
        let (s, t, d, _) = near.clone().min_by(|a, b| a.2.total_cmp(&b.2))?;
        if d < (1.0 - GIVES) * half(s, t) {
            return Some(s.stretch);
        }
        near.filter(|(s, t, d, past)| {
            let half = half(s, *t);
            !s.fall && *past <= 0.0 && *d <= half + levee(half, self.small)
        })
        .max_by(|a, b| level(a.0, a.1).total_cmp(&level(b.0, b.1)))
        .map_or(Some(s.stretch), |(s, ..)| Some(s.stretch))
    }

    /// The metres from its centreline a segment reaches, at most: its levees
    /// and their fill, or its banks and their fade.
    fn reach(&self, s: &Segment) -> f32 {
        let half = 0.5 * s.points[0].width.max(s.points[1].width);
        s.near.max(half + 2.0 * levee(half, self.small))
    }

    /// The metres from its centreline a segment holds the ground, at most:
    /// its bed, a cell's diagonal and the hold's fade.
    fn held(&self, s: &Segment) -> f32 {
        let width = s.points[0].width.max(s.points[1].width);
        (0.5 + BESIDE) * width + std::f32::consts::SQRT_2 * self.small + BANK_HOLD
    }

    fn index(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        let bounds: Vec<[f32; 4]> = self
            .segments
            .iter()
            .map(|s| {
                let r = self.reach(s).max(self.held(s));
                let [a, b] = s.ends;
                [
                    a[0].min(b[0]) - r,
                    a[1].min(b[1]) - r,
                    a[0].max(b[0]) + r,
                    a[1].max(b[1]) + r,
                ]
            })
            .collect();
        let lo = |k: usize| bounds.iter().map(|b| b[k]).fold(f32::MAX, f32::min);
        let hi = |k: usize| bounds.iter().map(|b| b[k]).fold(f32::MIN, f32::max);
        self.origin = [lo(0), lo(1)];
        self.size = [
            ((hi(2) - lo(0)) / self.bin) as usize + 1,
            ((hi(3) - lo(1)) / self.bin) as usize + 1,
        ];
        let cells = self.size[0] * self.size[1];
        let range = |b: &[f32; 4]| {
            let at = |v: f32, o: f32, n: usize| (((v - o) / self.bin) as usize).min(n - 1);
            (
                at(b[0], self.origin[0], self.size[0])..=at(b[2], self.origin[0], self.size[0]),
                at(b[1], self.origin[1], self.size[1])..=at(b[3], self.origin[1], self.size[1]),
            )
        };
        self.start = vec![0; cells + 1];
        for b in &bounds {
            let (xs, zs) = range(b);
            for z in zs {
                for x in xs.clone() {
                    self.start[z * self.size[0] + x + 1] += 1;
                }
            }
        }
        for i in 0..cells {
            self.start[i + 1] += self.start[i];
        }
        self.items = vec![0; self.start[cells] as usize];
        let mut fill: Vec<u32> = self.start[..cells].to_vec();
        for (k, b) in bounds.iter().enumerate() {
            let (xs, zs) = range(b);
            for z in zs {
                for x in xs.clone() {
                    let f = &mut fill[z * self.size[0] + x];
                    self.items[*f as usize] = k as u32;
                    *f += 1;
                }
            }
        }
    }

    /// How far up `bank` its cut stands at lattice metres `(x, z)`, `off`
    /// from the waterline: floods undercut a bank here and drop it there, so it
    /// goes back in scallops, slumps and humps ([`WEAR`]) rather than one
    /// plane, as deep as it is long enough for. It meets the water where it
    /// did. Metres along the bank, no less than 0.
    fn worn(&self, off: f32, bank: &Bank, x: f32, z: f32) -> f32 {
        let worn: f32 = (WEAR.iter().zip(1u32..))
            .filter(|(w, _)| w[0] >= 3.0 * self.small)
            .map(|(&[long, deep], key)| {
                deep * og_core::noise::perlin2(0x6261_6e6b ^ key, x / long, z / long)
            })
            .sum();
        // Rock wears as high as soil does, so less far back the steeper it is.
        let long = (bank.run / WEAR_RUN).min(1.0) / (BANK_RUN * bank.rise).max(1.0);
        (off + worn * long * smoothstep(off / (0.35 * bank.run).max(self.small))).max(0.0)
    }

    /// The ground `g` at lattice metres `(x, z)` graded by every channel
    /// reaching it, each by its reach's section there. Under a river's
    /// water its bed is the section's shaped bed, from its depth
    /// mid-stream up to the waterline; past the waterline the side's [`Bank`]
    /// rises to where it meets the ground, fading out past it, so ground
    /// above that is cut and nothing else lowered. A river cuts the ground
    /// of one of its stretches alone ([`Carve::stretch`]): a fall's pool does
    /// not reach back under its lip, and the wall it comes down stands behind
    /// it. Within the levee part, ground lower than the levee (the
    /// water's level and up to `rise` over it) is filled up to it, its
    /// fill bank falling away at [`LEVEE_FALL`], unless the point lies
    /// under another river's water or in a lake (`lake`): the water never
    /// stands over lower ground beside it, and its edge always meets rising
    /// ground, on a lattice whose samples lie up to `apart` metres across a
    /// cell.
    pub fn at(&self, x: f32, z: f32, g: f32, lake: bool, apart: f32) -> Carved {
        let mut out = Carved {
            height: g,
            edge: f32::INFINITY,
            past_bed: f32::INFINITY,
        };
        if self.segments.is_empty() {
            return out;
        }
        let (bx, bz) = (
            (x - self.origin[0]) / self.bin,
            (z - self.origin[1]) / self.bin,
        );
        if bx < 0.0 || bz < 0.0 || bx as usize >= self.size[0] || bz as usize >= self.size[1] {
            return out;
        }
        let b = bz as usize * self.size[0] + bx as usize;
        let items = &self.items[self.start[b] as usize..self.start[b + 1] as usize];
        // Each channel at its segment's nearest point to this one.
        let near = |k: &u32| {
            let s = &self.segments[*k as usize];
            let (t, d, past) = s.nearest(x, z);
            (s, t, d, past)
        };
        // The waterline nearest the point: other rivers leave its ground a
        // rock's slope to stand on.
        let mut nearest = (f32::INFINITY, usize::MAX, 0.0);
        for (s, t, d, _) in items.iter().map(near) {
            let off = d - 0.5 * (s.points[0].width + (s.points[1].width - s.points[0].width) * t);
            if off < nearest.0 {
                let level = s.points[0].level + (s.points[1].level - s.points[0].level) * t;
                nearest = (off, s.river, level);
            }
        }
        let stand = f64::from(nearest.2 - ROCK_RISE * nearest.0.max(0.0));
        // The beds of the channels whose water covers the point, and the
        // cut banks of every channel reaching it, the lowest standing.
        // Under a river's water only a bed shapes the ground: a fall's pool
        // lies a few metres from its lip, and the pool's bank cut through
        // the lip pool's bed, the water above it standing over a pit.
        let ground = f64::from(g);
        let (mut bed, mut banks) = (f64::INFINITY, ground);
        // The rounding every channel's section grades by.
        let grade = channel(&RiverPoint::default(), self.rise, self.small);
        let same =
            |a: &u32, b: &u32| self.segments[*a as usize].river == self.segments[*b as usize].river;
        for river in items.chunk_by(same) {
            let stretch = self.stretch(river.iter().map(near));
            for (s, t, d, _) in river.iter().map(near) {
                let p = s.at(t);
                let off = d - 0.5 * p.width;
                out.past_bed = out.past_bed.min(off - BESIDE * p.width);
                if off <= 0.0 {
                    if Some(s.stretch) != stretch {
                        continue;
                    }
                    let c = channel(&p, self.rise, self.small);
                    bed = bed.min(c.bed(f64::from(p.level), f64::from(d)));
                    out.edge = out.edge.min(off);
                    continue;
                }
                let [a, e] = s.ends;
                let left = (e[0] - a[0]) * (z - a[1]) - (e[1] - a[1]) * (x - a[0]);
                let bank = p.banks[usize::from(left > 0.0)];
                if off > bank.end(self.small) {
                    continue;
                }
                out.edge = out.edge.min(off);
                if Some(s.stretch) != stretch {
                    continue;
                }
                let level = f64::from(p.level);
                let keep = smoothstep((bank.end(self.small) - off) / bank.fade(self.small));
                let hi = level
                    + grade.cone(f64::from(self.worn(off, &bank, x, z)), f64::from(bank.rise));
                let mut cut = hi + (ground - hi).max(0.0) * (1.0 - f64::from(keep));
                if s.river != nearest.1 {
                    cut = cut.max(stand);
                }
                banks = banks.min(grade.meet(ground, cut, f64::NEG_INFINITY, level));
            }
        }
        // It stands on that bed over lower ground too, as its levees do beside
        // it: its lip would else be the open side of a pit.
        let mut v = if !bed.is_finite() {
            banks
        } else if lake {
            ground.min(bed)
        } else {
            bed
        };
        // The levees: the water beside the point fills it, unless it lies
        // under water, and so does the water a cell up or down the course,
        // which the cell's triangles would otherwise leave standing over it.
        // Raised to water farther up a steep course, or over a fall, the
        // ground stood as a wall beside the water below.
        if out.edge > 0.0 && !lake {
            for river in items.chunk_by(same) {
                let closest =
                    (river.iter().map(near)).fold(f32::INFINITY, |c, (_, _, d, _)| c.min(d));
                for (s, t, d, past) in river.iter().map(near) {
                    if past > apart && d > closest {
                        continue;
                    }
                    let p = s.at(t);
                    let half = 0.5 * f64::from(p.width);
                    let level = f64::from(p.level);
                    let levee = f64::from(levee(0.5 * p.width, self.small));
                    let d = f64::from(d);
                    let off = d - half;
                    if off <= 0.0 || off >= 2.0 * levee {
                        continue;
                    }
                    let c = channel(&p, self.rise, self.small);
                    let top = c.bed(level, d.min(c.half()));
                    let lo = top - c.cone((off - levee).max(0.0), f64::from(c.fill));
                    let keep = 1.0 - smoothstep(((off - levee) / levee) as f32) as f64;
                    let filled = c.meet(v, f64::INFINITY, lo, top);
                    v += (filled - v) * keep;
                }
            }
        }
        out.height = v as f32;
        out
    }
}

use og_core::math::smoothstep01 as smoothstep;

/// A ledge no river falls from: too little ground drains to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DryLedge {
    /// Its lip (lattice metres) and the drop from there.
    pub at: [f32; 2],
    pub drop: f32,
    /// The ground draining over it (m²).
    pub drains: f32,
}

/// How near one another two dry ledges are one (m), and how many are named.
const DRY_APART: f32 = 30.0;
const DRY_NAMED: usize = 3;

/// The ledges of `h`, the ground the water stage found, that the most ground
/// drains over and none of `rivers` (their points: x, z and width) does: what the routed water drops
/// [`LEDGE`] or more by, steeper than 45°, with a tenth of the `source` a
/// river starts at or more. The ones a fall was likeliest meant at come
/// first, so an author without one learns what it lacks.
pub fn dry_ledges(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
    source: f32,
    rivers: &[[f32; 3]],
) -> Vec<DryLedge> {
    let mut d = Drainage::default();
    d.solve(h, cols, rows, cell, &roots(h, cols, rows, sea), None);
    let mut found: Vec<DryLedge> = (ledges(&d, h, cols, cell).into_iter())
        .filter(|&(i, foot)| {
            d.gathered[i] * cell[0] * cell[1] >= 0.1 * source && h[i] - h[foot] >= LEDGE
        })
        .map(|(i, foot)| DryLedge {
            at: position(i, cols, cell),
            drop: h[i] - h[foot],
            drains: d.gathered[i] * cell[0] * cell[1],
        })
        .collect();
    found.sort_by(|a, b| b.drains.total_cmp(&a.drains));
    // Over the lip itself: a river that starts at the foot leaves it dry.
    let wet = |at: [f32; 2]| {
        let near =
            |&[x, z, width]: &[f32; 3]| dist([x, z], at) < width + 4.0 * cell[0].max(cell[1]);
        rivers.iter().any(near)
    };
    let mut named: Vec<DryLedge> = Vec::new();
    for l in found {
        if named.len() == DRY_NAMED {
            break;
        }
        if named.iter().all(|n| dist(n.at, l.at) >= DRY_APART) && !wet(l.at) {
            named.push(l);
        }
    }
    named
}

/// Sample `i`'s place (lattice metres).
pub(super) fn position(i: usize, cols: usize, cell: [f32; 2]) -> [f32; 2] {
    [(i % cols) as f32 * cell[0], (i / cols) as f32 * cell[1]]
}

/// Every drop steeper than 45° the drainage `d` of `h` runs down: the sample
/// at its lip and the one at its foot.
pub(super) fn ledges(d: &Drainage, h: &[f32], cols: usize, cell: [f32; 2]) -> Vec<(usize, usize)> {
    let at = |i: usize| position(i, cols, cell);
    // The next sample down, where the way there is steeper than 45°.
    let steep = |i: usize| {
        let to = d.main(i);
        (to != NONE && h[i] - h[to as usize] > dist(at(i), at(to as usize))).then_some(to as usize)
    };
    let mut lips = vec![true; h.len()];
    for to in (0..h.len()).filter_map(steep) {
        lips[to] = false;
    }
    (0..h.len())
        .filter(|&i| lips[i])
        .filter_map(|i| {
            let mut foot = steep(i)?;
            while let Some(to) = steep(foot) {
                foot = to;
            }
            Some((i, foot))
        })
        .collect()
}

/// What each fall `p` asks for is given on `h`, the ground the water stage
/// found: its lip, and the water added for it and where.
pub fn fed_falls(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
    p: &Water,
) -> Result<Vec<Fed>, String> {
    let mut d = Drainage::default();
    d.solve(h, cols, rows, cell, &roots(h, cols, rows, sea), None);
    let (_, lake_map, _) = lakes(&d, h, cols, cell, p);
    asked::feed(&mut d, h, cols, rows, cell, &lake_map, p).map(|(fed, _)| fed)
}

/// Where water leaves the terrain: its edges and the sea.
fn roots(h: &[f32], cols: usize, rows: usize, sea: Option<f32>) -> Vec<bool> {
    (0..h.len())
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            c == 0 || r == 0 || c == cols - 1 || r == rows - 1 || sea.is_some_and(|s| h[i] < s)
        })
        .collect()
}

/// The kept lakes of a drainage: each one's [`Lake`], the lake map (kept
/// lakes plus one, 0 elsewhere) and each drainage lake's kept index.
/// A lake's outlet is exact: where the ground between its outlet sample
/// and the sample it spills to falls through its level, the pass its river
/// starts on.
fn lakes(
    d: &Drainage,
    h: &[f32],
    cols: usize,
    cell: [f32; 2],
    p: &Water,
) -> (Vec<Lake>, Vec<u32>, Vec<u32>) {
    let k = d.outlets.len();
    let (mut count, mut deepest) = (vec![0u32; k], vec![0.0f32; k]);
    for (i, &l) in d.lake.iter().enumerate() {
        if l != NONE {
            count[l as usize] += 1;
            deepest[l as usize] = deepest[l as usize].max(d.level[i] - h[i]);
        }
    }
    let area = cell[0] * cell[1];
    let mut kept = Vec::new();
    let mut index = vec![NONE; k];
    for l in 0..k {
        let a = count[l] as f32 * area;
        if a >= p.lake_area && deepest[l] >= p.lake_depth {
            index[l] = kept.len() as u32;
            let o = d.outlets[l] as usize;
            let level = d.level[o];
            let position = |c: usize| position(c, cols, cell);
            let outlet = match d.main(o) {
                NONE => None,
                to => {
                    let (a, b) = (position(o), position(to as usize));
                    let (ha, hb) = (h[o], h[to as usize]);
                    let t = if ha > hb {
                        ((ha - level) / (ha - hb)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
                }
            };
            kept.push(Lake {
                level,
                area: a,
                depth: deepest[l],
                outlet,
            });
        }
    }
    let map = d
        .lake
        .iter()
        .map(|&l| match l {
            NONE => 0,
            l if index[l as usize] == NONE => 0,
            l => index[l as usize] + 1,
        })
        .collect();
    (kept, map, index)
}

/// The water stage: lakes, rivers, their channels carved into `h` and the
/// distance to water.
pub(super) fn water(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
    p: &Water,
) -> Result<Made, String> {
    let n = h.len();
    let area = cell[0] * cell[1];
    let small = cell[0].min(cell[1]);
    let below = |i: usize| sea.is_some_and(|s| h[i] < s);
    let mut d = Drainage::default();
    d.solve(h, cols, rows, cell, &roots(h, cols, rows, sea), None);
    let (lakes, lake_map, kept) = lakes(&d, h, cols, cell, p);
    let (fed, heads) = asked::feed(&mut d, h, cols, rows, cell, &lake_map, p)?;
    let downstream: Vec<u32> = (0..n).map(|i| d.main(i)).collect();
    let lake = |i: usize| (lake_map[i] != 0).then(|| lake_map[i] as usize - 1);
    // A kept lake's outlet: where all its water leaves.
    let mut outlet_of = vec![None; n];
    for (l, &o) in d.outlets.iter().enumerate() {
        if kept[l] != NONE && downstream[o as usize] != NONE {
            outlet_of[o as usize] = Some(kept[l] as usize);
        }
    }

    // River samples: enough drainage, out of lakes and the sea, and every
    // sample a river runs on to; a kept lake's outlet with enough drainage
    // starts one.
    let threshold = p.source / area;
    let open = |i: usize| lake(i).is_none() && !below(i);
    // The ground at lattice metres `(x, z)`, the sea's or a kept lake's
    // surface over it.
    let ground = |x: f32, z: f32| {
        let g = sample(h, cols, rows, cell, x, z);
        let at = |v: f32, n: usize| ((v + 0.5) as usize).min(n - 1);
        let i = at((z / cell[1]).max(0.0), rows) * cols + at((x / cell[0]).max(0.0), cols);
        let g = sea.map_or(g, |s| g.max(s));
        lake(i).map_or(g, |l| g.max(lakes[l].level))
    };
    let mut river = vec![false; n];
    for i in heads {
        river[i] = open(i);
    }
    for &i in d.order.iter().rev() {
        let i = i as usize;
        if d.gathered[i] >= threshold && (open(i) || outlet_of[i].is_some()) {
            river[i] = true;
        }
        let to = downstream[i];
        if river[i] && to != NONE && open(to as usize) {
            river[to as usize] = true;
        }
    }
    // Each river sample's main upstream: the one carrying the most water.
    let mut main = vec![NONE; n];
    for i in 0..n {
        let to = downstream[i];
        if !river[i] || to == NONE || !river[to as usize] || lake(to as usize).is_some() {
            continue;
        }
        let to = to as usize;
        let m = main[to];
        if m == NONE || d.gathered[i] > d.gathered[m as usize] {
            main[to] = i as u32;
        }
    }
    let mut routes: Vec<Route> = Vec::new();
    for i in 0..n {
        if !river[i] || main[i] != NONE {
            continue;
        }
        let mut cells = vec![i];
        let mut at = i;
        let end = loop {
            let to = downstream[at];
            if to == NONE {
                break End::Edge;
            }
            let to = to as usize;
            cells.push(to);
            if let Some(k) = lake(to) {
                break End::Lake(k);
            }
            if below(to) {
                break End::Sea;
            }
            if main[to] != at as u32 {
                break End::Join;
            }
            at = to;
        };
        routes.push(Route {
            cells,
            from: outlet_of[i],
            end,
            target: None,
        });
    }
    // Who owns each sample: the route it runs through (not ends at).
    let mut owner = vec![NONE; n];
    for (k, r) in routes.iter().enumerate() {
        let own = r.cells.len() - usize::from(r.end != End::Edge);
        for &c in &r.cells[..own] {
            owner[c] = k as u32;
        }
    }
    for r in &mut routes {
        if r.end == End::Join {
            let c = *r.cells.last().expect("a route has cells");
            if owner[c] != NONE {
                r.target = Some(owner[c] as usize);
            }
        }
    }
    let position = |c: usize| position(c, cols, cell);
    let length_of = |r: &Route| -> f32 {
        r.cells
            .windows(2)
            .map(|w| dist(position(w[0]), position(w[1])))
            .sum()
    };
    // Short headwaters left out, from the tips in: a route nothing joins.
    let mut live = vec![true; routes.len()];
    loop {
        let mut joined = vec![false; routes.len()];
        for (k, r) in routes.iter().enumerate() {
            if live[k]
                && let Some(t) = r.target
            {
                joined[t] = true;
            }
        }
        let mut changed = false;
        for (k, r) in routes.iter().enumerate() {
            if live[k] && !joined[k] && r.from.is_none() && length_of(r) < p.min_length {
                live[k] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Centrelines: the route's samples eased off the lattice's eight
    // directions, a curve through every one, drawn into the valley floor,
    // its loops cut and its bends no tighter than the channel's width.
    let mut lines: Vec<Vec<Vertex>> = Vec::with_capacity(routes.len());
    for (k, r) in routes.iter().enumerate() {
        if !live[k] {
            lines.push(Vec::new());
            continue;
        }
        let mut at: Vec<[f32; 2]> = r.cells.iter().map(|&c| position(c)).collect();
        // The catchment, never shrinking downstream.
        let mut most = 0.0f32;
        let areas: Vec<f32> = r
            .cells
            .iter()
            .enumerate()
            .map(|(j, &c)| {
                if j + 1 < r.cells.len() || r.end == End::Edge {
                    most = most.max(d.gathered[c] * area);
                }
                most
            })
            .collect();
        smooth(&mut at, 2);
        let mut line = stations(&at, &areas, small, p);
        valley_floor(&mut line, h, cols, rows, cell);
        lines.push(untangle(respace(line, 0.3 * small)));
    }
    // A tributary ends on its river's centreline, at the station nearest
    // its route's last sample.
    let nearest = |line: &[Vertex], to: [f32; 2]| {
        line.iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| dist(a.at, to).total_cmp(&dist(b.at, to)))
            .map_or(0, |(i, _)| i)
    };
    for (k, r) in routes.iter().enumerate() {
        if let (true, Some(t)) = (live[k], r.target)
            && live[t]
            && lines[t].len() >= 2
        {
            let to = position(*r.cells.last().expect("a route has cells"));
            let at = lines[t][nearest(&lines[t], to)].at;
            // The move eased in over its last two widths: moved alone, the
            // end kinked the channel tighter than it is wide.
            let line = &mut lines[k];
            let end = *line.last().expect("a live line has vertices");
            let delta = [at[0] - end.at[0], at[1] - end.at[1]];
            let run = (4.0 * end.half).max(1e-3);
            for v in line.iter_mut() {
                let w = smoothstep((1.0 - (end.along - v.along) / run).clamp(0.0, 1.0));
                v.at[0] += delta[0] * w;
                v.at[1] += delta[1] * w;
            }
            remeasure(line);
        }
    }

    // Levels: the lowest ground across the channel less the freeboard,
    // never rising downstream; into the sea or a lake, never below it.
    for (k, line) in lines.iter_mut().enumerate() {
        let m = line.len();
        if m == 0 {
            continue;
        }
        for j in 0..m {
            let t = tangent(line, j);
            let v = line[j];
            let reach = v.half + small;
            let steps = (reach / small).ceil() as i32 + 1;
            let mut lo = f32::MAX;
            for s in -steps..=steps {
                let o = reach * s as f32 / steps as f32;
                let g = ground(v.at[0] - t[1] * o, v.at[1] + t[0] * o);
                lo = lo.min(g);
            }
            line[j].level = lo - p.freeboard;
        }
        let floor = match routes[k].end {
            End::Sea => sea,
            End::Lake(l) => Some(lakes[l].level),
            _ => None,
        };
        if let Some(f) = floor {
            for v in line.iter_mut() {
                v.level = v.level.max(f);
            }
        }
        if let Some(l) = routes[k].from {
            line[0].level = lakes[l].level - UNDER;
            // It leaves by the lake's exact outlet, its pass.
            if let Some(o) = lakes[l].outlet {
                line[0].at = o;
                remeasure(line);
            }
        }
        for j in 1..m {
            line[j].level = line[j].level.min(line[j - 1].level);
        }
        // Out of a lake: straight from under its surface down to the
        // channel's own level two widths on (the pass stands at the lake's
        // level, so the water there is still under the ground).
        if routes[k].from.is_some() {
            let run = (4.0 * line[0].half).max(TUCK);
            if let Some(e) = line.iter().position(|v| v.along >= run) {
                let (top, low, span) = (line[0].level, line[e].level, line[e].along.max(1e-6));
                for v in &mut line[1..e] {
                    v.level = top + (low - top) * v.along / span;
                }
            }
        }
        // That is the highest water under the banks that never rises
        // downstream, but over undulating ground it is a staircase: flats,
        // then sheer drops. Each drop is spread over the flat before it,
        // the water running straight from where one level begins to where
        // the next does: never above the staircase, so still under the
        // banks. A drop where the ground under the centre itself falls
        // steeper than 45° is kept where it stands: a fall, the flat above
        // it its lip's pool.
        let mut starts: Vec<usize> = (0..m)
            .filter(|&j| j == 0 || line[j].level < line[j - 1].level)
            .collect();
        if starts.last() != Some(&(m - 1)) {
            starts.push(m - 1);
        }
        let under: Vec<f32> = line
            .iter()
            .map(|v| sample(h, cols, rows, cell, v.at[0], v.at[1]))
            .collect();
        for w in starts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b > a && under[b - 1] - under[b] > dist(line[b - 1].at, line[b].at) {
                continue;
            }
            let (la, lb) = (line[a].level, line[b].level);
            let span = (line[b].along - line[a].along).max(1e-6);
            for j in a + 1..b {
                line[j].level = la + (lb - la) * (line[j].along - line[a].along) / span;
            }
        }
        *line = falls(&step_pools(line, k as u64), p);
        face_falls(line, ground);
        ease_bends(line);
    }
    let lakes_by = |v: &Vertex| {
        (0..n)
            .filter_map(|i| lake(i).map(|l| (position(i), lakes[l].level)))
            .any(|(at, level)| level < v.level && dist(at, v.at) <= small)
    };
    for (k, r) in routes.iter().enumerate() {
        if r.from.is_none() {
            begin_in_water(&mut lines, k, small, lakes_by);
        }
    }
    // Eased round their falls' pools, a river's stations may have moved:
    // each tributary's end goes back onto its river's centreline.
    for (k, r) in routes.iter().enumerate() {
        if let (true, Some(t)) = (live[k], r.target)
            && live[t]
            && lines[t].len() >= 2
            && let Some(end) = lines[k].last().map(|v| v.at)
        {
            let at = lines[t][nearest(&lines[t], end)].at;
            let line = &mut lines[k];
            let last = line.len() - 1;
            line[last].at = at;
            remeasure(line);
        }
    }
    // Where each river ends in another body: its end tucked under the
    // body's surface.
    let ends: Vec<Option<f32>> = routes
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let line = &lines[k];
            let last = line.last()?;
            match r.end {
                End::Sea => sea,
                End::Lake(l) => Some(lakes[l].level),
                End::Join => {
                    let t = r.target.filter(|&t| live[t] && lines[t].len() >= 2)?;
                    Some(lines[t][nearest(&lines[t], last.at)].level)
                }
                End::Edge => None,
            }
        })
        .collect();
    for (line, end) in lines.iter_mut().zip(ends) {
        if let Some(level) = end
            && !line.is_empty()
        {
            tuck(line, level, TUCK, false);
        }
        cut_banks(line, small, ground, |v| {
            p.bank * (v.half * 2.0 / p.width).max(0.5)
        });
    }

    // Each river's points: its waterline, its current by Manning over the
    // slope of its water around each point, white where it breaks.
    let mut rivers = Vec::new();
    let mut length = 0.0f32;
    for (route, line) in routes.iter().zip(&lines).filter(|(_, l)| l.len() >= 2) {
        let m = line.len();
        length += line[m - 1].along;
        let points: Vec<RiverPoint> = (0..m)
            .map(|j| {
                let v = line[j];
                let width = 2.0 * v.half;
                let k = ((width / small).ceil() as usize).max(2);
                // A fall's own drop is no slope of the water around it.
                let slope = slope_at(line, j, k).clamp(0.0, 1.0);
                let speed = manning(width, v.depth, slope, p.roughness);
                let froude = speed / (G * v.depth.max(1e-3)).sqrt();
                RiverPoint {
                    x: v.at[0],
                    z: v.at[1],
                    level: v.level,
                    width,
                    depth: v.depth,
                    speed,
                    // Supercritical flow breaks white (a hydraulic jump
                    // past Froude 1).
                    white: ((froude - 0.9) / 0.4).clamp(0.0, 1.0),
                    banks: v.banks,
                    flow: v.flow,
                }
            })
            .collect();
        rivers.push(Reach::new(points, route.from.map(|l| l as u32)));
    }

    let half = [(cols - 1) as f32 * cell[0], (rows - 1) as f32 * cell[1]].map(|s| 0.5 * s);
    asked::check(&fed, &rivers, half, small, p)?;

    // The channels, one profile per sample.
    let carve = Carve::new(&rivers, p.freeboard, small);
    let apart = dist([0.0; 2], cell);
    let mut carved = vec![0.0f32; n];
    let mut wet = vec![false; n];
    for i in 0..n {
        let [x, z] = position(i);
        let c = carve.at(x, z, h[i], lake(i).is_some(), apart);
        carved[i] = c.height;
        wet[i] = lake(i).is_some() || c.edge <= 0.0;
    }
    // The sea as carved: a channel cut below it is sea too.
    if let Some(s) = sea {
        for (w, &g) in wet.iter_mut().zip(&carved) {
            *w |= g < s;
        }
    }
    let shore = distance(&wet, cols, rows, cell);
    Ok(Made {
        heights: carved,
        waters: Waters {
            rivers,
            lakes,
            lake_map,
            columns: cols,
            rows,
            cell,
        },
        shore,
        length,
    })
}

impl Waters {
    /// Lake `k`'s surface: a quad over every cell with a corner in it (the
    /// cells' outer corners stand on the shore, at or above the level, so
    /// the surface's edge lies under the ground), merged into rectangles,
    /// in the lattice's frame, counter-clockwise from above.
    pub fn lake_mesh(&self, k: usize) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (cols, rows) = (self.columns, self.rows);
        let Some(lake) = self.lakes.get(k) else {
            return (Vec::new(), Vec::new());
        };
        let id = k as u32 + 1;
        let (cc, cr) = (cols - 1, rows - 1);
        let mut inside = vec![false; cc * cr];
        for r in 0..cr {
            for c in 0..cc {
                let at = |c: usize, r: usize| self.lake_map[r * cols + c] == id;
                inside[r * cc + c] = at(c, r) || at(c + 1, r) || at(c, r + 1) || at(c + 1, r + 1);
            }
        }
        let mut done = vec![false; cc * cr];
        let (mut positions, mut indices) = (Vec::new(), Vec::new());
        for r in 0..cr {
            for c in 0..cc {
                if !inside[r * cc + c] || done[r * cc + c] {
                    continue;
                }
                let mut w = 1;
                while c + w < cc && inside[r * cc + c + w] && !done[r * cc + c + w] {
                    w += 1;
                }
                let mut hgt = 1;
                'grow: while r + hgt < cr {
                    for x in c..c + w {
                        let i = (r + hgt) * cc + x;
                        if !inside[i] || done[i] {
                            break 'grow;
                        }
                    }
                    hgt += 1;
                }
                for y in r..r + hgt {
                    for x in c..c + w {
                        done[y * cc + x] = true;
                    }
                }
                let base = positions.len() as u32;
                let (x0, x1) = (c as f32 * self.cell[0], (c + w) as f32 * self.cell[0]);
                let (z0, z1) = (r as f32 * self.cell[1], (r + hgt) as f32 * self.cell[1]);
                positions.extend_from_slice(&[
                    [x0, lake.level, z0],
                    [x1, lake.level, z0],
                    [x0, lake.level, z1],
                    [x1, lake.level, z1],
                ]);
                indices.extend_from_slice(&[base, base + 2, base + 3, base, base + 3, base + 1]);
            }
        }
        (positions, indices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_rivers_bed_is_held_past_what_its_banks_are_cut_over() {
        let at = |x: f32| RiverPoint {
            x,
            z: 0.0,
            level: 10.0,
            width: 40.0,
            depth: 2.0,
            speed: 1.0,
            white: 0.0,
            banks: [Bank {
                run: 0.5,
                rise: 0.7,
            }; 2],
            flow: 0.0,
        };
        let river = Reach {
            stations: vec![at(0.0), at(200.0)],
            ..Reach::default()
        };
        let carve = Carve::new(&[river], 0.1, 1.0);
        // To the end of the hold: 20 m of water, 10 m beside it, its fade.
        for side in [-1.0, 1.0] {
            for k in 0..=34 {
                let (d, past) = (k as f32, k as f32 - 30.0);
                let got = carve.at(100.0, side * d, 12.0, false, 1.4).past_bed;
                assert!((got - past).abs() < 1e-3, "{d} m off: {got}, not {past}");
            }
        }
    }

    #[test]
    fn a_cut_bank_is_no_plane_and_meets_the_water_all_along() {
        // 10 m wide along x, its banks 8 m long up to ground 5.7 m over it.
        let at = |x: f32| RiverPoint {
            x,
            level: 10.0,
            width: 10.0,
            depth: 1.0,
            banks: [Bank {
                run: 8.0,
                rise: 0.7143,
            }; 2],
            ..RiverPoint::default()
        };
        let river = Reach {
            stations: vec![at(0.0), at(200.0)],
            ..Reach::default()
        };
        let carve = Carve::new(&[river], 0.1, 0.5);
        let along = |off: f32| {
            let height = |k: i32| carve.at(k as f32, 5.0 + off, 15.7, false, 0.7).height;
            (20..180)
                .map(height)
                .fold([f32::MAX, f32::MIN], |[lo, hi], h| [lo.min(h), hi.max(h)])
        };
        let [lo, hi] = along(0.05);
        assert!(lo >= 10.0 && hi < 10.2, "{lo} to {hi} by the water");
        let [lo, hi] = along(4.0);
        assert!(
            hi - lo > 1.0 && lo > 10.3 && hi < 15.7,
            "{lo} to {hi} halfway up"
        );
        assert_eq!(along(12.0), [15.7; 2]);
    }

    #[test]
    fn ground_beside_a_river_is_raised_to_the_water_it_lies_beside() {
        // Falling 1 in 4 along x, then over a fall 20 m high at x 100.
        let at = |x: f32, level: f32| RiverPoint {
            x,
            level,
            width: 12.0,
            depth: 1.0,
            ..RiverPoint::default()
        };
        let level = |x: f32| 100.0 - 0.25 * x - if x > 100.0 { 20.0 } else { 0.0 };
        let mut stations: Vec<_> = (0..=50).map(|k| at(2.0 * k as f32, 0.0)).collect();
        stations.extend((0..50).map(|k| at(101.0 + 2.0 * k as f32, 0.0)));
        for p in &mut stations {
            p.level = level(p.x);
        }
        let reach = Reach {
            stations,
            ..Reach::default()
        };
        let carve = Carve::new(&[reach], 0.3, 8.0);
        let at = |x: f32, off: f32| {
            let got = carve.at(x, 6.0 + off, level(x) - 10.0, false, 2.8);
            got.height - level(x)
        };
        // Over ground lying 10 m under the water, to where the levee ends: to
        // the water beside it and a cell up the course.
        for x in [40.0, 96.0, 104.0, 160.0] {
            for off in [0.5, 2.0, 8.0, 15.0] {
                let got = at(x, off);
                assert!((0.0..=1.0).contains(&got), "{got} at {x}, {off} m off");
            }
        }
        // A cell past the lip the ground still holds the water over it.
        assert!(at(102.0, 1.0) > 20.0, "{}", at(102.0, 1.0));
    }

    #[test]
    fn a_falls_pool_leaves_the_bed_its_lip_stands_on() {
        // 12 m wide along x, over a fall 5 m high at x 100 that lands 3 m on
        // in a pool 4 m deep.
        let at = |x: f32, level: f32, depth: f32| RiverPoint {
            x,
            level,
            width: 12.0,
            depth,
            ..RiverPoint::default()
        };
        let mut stations: Vec<_> = (0..=50).map(|k| at(2.0 * k as f32, 20.0, 1.0)).collect();
        stations.push(at(103.0, 15.0, 4.0));
        stations.extend((1..50).map(|k| at(103.0 + 2.0 * k as f32, 15.0, 1.0)));
        let reach = Reach {
            stations,
            ..Reach::default()
        };
        let carve = Carve::new(&[reach], 0.3, 2.0);
        let bed = |x: f32, z: f32| carve.at(x, z, 30.0, false, 2.8).height;
        for z in [-5.0, -3.0, 0.0, 3.0, 5.0] {
            for x in [97.0, 98.5, 99.9] {
                assert_eq!(bed(x, z), bed(60.0, z), "{x} {z}");
            }
        }
        assert!((bed(103.0, 0.0) - 11.0).abs() < 1e-3);
        // Over ground far under the course it is the same bed.
        let filled = |x: f32| carve.at(x, 0.0, -5.0, false, 2.8).height;
        assert_eq!(
            [60.0, 99.9, 103.0].map(filled),
            [19.0, 19.0, bed(103.0, 0.0)]
        );
        // A river beginning at the lip leaves the ground behind it standing.
        let source = Reach {
            stations: vec![at(100.0, 20.0, 1.0), at(103.0, 15.0, 4.0)],
            ..Reach::default()
        };
        let carve = Carve::new(&[source], 0.3, 2.0);
        for x in [92.0, 95.0, 97.0, 99.9] {
            let got = carve.at(x, 0.0, 30.0, false, 2.8).height;
            assert!(got >= 19.0, "{got} at {x}");
        }
    }

    #[test]
    fn a_river_turning_back_by_its_fall_keeps_the_ground_under_it() {
        // 12 m wide along x at 20 m, over a fall 10 m high at x 100, and back
        // the way it came 11 m beside itself.
        let at = |x: f32, z: f32, level: f32| RiverPoint {
            x,
            z,
            level,
            width: 12.0,
            depth: 1.0,
            ..RiverPoint::default()
        };
        let mut stations: Vec<_> = (0..=50).map(|k| at(2.0 * k as f32, 0.0, 20.0)).collect();
        stations.push(at(103.0, 5.0, 10.0));
        stations.extend((0..40).map(|k| at(100.0 - 2.0 * k as f32, 11.0, 10.0)));
        let reach = Reach {
            stations,
            ..Reach::default()
        };
        let carve = Carve::new(&[reach], 0.3, 2.0);
        for x in [40.0, 60.0, 80.0] {
            let ground = |z: f32| carve.at(x, z, 30.0, false, 2.8).height;
            // Banks under the higher water's edge, a bed under the lower's middle.
            assert!(ground(6.0) >= 19.9, "{} at {x}", ground(6.0));
            assert!(ground(11.0) <= 9.1, "{} at {x}", ground(11.0));
            assert!(ground(7.5) < 10.0, "{} at {x}", ground(7.5));
        }
    }

    #[test]
    fn a_fall_is_told_from_its_points_wherever_they_are_rounded() {
        // A fast river 12 m wide over a ledge into a level pool, its jet
        // clearing more than the ledge is high.
        for k in 0..200 {
            let (from, drop) = (1700.0 + 0.37 * k as f32, 0.6 + 0.014 * k as f32);
            let line: Vec<_> = (0..120)
                .map(|i| Vertex {
                    at: [from + 0.5 * i as f32, 832.0],
                    along: 0.5 * i as f32,
                    half: 6.0,
                    depth: 3.0,
                    level: 40.0 - 0.02 * i.min(59) as f32 - if i < 60 { 0.0 } else { drop },
                    banks: [Bank::default(); 2],
                    flow: 60.0,
                    fall: false,
                })
                .collect();
            let laid = falls(&line, &Water::default());
            assert_eq!(laid.iter().filter(|v| v.fall).count(), 2);
            for origin in [0.0, 1024.0, 1713.37] {
                let told = laid.windows(2).filter(|w| {
                    let [a, b] = [w[0].at, w[1].at].map(|p| [p[0] - origin, p[1] - origin]);
                    is_fall(w[0].level - w[1].level, dist(a, b))
                });
                assert_eq!(told.count(), 1, "a drop of {drop} m at {from}");
            }
        }
    }

    #[test]
    fn a_steady_slope_gathers_into_uneven_falls_and_level_pools() {
        // A four-metre channel losing one metre per width. Even here the
        // water drops one width's worth of head at most lips and several at a
        // few: an even spread of heights reads as a ladder.
        let line: Vec<_> = (0..=240)
            .map(|i| Vertex {
                at: [i as f32, 0.0],
                along: i as f32,
                half: 2.0,
                depth: 0.5,
                level: 60.0 - i as f32 * 0.25,
                flow: 2.0,
                ..Vertex::default()
            })
            .collect();
        let laid = falls(&step_pools(&line, 0), &Water::default());
        let mut drops = Vec::new();
        for pair in laid.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let drop = a.level - b.level;
            assert!(drop >= 0.0);
            if is_fall(drop, dist(a.at, b.at)) {
                drops.push(drop);
            }
        }
        let low = drops.iter().filter(|&&h| h < 2.0).count();
        let high = drops.iter().filter(|&&h| h > 3.0).count();
        assert!(high > 0 && low > 2 * high, "{low} low, {high} high");
        assert!(laid.windows(2).any(|w| w[0].level == w[1].level));
    }

    #[test]
    fn a_fall_lands_where_the_water_the_river_carries_does() {
        // 2 m³/s over a lip 12 m wide, some 0.2 m² a second mid-stream,
        // leaves it at 1.76 m/s and falls 5 m in 1.01 s, however deep the
        // channel floods and whether it drops them at once or down a slope.
        for (depth, slope) in [(0.8, 1.0), (1.6, 1.0), (1.6, 4.0)] {
            let line: Vec<_> = (0..60)
                .map(|i| Vertex {
                    at: [i as f32, 0.0],
                    along: i as f32,
                    half: 6.0,
                    depth,
                    level: 40.0 - 5.0 * ((i as f32 - 29.0) / slope).clamp(0.0, 1.0),
                    flow: 2.0,
                    ..Vertex::default()
                })
                .collect();
            let laid = falls(&line, &Water::default());
            let fall: Vec<f32> = laid.iter().filter(|v| v.fall).map(|v| v.along).collect();
            assert_eq!(fall.len(), 2);
            assert!((fall[1] - fall[0] - 1.77).abs() < 0.02, "{fall:?}");
            // The pool lies level from there on.
            let below = laid.iter().filter(|v| v.along >= fall[1]);
            assert!(below.clone().count() > 20 && below.clone().all(|v| v.level == 35.0));
        }
    }

    #[test]
    fn a_river_begins_with_a_fall_only_where_no_lower_water_is_by_its_lip() {
        let vertex = |x: f32, z: f32, level: f32| Vertex {
            at: [x, z],
            half: 1.0,
            depth: 0.5,
            level,
            ..Vertex::default()
        };
        let river = || {
            let mut line = vec![
                vertex(0.0, 0.0, 12.0),
                vertex(1.0, 0.0, 10.0),
                vertex(5.0, 0.0, 9.8),
            ];
            line[0].fall = true;
            line[1].fall = true;
            line[1].depth = 1.5;
            remeasure(&mut line);
            line
        };
        // Another river's end `off` metres to the side of the lip, its water
        // 1 m wide to either side, and a sample's width let between them.
        let begins = |off: f32, level: f32, lake: bool| {
            let other = vec![vertex(0.0, off + 20.0, level), vertex(0.0, off, level)];
            let mut lines = [river(), other];
            begin_in_water(&mut lines, 0, 1.0, |_| lake);
            (lines[0][0].level, lines[0][0].depth)
        };
        assert_eq!(begins(1.8, 10.5, false), (10.0, 0.5));
        assert_eq!(begins(2.2, 10.5, false), (12.0, 0.5));
        assert_eq!(begins(1.8, 12.5, false), (12.0, 0.5));
        assert_eq!(begins(50.0, 10.5, true), (10.0, 0.5));
    }

    #[test]
    fn banks_run_until_they_meet_the_ground_and_leave_a_falls_wall() {
        // Along x at z 0, 6 m wide, falling from 100 m to 70 m at x 100.
        let vertex = |x: f32, level: f32| Vertex {
            at: [x, 0.0],
            along: x,
            half: 3.0,
            depth: 1.0,
            level,
            ..Vertex::default()
        };
        let mut line: Vec<Vertex> = (0..50).map(|k| vertex(2.0 * k as f32, 100.0)).collect();
        line.extend((0..80).map(|k| vertex(101.0 + 2.0 * k as f32, 70.0)));
        // Level ground on one side; on the other rock climbing 3 in 1.
        let ground = |_: f32, z: f32| match z {
            z if z < 0.0 => 120.0,
            z => (100.0 + 3.0 * z).min(150.0),
        };
        cut_banks(&mut line, 2.0, ground, |_| 3.0);
        let stations = line
            .iter()
            .map(|v| RiverPoint {
                x: v.at[0],
                level: v.level,
                width: 6.0,
                depth: 1.0,
                banks: v.banks,
                ..RiverPoint::default()
            })
            .collect();
        let reach = Reach {
            stations,
            ..Reach::default()
        };
        let carve = Carve::new(&[reach], 0.3, 2.0);
        let at = |x: f32, off: f32| {
            let z = off + 3.0 * off.signum();
            carve.at(x, z, ground(x, z), false, 1.4).height
        };
        // 20 m and 50 m deep, soil lies at 35° all the way up, however worn.
        let mean = |x: f32, off: f32| (-40..40).map(|k| at(x + k as f32, off)).sum::<f32>() / 80.0;
        for (x, level, top) in [(50.0, 100.0, 22), (180.0, 70.0, 64)] {
            for o in 6..top {
                let rise = (mean(x, -(o as f32) - 5.0) - mean(x, -(o as f32))) / 5.0;
                assert!((0.6..0.8).contains(&rise), "{rise} at {x}, {o} m off");
            }
            assert!(at(x, -6.0) < level + 6.0);
        }
        assert_eq!(at(50.0, -45.0), 120.0);
        // Rock stands steeper, though never sheer.
        let rock = (mean(180.0, 20.0) - mean(180.0, 10.0)) / 10.0;
        assert!((1.5..=1.91).contains(&rock), "{rock}");
        // The pool's bank stops at the wall the water comes down.
        for off in [-12.0, -4.0, 4.0, 12.0] {
            assert!(at(98.0, off) > 100.0, "{off} m off: {}", at(98.0, off));
            assert!(at(103.0, off) < 95.0, "{off} m off: {}", at(103.0, off));
        }
    }

    #[test]
    fn a_bank_does_not_run_on_under_a_valley_side_as_steep() {
        // A valley side that climbs 70 m, steeply at first and then as a bank
        // does; some of the bank meets it by the water, some farther up.
        for climb in [0.7, 0.75, 0.8] {
            let mut line: Vec<Vertex> = (0..60)
                .map(|k| Vertex {
                    at: [2.0 * k as f32, 0.0],
                    along: 2.0 * k as f32,
                    half: 3.0,
                    level: 100.0,
                    ..Vertex::default()
                })
                .collect();
            let ground = |x: f32, z: f32| {
                let off = z.abs() - 3.0;
                let foot = if (x / 8.0).fract() < 0.7 { 0.3 } else { 0.8 };
                let up = foot * off.min(4.0) + 1.4 * (off - 4.0).clamp(0.0, 10.0);
                100.0 + (up + climb * (off - 14.0).max(0.0)).min(70.0)
            };
            cut_banks(&mut line, 1.0, ground, |_| 3.0);
            for v in &line {
                let run = v.banks.map(|b| b.run);
                assert!(run.iter().all(|&r| r < 25.0), "{run:?} at {climb}");
            }
        }
    }
}
