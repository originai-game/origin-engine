//! Road networks routed over relief.
//!
//! [`route`] finds the cheapest road between two points over a height field
//! by A* over (node, heading) states on a grid of router nodes `step`
//! samples apart. A node moves to every node of its k-ring whose offset
//! is primitive (no shorter move along it), `reach` nodes at most, as
//! Galin et al. 2010 ("Procedural generation of roads") route over a
//! terrain: the larger the reach, the shallower the angle across a slope a
//! single move can take.
//!
//! - a move steeper than `grade` is not taken, so a climb the road cannot
//!   take straight is taken across the slope, and in a narrow valley as
//!   switchbacks;
//! - a move costs its length times `1 + slope · (grade of the move /
//!   grade)²`, plus `turn` metres for each 90° of heading change, plus
//!   `hairpin` metres for a turn past 90° or too tight for the section
//!   being graded;
//! - water is a class per sample: fordable water costs `ford` per metre;
//!   water that cannot be forded is crossed only by a bridge, a straight
//!   jump from a dry node across it to the first dry node past it, no
//!   longer than `bridge` metres, costing `bridgeCost` per metre;
//! - a move along a road already laid, a bridge it built included, costs
//!   `reuse` times as much, so later roads join earlier ones as trunks and
//!   cross a river on the bridge already there.
//!
//! Roads keep off the ground of a [`Landmark`] and come in at its entrances:
//! from each the road runs straight out until its section is clear.
//!
//! [`network`] joins points by Kruskal's spanning tree over their pairs,
//! shortest first, skipping pairs no road reaches, plus the shortest
//! further pairs that route (`loops`); each
//! route keeps only the stretches off the roads before it, so roads meet at
//! junctions instead of running twice. Two roads ending at one place run on
//! into one another there, and none bends tighter than `radius` where it has
//! the room ([`through`]). Each road is simplified (Douglas–Peucker, keeping
//! bridge and ford ends) into the points of a Catmull-Rom spline for
//! [`crate::spline::Line`].
//!
//! Integer state order breaks every tie and costs are f64 sums in a fixed
//! order, so the same inputs give the same roads on every host.

mod through;

use crate::landmark::{Entrance, Landmark};
use crate::region::{Field, Lattice};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The water classes of [`Cost::water`].
pub const DRY: u8 = 0;
pub const FORD: u8 = 1;
pub const DEEP: u8 = 2;

/// What a road costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cost {
    /// Lattice samples between two router nodes.
    pub step: u32,
    /// The farthest move in router nodes (1: the eight neighbours; 4 takes
    /// a slope at 14° to its contours).
    pub reach: u32,
    /// The greatest rise per metre of a move.
    pub grade: f32,
    /// Extra cost per metre at full grade (quadratic in the grade).
    pub slope: f32,
    /// Metres of cost per 90° of turn.
    pub turn: f32,
    /// Metres of cost for a turn past 90° or too tight for the road bed.
    pub hairpin: f32,
    /// Cost factor along a road already laid (0 to 1).
    pub reuse: f32,
    /// Cost per metre of fording.
    pub ford: f32,
    /// The longest bridge in metres (0: none).
    pub bridge: f32,
    /// Cost per metre of bridge.
    pub bridge_cost: f32,
    /// Metres of the tightest bend of a road, and of two that run on into one
    /// another at a place; half the road's width if that is more.
    pub radius: f32,
}

impl Cost {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=64).contains(&self.step) {
            return Err(format!("step must be 1 to 64 samples, got {}", self.step));
        }
        if !(1..=8).contains(&self.reach) {
            return Err(format!("reach must be 1 to 8 nodes, got {}", self.reach));
        }
        for (key, v, lo, hi) in [
            ("grade", self.grade, 1e-3, 10.0),
            ("climbCost", self.slope, 0.0, 1e6),
            ("turnCost", self.turn, 0.0, 1e6),
            ("hairpinCost", self.hairpin, 0.0, 1e6),
            ("reuse", self.reuse, 0.01, 1.0),
            ("fordCost", self.ford, 1.0, 1e6),
            ("bridge", self.bridge, 0.0, 1e5),
            ("bridgeCost", self.bridge_cost, 1.0, 1e6),
            ("radius", self.radius, 0.0, 1e3),
        ] {
            if !(v.is_finite() && v >= lo && v <= hi) {
                return Err(format!("{key} must be {lo} to {hi}, got {v}"));
            }
        }
        Ok(())
    }
}

/// The ground roads are routed over.
#[derive(Clone, Copy)]
pub struct Terrain<'a> {
    pub lattice: &'a Lattice,
    pub height: &'a Field<f32>,
    /// Each sample's water class ([`DRY`], [`FORD`], [`DEEP`]); none: dry.
    pub water: Option<&'a Field<u8>>,
    /// Ground no road crosses.
    pub landmarks: &'a [Landmark],
}

impl Terrain<'_> {
    /// `p` about the terrain's centre, as its author gives places.
    fn local(&self, p: [f64; 2]) -> [f64; 2] {
        let r = self.height.region;
        let [a, b] = [[0, 0], [r.columns() - 1, r.rows() - 1]]
            .map(|[c, r]| self.lattice.position(self.height.region.index(c, r)));
        [0, 1].map(|k| p[k] - (a[k] + b[k]) * 0.5)
    }
}

/// How a stretch of road crosses the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crossing {
    Ground,
    Ford,
    Bridge,
}

/// A road: points through which its spline passes (x, ground y, z), and the
/// point index ranges `[a, b]` it fords and bridges.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub points: Vec<[f64; 3]>,
    pub bridges: Vec<[usize; 2]>,
    pub fords: Vec<[usize; 2]>,
    /// The network's points, then its landmarks' entrances, it runs between
    /// (an end that joins another road is that road's: `u32::MAX`).
    pub ends: [u32; 2],
}

impl Road {
    /// Joins each point at the place of the one before it (in the f32 its
    /// curve is made in) to that one, its bridges and fords kept between
    /// the points they were between.
    pub(crate) fn join_repeats(&mut self) {
        let place = |p: &[f64; 3]| [p[0] as f32, p[2] as f32];
        let mut to = Vec::with_capacity(self.points.len());
        let mut kept: Vec<[f64; 3]> = Vec::with_capacity(self.points.len());
        for p in &self.points {
            if kept.last().is_none_or(|q| place(q) != place(p)) {
                kept.push(*p);
            }
            to.push(kept.len() - 1);
        }
        self.points = kept;
        for ranges in [&mut self.bridges, &mut self.fords] {
            for i in ranges.iter_mut().flatten() {
                *i = to[*i];
            }
            ranges.retain(|[a, b]| a < b);
        }
    }
}

/// The moves of a k-ring of `reach`: every offset with no shorter move
/// along it, by angle from +x.
fn moves(reach: u32) -> Vec<(i32, i32)> {
    fn gcd(a: i32, b: i32) -> i32 {
        if b == 0 { a.abs() } else { gcd(b, a % b) }
    }
    let k = reach as i32;
    let mut out = vec![];
    for dz in -k..=k {
        for dx in -k..=k {
            if (dx, dz) != (0, 0) && gcd(dx, dz) == 1 {
                out.push((dx, dz));
            }
        }
    }
    // By quadrant, then by cross product: an exact angle order.
    let half = |(x, z): (i32, i32)| u8::from(z < 0 || (z == 0 && x < 0));
    out.sort_by(|&a, &b| {
        half(a)
            .cmp(&half(b))
            .then_with(|| (b.0 * a.1).cmp(&(a.0 * b.1)))
    });
    out
}

/// The router's grid over the terrain's region.
struct Grid<'a> {
    t: Terrain<'a>,
    step: usize,
    size: [usize; 2],
    /// Each node's height, and its distance in samples (Chebyshev) to the
    /// nearest wet sample, so a move that cannot reach water skips its walk.
    heights: Vec<f32>,
    dry: Vec<u32>,
    /// Metres either side of its line a road takes, and each node's metres
    /// to the nearest ground a landmark denies a line (none: no landmarks).
    half: f64,
    room: Vec<f64>,
}

/// How a road comes to an entrance: from its door straight out to where it
/// is clear of the landmark, then to a router node.
struct Approach {
    points: Vec<[f64; 3]>,
    node: usize,
}

impl<'a> Grid<'a> {
    /// `half`: metres either side of its line a road takes.
    fn new(t: Terrain<'a>, step: u32, half: f64) -> Grid<'a> {
        let step = step as usize;
        let r = t.height.region;
        let size = [(r.columns() - 1) / step + 1, (r.rows() - 1) / step + 1];
        let (cols, rows) = (r.columns(), r.rows());
        // Multi-source breadth first over the samples, 8-connected.
        let mut near = vec![u32::MAX; cols * rows];
        let mut queue = std::collections::VecDeque::new();
        if let Some(w) = t.water {
            for (i, &v) in w.data.iter().enumerate() {
                if v != DRY {
                    near[i] = 0;
                    queue.push_back(i);
                }
            }
        }
        while let Some(i) = queue.pop_front() {
            let (c, rr) = ((i % cols) as i64, (i / cols) as i64);
            for dz in -1..=1i64 {
                for dx in -1..=1i64 {
                    let (qc, qr) = (c + dx, rr + dz);
                    if qc < 0 || qr < 0 || qc >= cols as i64 || qr >= rows as i64 {
                        continue;
                    }
                    let q = qr as usize * cols + qc as usize;
                    if near[q] == u32::MAX {
                        near[q] = near[i] + 1;
                        queue.push_back(q);
                    }
                }
            }
        }
        let mut heights = Vec::with_capacity(size[0] * size[1]);
        let mut dry = Vec::with_capacity(size[0] * size[1]);
        for nr in 0..size[1] {
            for nc in 0..size[0] {
                let (c, rr) = (nc * step, nr * step);
                heights.push(t.height.at(c, rr));
                dry.push(near[rr * cols + c]);
            }
        }
        let mut g = Grid {
            t,
            step,
            size,
            heights,
            dry,
            half,
            room: Vec::new(),
        };
        if !t.landmarks.is_empty() {
            g.room = (0..size[0] * size[1])
                .map(|n| g.room(g.position(n), g.position(n)))
                .collect();
        }
        g
    }

    /// Metres between the ground the landmarks deny a line and the segment
    /// `a`–`b`; below 0 it crosses some.
    fn room(&self, a: [f64; 2], b: [f64; 2]) -> f64 {
        let room = |m: &Landmark| m.along(a, b) - f64::from(m.clearance) - self.half;
        self.t
            .landmarks
            .iter()
            .map(room)
            .fold(f64::INFINITY, f64::min)
    }

    /// Whether a road may run straight between two nodes `len` metres apart.
    fn open(&self, a: usize, b: usize, len: f64) -> bool {
        self.room.get(a).is_none_or(|&r| r >= len)
            || self.room(self.position(a), self.position(b)) >= 0.0
    }

    fn sample(&self, node: usize) -> (usize, usize) {
        (
            (node % self.size[0]) * self.step,
            (node / self.size[0]) * self.step,
        )
    }

    fn position(&self, node: usize) -> [f64; 2] {
        let (c, r) = self.sample(node);
        self.t.lattice.position(self.t.height.region.index(c, r))
    }

    fn height(&self, node: usize) -> f32 {
        self.heights[node]
    }

    /// The node nearest world `(x, z)`, clamped onto the grid.
    fn nearest(&self, x: f64, z: f64) -> usize {
        let first = self.t.lattice.position(self.t.height.region.index(0, 0));
        let s = self.step as f64;
        let c = ((x - first[0]) / (self.t.lattice.spacing[0] * s)).round();
        let r = ((z - first[1]) / (self.t.lattice.spacing[1] * s)).round();
        let c = c.clamp(0.0, (self.size[0] - 1) as f64) as usize;
        let r = r.clamp(0.0, (self.size[1] - 1) as f64) as usize;
        r * self.size[0] + c
    }

    /// The nodes within `rings` of `node`, itself first.
    fn round(&self, node: usize, rings: i32) -> impl Iterator<Item = usize> + '_ {
        (0..=rings).flat_map(move |k| {
            (-k..=k)
                .flat_map(move |z| (-k..=k).map(move |x| (x, z)))
                .filter(move |(x, z)| x.abs().max(z.abs()) == k)
                .filter_map(move |d| self.neighbour(node, d, 1))
        })
    }

    /// The node nearest `at` that a road may pass.
    fn place(&self, at: [f64; 2]) -> Result<usize, String> {
        let node = self.nearest(at[0], at[1]);
        if self.room(at, at) + self.half < 0.0 {
            return Err("lies on a landmark or in its clearance: join it by an entrance".into());
        }
        self.round(node, NEAR)
            .filter(|&n| self.open(n, n, 0.0))
            .min_by(|&a, &b| {
                distance(self.position(a), at).total_cmp(&distance(self.position(b), at))
            })
            .ok_or_else(|| "has no room for a road between the landmarks round it".into())
    }

    /// How a road under `grade` comes to entrance `e` of landmark `mark`.
    fn approach(&self, mark: usize, e: &Entrance, grade: f64) -> Result<Approach, String> {
        let m = &self.t.landmarks[mark];
        let refuse = |why: &str| Err(why.to_string());
        let len = distance(e.facing, [0.0; 2]);
        let out = [e.facing[0] / len, e.facing[1] / len];
        let to = |d: f64| [e.at[0] + out[0] * d, e.at[1] + out[1] * d];
        // Out until its section clears the footprint, never back into it.
        let need = f64::from(m.clearance) + self.half;
        let mut run = 0.0;
        while m.distance(to(run)) < need {
            run += OUT;
            if m.distance(to(run)) == 0.0 {
                return refuse("faces into its footprint");
            }
            if run > 1e4 {
                return refuse("never leaves its footprint");
            }
        }
        let clear = to(run);
        if self.room(clear, clear) < 0.0 {
            return refuse("faces another landmark");
        }
        let ground = |p: [f64; 2]| {
            crate::ground::value(self.t.lattice, self.t.height, p[0], p[1])
                .map(|g| f64::from(g.height))
        };
        let (Some(door), Some(foot)) = (ground(e.at), ground(clear)) else {
            return refuse("faces off the terrain");
        };
        let from = self.nearest(clear[0], clear[1]);
        let node = self
            .round(from, NEAR)
            .filter_map(|n| {
                let p = self.position(n);
                let (dx, dz) = (p[0] - clear[0], p[1] - clear[1]);
                let far = distance(p, clear);
                let ahead = dx * out[0] + dz * out[1] >= far * 0.5;
                let rise = (f64::from(self.height(n)) - door).abs();
                (ahead
                    && rise <= grade * (run + far)
                    && self.wet(n, n) == DRY
                    && self.wet(from, n) == DRY
                    && self.room(clear, p) >= 0.0)
                    .then_some((far, n))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, node)) = node else {
            return refuse("has no dry ground before it a road reaches under the grade");
        };
        let mid = to(run * 0.5);
        Ok(Approach {
            points: vec![
                [e.at[0], door, e.at[1]],
                [mid[0], (door + foot) * 0.5, mid[1]],
                [clear[0], foot, clear[1]],
            ],
            node,
        })
    }

    fn water(&self, c: usize, r: usize) -> u8 {
        self.t.water.map_or(DRY, |w| w.at(c, r))
    }

    /// The worst water class on the straight line between two nodes, by the
    /// samples it passes.
    fn wet(&self, a: usize, b: usize) -> u8 {
        let ((c0, r0), (c1, r1)) = (self.sample(a), self.sample(b));
        let n = c0.abs_diff(c1).max(r0.abs_diff(r1)).max(1);
        if self.dry[a] as usize > n {
            return DRY;
        }
        let mut worst = DRY;
        for k in 0..=n {
            let c = (c0 as f64 + (c1 as f64 - c0 as f64) * k as f64 / n as f64).round() as usize;
            let r = (r0 as f64 + (r1 as f64 - r0 as f64) * k as f64 / n as f64).round() as usize;
            worst = worst.max(self.water(c, r));
        }
        worst
    }

    fn neighbour(&self, node: usize, d: (i32, i32), k: i32) -> Option<usize> {
        let (c, r) = ((node % self.size[0]) as i32, (node / self.size[0]) as i32);
        let (qc, qr) = (c + d.0 * k, r + d.1 * k);
        (qc >= 0 && qr >= 0 && (qc as usize) < self.size[0] && (qr as usize) < self.size[1])
            .then(|| qr as usize * self.size[0] + qc as usize)
    }
}

/// Router nodes round a place in which a road finds the one it starts from.
const NEAR: i32 = 6;
/// Metres an approach grows by until it is clear.
const OUT: f64 = 0.25;

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
}

fn key(v: f64) -> u64 {
    let b = v.to_bits();
    if b >> 63 == 1 { !b } else { b | 1 << 63 }
}

/// One routed path: nodes and how each move to the next crosses.
struct Path {
    nodes: Vec<usize>,
    moves: Vec<Crossing>,
}

/// The roads a network has laid so far: the router nodes they pass and
/// the bridges they cross, each by its two ends (lower node first).
struct Built {
    nodes: Vec<bool>,
    bridges: std::collections::BTreeSet<(usize, usize)>,
}

impl Built {
    fn new(n: usize) -> Built {
        Built {
            nodes: vec![false; n],
            bridges: Default::default(),
        }
    }

    /// Whether the move from `a` to `b` (a bridge or not) is along a road
    /// already laid: a bridge only on a bridge laid between the same ends.
    fn along(&self, a: usize, b: usize, crossing: Crossing) -> bool {
        self.nodes[a]
            && self.nodes[b]
            && (crossing != Crossing::Bridge || self.bridges.contains(&(a.min(b), a.max(b))))
    }

    fn lay(&mut self, p: &Path) {
        for (w, m) in p.nodes.windows(2).zip(&p.moves) {
            if *m == Crossing::Bridge {
                self.bridges.insert((w[0].min(w[1]), w[0].max(w[1])));
            }
        }
        for &q in &p.nodes {
            self.nodes[q] = true;
        }
    }
}

/// Reusable epoch-stamped A* scratch buffers shared across all pair searches
/// in [`network`] so large grids allocate once and reset in O(1) instead of
/// allocating/zeroing 100+ MB on every pair.
struct SearchScratch {
    dirs: Vec<(i32, i32)>,
    turns: Vec<f64>,
    cost: Vec<f64>,
    prev: Vec<u32>,
    how: Vec<Crossing>,
    stamp: Vec<u32>,
    epoch: u32,
    open: BinaryHeap<Reverse<(u64, u32)>>,
}

impl SearchScratch {
    fn new(g: &Grid, cost: &Cost, width: f64) -> Self {
        let dirs = moves(cost.reach);
        let [sx, sz] = g.t.lattice.spacing;
        let legs: Vec<_> = dirs
            .iter()
            .map(|&(x, z)| {
                let (x, z) = (f64::from(x) * sx, f64::from(z) * sz);
                let l = (x * x + z * z).sqrt();
                (x / l, z / l, l * g.step as f64)
            })
            .collect();
        // At a corner the inside edge uses half-width * tan(angle/2)
        // of each leg. Reserve half a leg for the turn at its other end.
        // Penalise folds rather than cutting across a grade or water limit.
        let mut turns = vec![0.0; (dirs.len() + 1) * dirs.len()];
        for (i, &(ax, az, a)) in legs.iter().enumerate() {
            for (j, &(bx, bz, b)) in legs.iter().enumerate() {
                let cos = (ax * bx + az * bz).clamp(-1.0, 1.0);
                let short = a.min(b);
                let fold = width * width * (1.0 - cos) > short * short * (1.0 + cos);
                let mut turn = f64::from(cost.turn) * (1.0 - cos);
                if cos < -1e-9 || fold {
                    turn += f64::from(cost.hairpin);
                }
                turns[i * dirs.len() + j] = turn;
            }
        }
        let headings = dirs.len() + 1;
        let total = g.size[0] * g.size[1] * headings;
        Self {
            dirs,
            turns,
            cost: vec![f64::INFINITY; total],
            prev: vec![u32::MAX; total],
            how: vec![Crossing::Ground; total],
            stamp: vec![0u32; total],
            epoch: 0,
            open: BinaryHeap::new(),
        }
    }

    fn begin(&mut self) -> u32 {
        self.open.clear();
        if self.epoch == u32::MAX {
            self.stamp.fill(0);
            self.epoch = 1;
        } else {
            self.epoch += 1;
        }
        self.epoch
    }
}

/// The cheapest path between two nodes, or `None` when the grade, the water
/// and the landmarks leave none.
fn search(
    g: &Grid,
    c: &Cost,
    [from, to]: [usize; 2],
    road: &Built,
    scratch: &mut SearchScratch,
) -> Option<Path> {
    let any = scratch.dirs.len();
    let headings = any + 1;
    let epoch = scratch.begin();
    let goal = g.position(to);
    let goal_y = f64::from(g.height(to));
    // Admissible: no road is shorter than the straight line or than its
    // climb at the greatest grade, and none costs less than reuse per metre.
    let floor = if road.nodes.iter().any(|&r| r) {
        f64::from(c.reuse)
    } else {
        1.0
    };
    let grade_m = f64::from(c.grade);
    let h = |node: usize| {
        let climb = (f64::from(g.height(node)) - goal_y).abs() / grade_m;
        distance(g.position(node), goal).max(climb) * floor
    };
    let start = from * headings + any;
    scratch.stamp[start] = epoch;
    scratch.cost[start] = 0.0;
    scratch.prev[start] = u32::MAX;
    scratch.how[start] = Crossing::Ground;
    scratch.open.push(Reverse((key(h(from)), start as u32)));
    let grade = f64::from(c.grade);
    let mut best = None;
    while let Some(Reverse((k, s))) = scratch.open.pop() {
        let s = s as usize;
        let here = scratch.cost[s];
        let (node, heading) = (s / headings, s % headings);
        // A stale entry: the state was reached cheaper since.
        if k != key(here + h(node)) {
            continue;
        }
        if node == to {
            best = Some(s);
            break;
        }
        let at = g.position(node);
        let y = f64::from(g.height(node));
        for d in 0..any {
            let dir = scratch.dirs[d];
            let turn = scratch.turns[heading * any + d];
            // The move to the neighbour, or a bridge across deep water.
            if let Some(q) = g.neighbour(node, dir, 1) {
                let wet = g.wet(node, q);
                let len = distance(at, g.position(q));
                if wet == DEEP {
                    // A bridge: keep going while the water is deep.
                    if c.bridge <= 0.0 || g.wet(node, node) != DRY {
                        continue;
                    }
                    let mut k = 2;
                    let mut landed = None;
                    while let Some(p) = g.neighbour(node, dir, k) {
                        let l = distance(at, g.position(p));
                        if l > f64::from(c.bridge) {
                            break;
                        }
                        let (pc, pr) = g.sample(p);
                        if g.water(pc, pr) == DRY {
                            landed = Some((p, l));
                            break;
                        }
                        k += 1;
                    }
                    let Some((p, l)) = landed else { continue };
                    let rise = (f64::from(g.height(p)) - y).abs() / l;
                    if rise > grade || !g.open(node, p, l) {
                        continue;
                    }
                    // A bridge already laid is road to cross again, so
                    // later roads share one crossing instead of building
                    // their own beside it.
                    let per = if road.along(node, p, Crossing::Bridge) {
                        f64::from(c.reuse)
                    } else {
                        f64::from(c.bridge_cost)
                    };
                    let step = l * per + turn;
                    relax(
                        scratch,
                        epoch,
                        s,
                        p * headings + d,
                        here + step,
                        h(p),
                        Crossing::Bridge,
                    );
                    continue;
                }
                let rise = (f64::from(g.height(q)) - y).abs() / len;
                if rise > grade || !g.open(node, q, len) {
                    continue;
                }
                let per = 1.0 + f64::from(c.slope) * (rise / grade) * (rise / grade);
                let mut step = len * per;
                if wet == FORD {
                    step *= f64::from(c.ford);
                }
                if road.along(node, q, Crossing::Ground) {
                    step *= f64::from(c.reuse);
                }
                let crossing = if wet == FORD {
                    Crossing::Ford
                } else {
                    Crossing::Ground
                };
                relax(
                    scratch,
                    epoch,
                    s,
                    q * headings + d,
                    here + step + turn,
                    h(q),
                    crossing,
                );
            }
        }
    }
    let mut s = best?;
    let mut nodes = vec![s / headings];
    let mut moves = vec![];
    while scratch.prev[s] != u32::MAX {
        moves.push(scratch.how[s]);
        s = scratch.prev[s] as usize;
        nodes.push(s / headings);
    }
    nodes.reverse();
    moves.reverse();
    Some(Path { nodes, moves })
}

fn relax(
    scratch: &mut SearchScratch,
    epoch: u32,
    from: usize,
    to: usize,
    total: f64,
    heuristic: f64,
    crossing: Crossing,
) {
    // Ties keep the first found, which the fixed state order makes the same.
    let current = if scratch.stamp[to] == epoch {
        scratch.cost[to]
    } else {
        f64::INFINITY
    };
    if total < current {
        scratch.stamp[to] = epoch;
        scratch.cost[to] = total;
        scratch.prev[to] = from as u32;
        scratch.how[to] = crossing;
        scratch
            .open
            .push(Reverse((key(total + heuristic), to as u32)));
    }
}

/// The cheapest road between `from` and `to` (world x, z), as router nodes'
/// world points with ground heights and the crossings of each move.
pub fn route(t: Terrain, c: &Cost, from: [f64; 2], to: [f64; 2]) -> Result<Road, String> {
    c.check()?;
    let g = Grid::new(t, c.step, 0.0);
    let road = Built::new(g.size[0] * g.size[1]);
    let ends = [g.place(from), g.place(to)];
    let [a, b] = ends.map(|e| e.map_err(|e| format!("an end {e}")));
    let ends = [a?, b?];
    let mut scratch = SearchScratch::new(&g, c, 0.0);
    let p = search(&g, c, ends, &road, &mut scratch).ok_or_else(|| no_route(from, to))?;
    Ok(road_of(&g, &p.nodes, &p.moves, [0, 1], 0.0))
}

fn no_route(from: [f64; 2], to: [f64; 2]) -> String {
    format!(
        "no road from ({:.1}, {:.1}) to ({:.1}, {:.1}) keeps under the grade, across the water and off the landmarks (raise grade or bridge)",
        from[0], from[1], to[0], to[1]
    )
}

/// The points of a path, simplified within `tolerance` metres, keeping the
/// ends of every bridge and ford.
fn road_of(g: &Grid, nodes: &[usize], moves: &[Crossing], ends: [u32; 2], tolerance: f64) -> Road {
    let points: Vec<[f64; 3]> = nodes
        .iter()
        .map(|&n| {
            let p = g.position(n);
            [p[0], f64::from(g.height(n)), p[1]]
        })
        .collect();
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    *keep.last_mut().unwrap() = true;
    for (i, m) in moves.iter().enumerate() {
        let before = if i > 0 {
            moves[i - 1]
        } else {
            Crossing::Ground
        };
        let after = moves.get(i + 1).copied().unwrap_or(Crossing::Ground);
        if *m != Crossing::Ground || before != Crossing::Ground || after != Crossing::Ground {
            keep[i] = true;
            keep[i + 1] = true;
        }
    }
    // Douglas–Peucker between kept points.
    let mut stack = vec![];
    let kept: Vec<usize> = (0..points.len()).filter(|&i| keep[i]).collect();
    for w in kept.windows(2) {
        stack.push((w[0], w[1]));
    }
    while let Some((a, b)) = stack.pop() {
        let (pa, pb) = (points[a], points[b]);
        let (dx, dz) = (pb[0] - pa[0], pb[2] - pa[2]);
        let len2 = dx * dx + dz * dz;
        let mut worst = (0.0f64, 0usize);
        for (i, p) in points.iter().enumerate().take(b).skip(a + 1) {
            let t = if len2 > 0.0 {
                (((p[0] - pa[0]) * dx + (p[2] - pa[2]) * dz) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (ex, ez) = (pa[0] + dx * t - p[0], pa[2] + dz * t - p[2]);
            let d = (ex * ex + ez * ez).sqrt();
            if d > worst.0 {
                worst = (d, i);
            }
        }
        // Nor may a straight stretch cut a corner of a landmark's ground.
        let cuts = || g.room([pa[0], pa[2]], [pb[0], pb[2]]) < 0.0;
        if worst.1 > a && (worst.0 > tolerance || cuts()) {
            keep[worst.1] = true;
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    let index: Vec<usize> = (0..points.len()).filter(|&i| keep[i]).collect();
    let mut road = Road {
        points: index.iter().map(|&i| points[i]).collect(),
        bridges: vec![],
        fords: vec![],
        ends,
    };
    // A kept pair whose moves all cross one way is that crossing's range.
    for (k, w) in index.windows(2).enumerate() {
        let span = &moves[w[0]..w[1]];
        for (crossing, list) in [
            (Crossing::Bridge, &mut road.bridges),
            (Crossing::Ford, &mut road.fords),
        ] {
            if span.iter().all(|m| *m == crossing) {
                match list.last_mut() {
                    Some(last) if last[1] == k => last[1] = k + 1,
                    _ => list.push([k, k + 1]),
                }
            }
        }
    }
    road
}

/// How [`network`] joins its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Network {
    pub cost: Cost,
    /// Further pairs joined beyond the spanning tree, as a share of its
    /// edges (0: a tree).
    pub loops: f32,
    /// Douglas–Peucker tolerance in metres for each road's points.
    pub simplify: f32,
}

/// Roads joining `points` (world x, z) over the terrain.
pub fn network(t: Terrain, n: &Network, points: &[[f64; 2]]) -> Result<Vec<Road>, String> {
    Ok(route_network(t, n, points, 0.0)?.0)
}

/// Where a road bends tighter than `cost.radius`, for want of room, and the
/// radius it has there.
type Tight = Vec<([f64; 2], f64)>;

fn route_network(
    t: Terrain,
    n: &Network,
    points: &[[f64; 2]],
    width: f64,
) -> Result<(Vec<Road>, Vec<Tight>), String> {
    n.cost.check()?;
    if !(n.loops.is_finite() && (0.0..=8.0).contains(&n.loops)) {
        return Err(format!("loops must be 0 to 8, got {}", n.loops));
    }
    if !(n.simplify.is_finite() && n.simplify >= 0.0) {
        return Err(format!("simplify must be at least 0, got {}", n.simplify));
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err("a road network's points must be finite".into());
    }
    let g = Grid::new(t, n.cost.step, width * 0.5);
    let mut nodes = points
        .iter()
        .enumerate()
        .map(|(i, &p)| g.place(p).map_err(|e| format!("points[{i}] {e}")))
        .collect::<Result<Vec<usize>, String>>()?;
    // Each entrance is a place too, after the points.
    let given = points.len();
    let mut points = points.to_vec();
    let mut approaches = Vec::new();
    for (k, m) in t.landmarks.iter().enumerate() {
        for (i, e) in m.entrances.iter().enumerate() {
            let a = g
                .approach(k, e, f64::from(n.cost.grade))
                .map_err(|e| format!("landmarks[{k}].entrances[{i}] {e}"))?;
            nodes.push(a.node);
            points.push(e.at);
            approaches.push(a);
        }
    }
    let mut road = Built::new(g.size[0] * g.size[1]);
    let mut roads = vec![];
    // Kruskal over the pairs shortest first: a pair is routed when it joins
    // two parts of the network, skipped when no road reaches; then the
    // shortest further pairs that route, `loops` of the tree's edges.
    let pairs = pairs(&points);
    let mut part: Vec<usize> = (0..points.len()).collect();
    fn find(part: &mut [usize], mut i: usize) -> usize {
        while part[i] != i {
            part[i] = part[part[i]];
            i = part[i];
        }
        i
    }
    let mut scratch = SearchScratch::new(&g, &n.cost, width);
    let mut lay = |a: usize, b: usize, road: &mut Built, roads: &mut Vec<Road>| -> bool {
        if nodes[a] == nodes[b] {
            return true;
        }
        let Some(p) = search(&g, &n.cost, [nodes[a], nodes[b]], road, &mut scratch) else {
            return false;
        };
        // The stretches off the roads already laid, each from (or to) the
        // junction where it leaves (or joins) one.
        let mut i = 0;
        let m = p.nodes.len();
        while i + 1 < m {
            let on = |i: usize| road.along(p.nodes[i], p.nodes[i + 1], p.moves[i]);
            if on(i) {
                i += 1;
                continue;
            }
            let start = i;
            let mut end = i + 1;
            while end + 1 < m && !on(end) {
                end += 1;
            }
            let ends = [
                if start == 0 { a as u32 } else { u32::MAX },
                if end == m - 1 { b as u32 } else { u32::MAX },
            ];
            roads.push(road_of(
                &g,
                &p.nodes[start..=end],
                &p.moves[start..end],
                ends,
                f64::from(n.simplify),
            ));
            i = end;
        }
        road.lay(&p);
        true
    };
    let mut tree = 0usize;
    let mut rest = vec![];
    for &(a, b) in &pairs {
        let (pa, pb) = (find(&mut part, a), find(&mut part, b));
        if pa == pb {
            rest.push((a, b));
        } else if lay(a, b, &mut road, &mut roads) {
            part[pa] = pb;
            tree += 1;
        }
    }
    if let Some(i) = (1..points.len()).find(|&i| find(&mut part, i) != find(&mut part, 0)) {
        return Err(format!(
            "no road reaches ({:.1}, {:.1}) from the others under the grade, across the water and off the landmarks (raise grade or bridge)",
            points[i][0], points[i][1]
        ));
    }
    let mut extra = (f64::from(n.loops) * tree as f64).round() as usize;
    for (a, b) in rest {
        if extra == 0 {
            break;
        }
        if lay(a, b, &mut road, &mut roads) {
            extra -= 1;
        }
    }
    // An entrance's roads come to it as its approach has them.
    let (points_at, entrances) = nodes.split_at(given);
    let places: Vec<usize> = (points_at.iter().copied())
        .filter(|n| !entrances.contains(n))
        .collect();
    let mut tight = through::through(&g, n, &places, &mut roads)?;
    // The first road at an entrance's node runs on to its door; where all
    // that came to it ran along others, it has a road of its own.
    if !roads.is_empty() {
        for (k, a) in approaches.iter().enumerate() {
            let place = (given + k) as u32;
            let node = g.position(a.node);
            let node = [node[0], f64::from(g.height(a.node)), node[1]];
            if let Some(r) = roads.iter_mut().find(|r| r.ends[0] == place) {
                let by = a.points.len();
                for i in r.bridges.iter_mut().chain(&mut r.fords).flatten() {
                    *i += by;
                }
                r.points.splice(0..0, a.points.iter().copied());
            } else if let Some(r) = roads.iter_mut().find(|r| r.ends[1] == place) {
                r.points.extend(a.points.iter().rev());
            } else {
                roads.push(Road {
                    points: a.points.iter().copied().chain([node]).collect(),
                    bridges: vec![],
                    fords: vec![],
                    ends: [place, u32::MAX],
                });
                tight.push(Vec::new());
            }
        }
        for r in &mut roads {
            clear(&g, r)?;
        }
    }
    let more = through::bends(&g, n, &nodes, &approaches, &mut roads)?;
    for (tight, more) in tight.iter_mut().zip(more) {
        tight.extend(more);
    }
    Ok((roads, tight))
}

/// Puts points on `road`'s straight stretches until the spline through them
/// keeps the room its router kept: a spline swings out past its bends.
/// Refused where its section still lies on a footprint after that.
fn clear(g: &Grid, road: &mut Road) -> Result<(), String> {
    road.join_repeats();
    if g.t.landmarks.is_empty() || road.points.len() < 2 {
        return Ok(());
    }
    let flat = |p: [f64; 3]| [p[0], p[2]];
    for tries in 0.. {
        let curve = curve(road, PathKind::CatmullRom)?;
        let along = distances(&curve, &road.points);
        let mut tight = Vec::new();
        for i in 0..road.points.len() - 1 {
            let (a, b) = (flat(road.points[i]), flat(road.points[i + 1]));
            // What each landmark asks of the curve here: its section off the
            // footprint, and out of the clearance but for a little; on an
            // approach, what the straight stretch keeps.
            let asks: Vec<(f64, f64)> =
                g.t.landmarks
                    .iter()
                    .map(|m| {
                        let (clearance, straight) = (f64::from(m.clearance), m.along(a, b));
                        let room = g.half + (clearance - CLOSE).max(0.0);
                        if straight < g.half + clearance - 1e-6 {
                            let least = straight - CLOSE;
                            (g.half.min(least), room.min(least))
                        } else {
                            (g.half, room)
                        }
                    })
                    .collect();
            let n = ((along[i + 1] - along[i]) / CLOSE).ceil().max(1.0) as usize;
            let mut over = false;
            for k in 0..=n {
                let d = along[i] + (along[i + 1] - along[i]) * k as f64 / n as f64;
                let p = curve.sample_distance(d as f32).position;
                let p = [f64::from(p.x), f64::from(p.z)];
                for (k, (m, (on, room))) in g.t.landmarks.iter().zip(&asks).enumerate() {
                    let d = m.distance(p);
                    over |= d < room - SLACK;
                    if tries == TRIES && d < on - 2.0 * SLACK {
                        let [x, z] = g.t.local(p);
                        return Err(format!(
                            "a road bending round landmarks[{k}] lies {:.2} m over its footprint near ({x:.0}, {z:.0}) (raise its clearance)",
                            on - d
                        ));
                    }
                }
            }
            if over {
                tight.push(i);
            }
        }
        if tight.is_empty() || tries == TRIES {
            break;
        }
        for &i in tight.iter().rev() {
            let (a, b) = (road.points[i], road.points[i + 1]);
            road.points
                .insert(i + 1, [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5));
            for r in road.bridges.iter_mut().chain(&mut road.fords) {
                r[0] += usize::from(r[0] > i);
                r[1] += usize::from(r[1] > i);
            }
        }
        road.join_repeats();
    }
    Ok(())
}

/// Metres a road's spline may stray into a landmark's clearance.
const CLOSE: f64 = 0.25;
/// Metres its section may stray past what it is held to: a curve comes ever
/// nearer the straight stretches it is made of, never onto them.
const SLACK: f64 = 0.01;
/// How often a stretch is halved.
const TRIES: u32 = 8;

/// Every pair of points, shortest first (ties by index).
fn pairs(points: &[[f64; 2]]) -> Vec<(usize, usize)> {
    let mut all = vec![];
    for a in 0..points.len() {
        for b in a + 1..points.len() {
            all.push((a, b, distance(points[a], points[b])));
        }
    }
    all.sort_by(|x, y| x.2.total_cmp(&y.2).then((x.0, x.1).cmp(&(y.0, y.1))));
    all.into_iter().map(|(a, b, _)| (a, b)).collect()
}

// ── the terrain stage's kernel ───────────────────────────────────────────

use crate::corridor::{Grader, Laid, Section, curve, distances};
use crate::pavement::Pavement;
use crate::spline::{Height, Profile};
use crate::surface::{SURFACES, Surface};
use crate::vary::Vary;
use og_timeline::PathKind;

/// A roads stage: places joined by routed roads (and roads given as
/// points), conformed into the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Roads {
    /// Places to join, world x and z.
    pub points: Vec<[f64; 2]>,
    /// Sites chosen from the terrain, joined with the points.
    pub sites: Option<crate::settle::Sites>,
    /// Roads given as points (world x and z) their spline passes through.
    pub paths: Vec<Vec<[f64; 2]>>,
    /// Ground the game keeps, its entrances joined with the points: routed
    /// roads, sites and plots stand off it and nothing grades it.
    pub landmarks: Vec<Landmark>,
    pub network: Network,
    /// Gathered flow (samples) at which a river is water a road fords, and
    /// past which it must be bridged (0: never).
    pub ford_at: f32,
    pub deep_at: f32,
    /// Ground below the sea is deep water.
    pub sea: Option<f32>,
    pub section: Section,
    /// How the section changes along each road.
    pub vary: Vary,
    /// What it is surfaced with along each road, a later one over an earlier.
    pub surfaces: Vec<Surface>,
    /// The profile's smoothing window in metres.
    pub smooth: f32,
    /// Metres a bridge's deck rises at its middle.
    pub camber: f32,
}

/// What a roads run laid.
pub struct Done {
    pub roads: Vec<Laid>,
    /// 1 on a road's bed, falling to 0 across its shoulder.
    pub weight: Field<f32>,
    /// Where in the nearest road's section each sample lies, metres from the
    /// section's line (infinite off it and under bridges): what a road's parts
    /// paint by.
    pub distance: Field<f32>,
    /// How much of each sample the roads' mud, their bare rock and each of
    /// their surfaces cover.
    pub marks: Vec<Field<f32>>,
    /// Where a road, water or a landmark lies.
    pub blocked: Field<bool>,
    /// The sites it chose.
    pub sites: Vec<crate::settle::Site>,
}

impl Roads {
    pub fn check(&self) -> Result<(), String> {
        self.network.cost.check()?;
        if let Some(s) = &self.sites {
            s.check()?;
        }
        self.section.check()?;
        self.vary.check()?;
        if self.surfaces.len() > SURFACES {
            return Err(format!("roads.surfaces takes at most {SURFACES}"));
        }
        for (k, s) in self.surfaces.iter().enumerate() {
            s.check().map_err(|e| format!("roads.surfaces[{k}]: {e}"))?;
        }
        for (k, m) in self.landmarks.iter().enumerate() {
            m.check()
                .map_err(|e| format!("roads.landmarks[{k}]: {e}"))?;
        }
        for (key, v) in [
            ("ford", self.ford_at),
            ("deep", self.deep_at),
            ("smooth", self.smooth),
            ("camber", self.camber),
            ("loops", self.network.loops),
            ("simplify", self.network.simplify),
        ] {
            if !(v.is_finite() && v >= 0.0) {
                return Err(format!("roads.{key} must be at least 0, got {v}"));
            }
        }
        if self.points.iter().flatten().any(|v| !v.is_finite())
            || self
                .paths
                .iter()
                .flatten()
                .flatten()
                .any(|v| !v.is_finite())
        {
            return Err("roads: points must be finite".into());
        }
        if self.paths.iter().any(|p| p.len() < 2) {
            return Err("roads: a path needs at least two points".into());
        }
        Ok(())
    }

    /// The water class of each sample: deep below the sea and where the
    /// flow gathers `deep_at`, fordable from `ford_at`, and at least the
    /// class `standing` gives (a water stage's lakes deep, its river beds
    /// fordable).
    pub fn water(
        &self,
        height: &Field<f32>,
        gathered: Option<&Field<f32>>,
        standing: Option<&Field<u8>>,
    ) -> Option<Field<u8>> {
        let rivers = gathered.filter(|_| self.ford_at > 0.0 || self.deep_at > 0.0);
        if rivers.is_none() && self.sea.is_none() && standing.is_none() {
            return None;
        }
        let mut w = Field {
            region: height.region,
            data: vec![DRY; height.data.len()],
        };
        for (i, v) in w.data.iter_mut().enumerate() {
            if self.sea.is_some_and(|s| height.data[i] < s) {
                *v = DEEP;
            } else if let Some(g) = rivers {
                let a = g.data[i];
                if self.deep_at > 0.0 && a >= self.deep_at {
                    *v = DEEP;
                } else if self.ford_at > 0.0 && a >= self.ford_at {
                    *v = FORD;
                }
            }
            if let Some(s) = standing {
                *v = (*v).max(s.data[i]);
            }
        }
        Some(w)
    }

    /// Routes the roads over `height`, conforms them into it and answers
    /// the roads and the weight under them (1 on the road, fading across
    /// its shoulder). `standing` is the water a water stage laid, by class
    /// ([`Roads::water`]).
    pub fn run(
        &self,
        lattice: &Lattice,
        height: &mut Field<f32>,
        gathered: Option<&Field<f32>>,
        standing: Option<&Field<u8>>,
    ) -> Result<Done, String> {
        self.check()?;
        let water = self.water(height, gathered, standing);
        let sites = match &self.sites {
            Some(s) => {
                let wet = water.as_ref().map(|w| Field {
                    region: w.region,
                    data: w.data.iter().map(|&v| v != DRY).collect(),
                });
                let half = self.section.half();
                let open = |p: [f64; 2]| {
                    let room = |m: &Landmark| m.distance(p) >= f64::from(m.clearance) + half;
                    self.landmarks.iter().all(room)
                };
                crate::settle::sites(lattice, height, wet.as_ref(), s, &open)?
            }
            None => Vec::new(),
        };
        let mut points = self.points.clone();
        points.extend(sites.iter().map(|s| s.at));
        let terrain = Terrain {
            lattice,
            height,
            water: water.as_ref(),
            landmarks: &self.landmarks,
        };
        let width = 2.0 * self.section.half();
        let (mut routed, tight) = route_network(terrain, &self.network, &points, width)?;
        // The roads given in `paths` follow the ground's grade: the grade
        // is the router's, and holding a laid road to it would cut it into
        // the hills it was laid over.
        // The router's roads come first, then the given ones.
        let planned = routed.len();
        for p in &self.paths {
            let road = given(lattice, height, p);
            routed.push(crossed(
                terrain,
                &self.network.cost,
                self.section.half(),
                road,
            )?);
        }
        let held = (!self.landmarks.is_empty()).then(|| {
            let held = crate::landmark::held(lattice, height.region, &self.landmarks);
            (held, height.data.clone())
        });
        let mut grader = Grader::new(lattice, height.region, &self.surfaces);
        let mut laid = Vec::with_capacity(routed.len());
        for (k, road) in routed.iter().enumerate() {
            let profile = Profile {
                height: Height::Ground,
                smooth: self.smooth,
                grade: if k < planned {
                    self.network.cost.grade
                } else {
                    0.0
                },
                lift: 0.0,
                camber: self.camber,
            };
            let mut road = grader.lay(
                height,
                road,
                PathKind::CatmullRom,
                &profile,
                &self.section,
                // The road's place among the laid, as its table counts it.
                &self.vary.road(laid.len()),
            )?;
            if let Some(road) = &mut road {
                road.tight = tight.get(k).cloned().unwrap_or_default();
            }
            laid.extend(road);
        }
        let Grader {
            weight,
            distance,
            marks,
            ..
        } = grader;
        // The landmarks' ground as it was, easing into the banks beside it
        // and giving way only to a road's bed outside it.
        if let Some((held, before)) = &held {
            for (i, h) in height.data.iter_mut().enumerate() {
                let k = held.data[i];
                let k = if k < 1.0 {
                    k * (1.0 - weight.data[i])
                } else {
                    k
                };
                *h += (before[i] - *h) * k;
            }
        }
        let blocked = Field {
            region: height.region,
            data: (0..height.data.len())
                .map(|i| {
                    weight.data[i] > 0.0
                        || water.as_ref().is_some_and(|w| w.data[i] != DRY)
                        || held.as_ref().is_some_and(|(k, _)| k.data[i] > 0.0)
                })
                .collect(),
        };
        Ok(Done {
            roads: laid,
            weight,
            distance,
            marks,
            blocked,
            sites,
        })
    }
}

/// A road given as points (world x and z), at the ground's heights there.
fn given(lattice: &Lattice, height: &Field<f32>, points: &[[f64; 2]]) -> Road {
    Road {
        points: points
            .iter()
            .map(|q| {
                let y = crate::ground::value(lattice, height, q[0], q[1])
                    .map_or(0.0, |s| f64::from(s.height));
                [q[0], y, q[1]]
            })
            .collect(),
        bridges: vec![],
        fords: vec![],
        ends: [u32::MAX; 2],
    }
}

/// `road`, a given one, crossing the water its line meets as a routed one
/// does: fordable water forded, deep water bridged from bank to bank. A
/// routed bridge jumps between ground its road climbs to under `grade`; a
/// given road goes where it is given, so its bridge's ends move out up the
/// banks instead, to where they ease under `grade` or the bridge is
/// `cost.bridge` long.
fn crossed(t: Terrain, cost: &Cost, half: f64, mut road: Road) -> Result<Road, String> {
    let Terrain {
        lattice, height, ..
    } = t;
    road.join_repeats();
    let Some(water) = t.water.filter(|_| road.points.len() > 1) else {
        return Ok(road);
    };
    let line = curve(&road, PathKind::CatmullRom)?;
    let length = f64::from(line.length());
    let steps = (length / lattice.spacing[0].min(lattice.spacing[1])).ceil() as usize;
    let step = length / steps as f64;
    let at: Vec<[f64; 3]> = (0..=steps)
        .map(|i| {
            let p = line.sample_distance((step * i as f64) as f32).position;
            let (x, z) = (f64::from(p.x), f64::from(p.z));
            let y = crate::ground::value(lattice, height, x, z);
            [x, y.map_or(0.0, |s| f64::from(s.height)), z]
        })
        .collect();
    // The deepest water across the road's bed at each step.
    let across = (half / step).ceil() as i32;
    let class: Vec<u8> = (0..=steps)
        .map(|i| {
            let (a, b) = (at[i.saturating_sub(1)], at[(i + 1).min(steps)]);
            let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
            let long = og_core::math::double::hypot(dx, dz).max(1e-9);
            (-across..=across)
                .map(|k| {
                    let d = half * f64::from(k) / f64::from(across.max(1));
                    let sample = |p: f64, spacing: f64, count: usize| {
                        ((p / spacing).round().max(0.0) as usize).min(count - 1)
                    };
                    let [sx, sz] = lattice.spacing;
                    water.at(
                        sample(at[i][0] - dz / long * d, sx, water.region.columns()),
                        sample(at[i][2] + dx / long * d, sz, water.region.rows()),
                    )
                })
                .max()
                .unwrap_or(DRY)
        })
        .collect();
    // Its crossings, from dry step to dry step, water closer together than
    // the road is wide as one.
    let mut runs: Vec<(usize, usize, u8)> = vec![];
    for (i, &w) in class.iter().enumerate().filter(|(_, w)| **w != DRY) {
        let end = (i + 1).min(steps);
        match runs.last_mut() {
            Some(r) if (i.saturating_sub(r.1)) as f64 * step <= 2.0 * half => {
                (r.1, r.2) = (end, r.2.max(w));
            }
            _ => runs.push((i.saturating_sub(1), end, w)),
        }
    }
    // A bank is as steep as it is over the road's width.
    let look = ((2.0 * half / step).round() as usize).max(1);
    let most = (f64::from(cost.bridge) / step) as usize;
    for (a, b, w) in &mut runs {
        if *w != DEEP {
            continue;
        }
        if *b - *a > most || class[*a] != DRY || class[*b] != DRY {
            let m = at[(*a + *b) / 2];
            let [x, z] = t.local([m[0], m[2]]);
            return Err(format!(
                "a road given in paths meets {:.0} m of deep water near ({x:.0}, {z:.0}), past cost.bridge ({} m): move it, raise cost.bridge, or raise deep to ford it",
                (*b - *a) as f64 * step,
                cost.bridge
            ));
        }
        let steep = |from: usize, to: usize| {
            at[to][1] - at[from][1] > f64::from(cost.grade) * look as f64 * step
        };
        loop {
            let before = (*a, *b);
            if *b - *a < most && *a >= look && steep(*a, *a - look) {
                *a -= 1;
            }
            if *b - *a < most && *b + look <= steps && steep(*b, *b + look) {
                *b += 1;
            }
            if (*a, *b) == before {
                break;
            }
        }
    }
    // A bridge takes in the fords its banks reach over.
    let mut crossings: Vec<(usize, usize, u8)> = vec![];
    for r in runs {
        match crossings.last_mut() {
            Some(last) if r.0 < last.1 => {
                *last = (last.0.min(r.0), last.1.max(r.1), last.2.max(r.2));
            }
            _ => crossings.push(r),
        }
    }
    // Each crossing's ends are points of the road; a bridge runs straight
    // between its own.
    let along = distances(&line, &road.points);
    let last = road.points.len() - 1;
    let mut laid = vec![];
    let mut next = 0;
    for (a, b, w) in crossings {
        let ends = [a, b].map(|i| i as f64 * step);
        while next <= last && (next == 0 || along[next] < ends[0] - half) {
            laid.push(road.points[next]);
            next += 1;
        }
        let first = laid.len();
        laid.push(at[a]);
        while next < last && along[next] <= ends[1] + half {
            if w == FORD && along[next] > ends[0] + half && along[next] < ends[1] - half {
                laid.push(road.points[next]);
            }
            next += 1;
        }
        laid.push(at[b]);
        let list = if w == DEEP {
            &mut road.bridges
        } else {
            &mut road.fords
        };
        list.push([first, laid.len() - 1]);
    }
    laid.extend_from_slice(&road.points[next..]);
    road.points = laid;
    road.join_repeats();
    Ok(road)
}

/// A street a [`Streets`] step lays: the points (world x and z) its line
/// runs straight between, its cross-section and how that changes along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Street {
    pub points: Vec<[f64; 2]>,
    pub section: Section,
    pub vary: Vary,
}

/// Streets laid where they are given (a district's), each a corridor of
/// its own section conformed into the ground by the grader roads are
/// ([`Grader`]); then lots between them levelled as plots are
/// ([`crate::settle::level`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Streets {
    pub streets: Vec<Street>,
    /// The profile's smoothing window in metres.
    pub smooth: f32,
    /// Lots, world x and z, convex and counter-clockwise (positive area
    /// in x, z): each levelled to its ground's mean.
    pub lots: Vec<Vec<[f64; 2]>>,
    /// Metres a levelled lot blends back to the ground over.
    pub bank: f32,
}

impl Streets {
    pub fn check(&self) -> Result<(), String> {
        for s in &self.streets {
            s.section.check()?;
            if s.points.len() < 2 || s.points.iter().flatten().any(|v| !v.is_finite()) {
                return Err("streets: a street needs at least two finite points".into());
            }
        }
        for (key, v) in [("smooth", self.smooth), ("bank", self.bank)] {
            if !(v.is_finite() && v >= 0.0) {
                return Err(format!("streets.{key} must be at least 0, got {v}"));
            }
        }
        for lot in &self.lots {
            let n = lot.len();
            let convex = n >= 3
                && lot.iter().flatten().all(|v| v.is_finite())
                && (0..n).all(|i| {
                    let (o, a, b) = (lot[i], lot[(i + 1) % n], lot[(i + 2) % n]);
                    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]) >= -1e-9
                });
            if !convex {
                return Err("streets: a lot needs three or more finite points, convex and counter-clockwise".into());
            }
        }
        Ok(())
    }

    /// Every parameter that changes what it makes.
    pub fn params(&self, h: &mut og_core::hash::StableHasher) {
        for v in [self.smooth, self.bank] {
            h.write_u32(v.to_bits());
        }
        h.write_u64(self.streets.len() as u64);
        for s in &self.streets {
            s.section.params(h);
            s.vary.params(h);
            h.write_u64(s.points.len() as u64);
            for p in &s.points {
                h.write_u64(p[0].to_bits());
                h.write_u64(p[1].to_bits());
            }
        }
        h.write_u64(self.lots.len() as u64);
        for lot in &self.lots {
            h.write_u64(lot.len() as u64);
            for p in lot {
                h.write_u64(p[0].to_bits());
                h.write_u64(p[1].to_bits());
            }
        }
    }

    /// Lays the streets over `height` at its grade, straight between their
    /// points, and levels the lots off them; answers the streets' weight
    /// and distance fields ([`Grader`]).
    pub fn run(
        &self,
        lattice: &Lattice,
        height: &mut Field<f32>,
    ) -> Result<(Field<f32>, Field<f32>), String> {
        let grader = self.grade(lattice, height)?;
        let blocked = Field {
            region: height.region,
            data: grader.weight.data.iter().map(|&w| w > 0.0).collect(),
        };
        crate::settle::level(lattice, height, &blocked, &self.lots, self.bank);
        Ok((grader.weight, grader.distance))
    }

    /// These with the lattice's zero `half` metres before the world's.
    pub fn about(&self, half: [f64; 2]) -> Streets {
        let mut out = self.clone();
        let points = (out.streets.iter_mut().flat_map(|s| &mut s.points))
            .chain(out.lots.iter_mut().flatten());
        for p in points {
            *p = [p[0] + half[0], p[1] + half[1]];
        }
        out
    }

    /// The streets as they lie on `height`, the ground [`Self::run`] left.
    pub fn laid(&self, lattice: &Lattice, height: &Field<f32>) -> Result<Pavement, String> {
        Ok(self.grade(lattice, &mut height.clone())?.into_laid())
    }

    fn grade<'a>(
        &self,
        lattice: &'a Lattice,
        height: &mut Field<f32>,
    ) -> Result<Grader<'a>, String> {
        self.check()?;
        let profile = Profile {
            height: Height::Ground,
            smooth: self.smooth,
            ..Profile::default()
        };
        let mut grader = Grader::new(lattice, height.region, &[]);
        for (i, s) in (0..).zip(&self.streets) {
            let road = given(lattice, height, &s.points);
            let vary = Vary {
                seed: s.vary.seed.wrapping_add(i),
                ..s.vary
            };
            grader.lay(height, &road, PathKind::Linear, &profile, &s.section, &vary)?;
        }
        Ok(grader)
    }
}
