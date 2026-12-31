//! The drainage of a height field, solved once over the field and shared by
//! fluvial erosion ([`crate::simulate`]) and the terrain's flow and water
//! ([`crate::terrain`]), so the channels erosion cuts are the ones the
//! rivers run in.
//!
//! **Depressions.** A priority flood from the roots (Barnes, Lehman & Mulla
//! 2014, *Priority-Flood*) raises every sample to the lowest level water
//! could stand at over it, with no ε: a sample in a basin keeps the basin's
//! spill level, so a lake is level and nothing is tilted to drain it.
//!
//! **Directions.** Off the lakes, water leaves a sample down the steepest
//! of the eight triangular facets around it and is split between the
//! facet's two corners by the angle of its slope, D∞ (Tarboton 1997,
//! *A new method for the determination of flow directions and upslope
//! areas in grid digital elevation models*): it runs at any angle, not on
//! the lattice's eight, and concentrates where the ground converges. On a
//! lake (or a dead-flat sample) it runs breadth first from the lake's
//! outlet, its one sample the flood reached first, back to where the flood
//! came from: all of a lake's water leaves by that outlet, so a lake that
//! rivers run into always gathers their water where its own river starts.
//!
//! **Lakes.** 8-connected runs of flooded samples at one level: the
//! neighbourhood the flood fills over.
//!
//! Only `+ - * /`, `sqrt` and comparisons, in a fixed order, so every host
//! gives the same bits.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

/// No sample.
pub(crate) const NONE: u32 = u32::MAX;

/// The eight neighbours, in a fixed order.
pub(crate) const NEIGHBOURS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Orders f32 as their values (for the flood's queue and sorts).
pub(crate) fn key(f: f32) -> u32 {
    let b = f.to_bits();
    if b >> 31 == 1 { !b } else { b | 0x8000_0000 }
}

/// D∞'s eight facets: the neighbour along an axis, the diagonal beside it
/// (indices into [`NEIGHBOURS`]) and whether the axis is x.
const FACETS: [(usize, usize, bool); 8] = [
    (4, 2, true),
    (1, 2, false),
    (1, 0, false),
    (3, 0, true),
    (3, 5, true),
    (6, 5, false),
    (6, 7, false),
    (4, 7, true),
];

/// `atan(x)` in radians, `x` any sign ([`crate::analyse::atan_degrees`]).
fn atan(x: f32) -> f32 {
    let r = crate::analyse::atan_degrees(x.abs()) * (std::f32::consts::PI / 180.0);
    if x < 0.0 { -r } else { r }
}

/// One of [`FACETS`] on a field's cells.
struct Facet {
    axis: usize,
    diagonal: usize,
    /// Metres to the axis neighbour, and from it to the diagonal one.
    d1: f32,
    d2: f32,
    /// The angle between the two.
    alpha: f32,
    /// Tangents of a slope's angle surely inside the facet, and the least
    /// surely past its diagonal: [`atan`] rounds by far less than what they
    /// leave between them, where [`Facet::way`] asks it.
    inside: [f32; 2],
    past: f32,
}

/// Where a facet's steepest slope points.
enum Way {
    Axis,
    Diagonal,
    Between,
}

impl Facet {
    fn new(axis: usize, diagonal: usize, d1: f32, d2: f32) -> Facet {
        let t = d2 / d1;
        // Longer cells than these flatten the arctangent: always asked.
        let sure = (0.1..=10.0).contains(&t);
        Facet {
            axis,
            diagonal,
            d1,
            d2,
            alpha: atan(t),
            inside: if sure { [1e-6, t * 0.999] } else { [1.0, 0.0] },
            past: if sure { t * 1.001 } else { f32::INFINITY },
        }
    }

    /// The way of a slope falling `s1` along the axis and `s2` across it: by
    /// its angle, whose arctangent is taken only where the tangent does not
    /// already tell.
    fn way(&self, s1: f32, s2: f32) -> Way {
        if s1 <= 0.0 {
            return Way::Diagonal;
        }
        if s2 <= 0.0 {
            return Way::Axis;
        }
        let tangent = s2 / s1;
        if tangent >= self.inside[0] && tangent <= self.inside[1] {
            return Way::Between;
        }
        if tangent > self.past {
            return Way::Diagonal;
        }
        let r = atan(tangent);
        if r <= 0.0 {
            Way::Axis
        } else if r >= self.alpha {
            Way::Diagonal
        } else {
            Way::Between
        }
    }
}

/// A field's drainage ([`Drainage::solve`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct Drainage {
    /// The level water stands at over each sample: its height, or the
    /// spill level of the lake over it.
    pub level: Vec<f32>,
    /// Each sample's receivers (`NONE` past the last; both at a root) and
    /// the share of its water the first takes.
    pub to: Vec<[u32; 2]>,
    pub share: Vec<f32>,
    /// Every sample, each after every sample it drains to (roots first).
    pub order: Vec<u32>,
    /// The samples gathered through each, itself and any inflow included.
    pub gathered: Vec<f32>,
    /// Each sample's lake ([`NONE`]: dry), and each lake's outlet: the
    /// sample its water leaves by.
    pub lake: Vec<u32>,
    pub outlets: Vec<u32>,
    // Scratch.
    parent: Vec<u32>,
    flooded: Vec<u32>,
    pending: Vec<u8>,
    donors: Vec<u32>,
    start: Vec<u32>,
}

impl Drainage {
    /// The receiver taking most of sample `i`'s water (`NONE` at a root).
    pub fn main(&self, i: usize) -> u32 {
        let [a, b] = self.to[i];
        if b != NONE && self.share[i] < 0.5 {
            b
        } else {
            a
        }
    }

    /// The samples draining to sample `i` (after [`Drainage::solve`]).
    pub fn donors(&self, i: usize) -> &[u32] {
        &self.donors[self.start[i] as usize..self.start[i + 1] as usize]
    }

    /// Solves the drainage of `h` (`cols` × `rows`, `cell` metres apart),
    /// draining to the samples `root` marks, with `inflow` samples' worth
    /// of water arriving at each sample from beyond the field (none: 0).
    pub fn solve(
        &mut self,
        h: &[f32],
        cols: usize,
        rows: usize,
        cell: [f32; 2],
        root: &[bool],
        inflow: Option<&[f32]>,
    ) {
        let n = h.len();
        self.flood(h, cols, rows, root);
        self.directions(cols, rows, cell, root);
        self.lakes(h, cols, rows);
        self.route_lakes(cols, rows);
        let whole = self.sort(n);
        debug_assert!(whole, "the drainage is a forest");
        self.gather(inflow);
    }

    /// Turns all the water of each sample of `courses` to the next of its
    /// course. False where that leads some round on itself; else
    /// [`Drainage::gather`] is due.
    pub fn keep_to<'a>(&mut self, courses: impl Iterator<Item = &'a [usize]>) -> bool {
        for w in courses.flat_map(|c| c.windows(2)) {
            self.to[w[0]] = [w[1] as u32, NONE];
            self.share[w[0]] = 1.0;
        }
        self.sort(self.to.len())
    }

    /// Gathers the water of every sample and `inflow` ([`Drainage::solve`])
    /// down the drainage.
    pub fn gather(&mut self, inflow: Option<&[f32]>) {
        self.gathered.clear();
        match inflow {
            Some(f) => self.gathered.extend(f.iter().map(|&a| 1.0 + a.max(0.0))),
            None => self.gathered.resize(self.to.len(), 1.0),
        }
        for &i in self.order.iter().rev() {
            let i = i as usize;
            let [a, b] = self.to[i];
            if a == NONE {
                continue;
            }
            let g = self.gathered[i];
            if b == NONE {
                self.gathered[a as usize] += g;
            } else {
                let s = self.share[i];
                self.gathered[a as usize] += g * s;
                self.gathered[b as usize] += g * (1.0 - s);
            }
        }
    }

    /// The priority flood: each sample's level and the neighbour the flood
    /// reached it from, a basin's samples breadth first from its pass.
    fn flood(&mut self, h: &[f32], cols: usize, rows: usize, root: &[bool]) {
        let n = h.len();
        self.level.clear();
        self.level.extend_from_slice(h);
        self.parent.clear();
        self.parent.resize(n, NONE);
        self.flooded.clear();
        let mut seen = vec![false; n];
        // The key over the index in one word, which orders as the pair does.
        let entry = |q: usize| Reverse(u64::from(key(h[q])) << 32 | q as u64);
        let mut heap = BinaryHeap::new();
        let mut pit = VecDeque::new();
        for i in 0..n {
            if root[i] {
                seen[i] = true;
                heap.push(entry(i));
            }
        }
        loop {
            let i = match pit.pop_front() {
                Some(i) => i,
                None => match heap.pop() {
                    Some(Reverse(e)) => (e & u64::from(u32::MAX)) as usize,
                    None => break,
                },
            };
            self.flooded.push(i as u32);
            let (c, r) = ((i % cols) as i32, (i / cols) as i32);
            for &(dc, dr) in &NEIGHBOURS {
                let (qc, qr) = (c + dc, r + dr);
                if qc < 0 || qr < 0 || qc >= cols as i32 || qr >= rows as i32 {
                    continue;
                }
                let q = qr as usize * cols + qc as usize;
                if seen[q] {
                    continue;
                }
                seen[q] = true;
                self.parent[q] = i as u32;
                if h[q] <= self.level[i] {
                    self.level[q] = self.level[i];
                    pit.push_back(q);
                } else {
                    heap.push(entry(q));
                }
            }
        }
    }

    /// D∞ off the flats, the flood's way back on them.
    fn directions(&mut self, cols: usize, rows: usize, cell: [f32; 2], root: &[bool]) {
        let n = self.level.len();
        self.to.clear();
        self.to.resize(n, [NONE; 2]);
        self.share.clear();
        self.share.resize(n, 1.0);
        let z = &self.level;
        let hyp = (cell[0] * cell[0] + cell[1] * cell[1]).sqrt();
        let facets = FACETS.map(|(e1, e2, x)| {
            let (d1, d2) = if x {
                (cell[0], cell[1])
            } else {
                (cell[1], cell[0])
            };
            Facet::new(e1, e2, d1, d2)
        });
        for i in 0..n {
            if root[i] {
                continue;
            }
            let (c, r) = ((i % cols) as i32, (i / cols) as i32);
            let at = |k: usize| {
                let (dc, dr) = NEIGHBOURS[k];
                let (qc, qr) = (c + dc, r + dr);
                (qc >= 0 && qr >= 0 && qc < cols as i32 && qr < rows as i32)
                    .then(|| qr as usize * cols + qc as usize)
            };
            // The steepest, and for one that splits its water the tangent
            // of its angle and the facet's own angle.
            let mut best = (0.0f32, [NONE; 2], None);
            for f in &facets {
                let (Some(q1), Some(q2)) = (at(f.axis), at(f.diagonal)) else {
                    continue;
                };
                let s1 = (z[i] - z[q1]) / f.d1;
                let s2 = (z[q1] - z[q2]) / f.d2;
                let (s, to, split) = match f.way(s1, s2) {
                    Way::Axis => (s1, [q1 as u32, NONE], None),
                    Way::Diagonal => ((z[i] - z[q2]) / hyp, [q2 as u32, NONE], None),
                    Way::Between => (
                        (s1 * s1 + s2 * s2).sqrt(),
                        [q1 as u32, q2 as u32],
                        Some((s2 / s1, f.alpha)),
                    ),
                };
                if s > best.0 {
                    best = (s, to, split);
                }
            }
            if best.0 > 0.0 {
                self.to[i] = best.1;
                if let Some((tangent, alpha)) = best.2 {
                    self.share[i] = 1.0 - atan(tangent) / alpha;
                }
            } else {
                // A flat: back the way the flood came (lakes: route_lakes).
                self.to[i] = [self.parent[i], NONE];
            }
        }
    }

    /// The lakes: 8-connected flooded samples at one level, each one's
    /// outlet the first of them the flood reached.
    fn lakes(&mut self, h: &[f32], cols: usize, rows: usize) {
        let n = h.len();
        self.lake.clear();
        self.lake.resize(n, NONE);
        self.outlets.clear();
        let mut stack = Vec::new();
        // In flood order, so each lake's first sample is its outlet.
        for &s in &self.flooded {
            let s = s as usize;
            if self.level[s] <= h[s] || self.lake[s] != NONE {
                continue;
            }
            let id = self.outlets.len() as u32;
            self.outlets.push(s as u32);
            let l = self.level[s].to_bits();
            self.lake[s] = id;
            stack.push(s);
            while let Some(i) = stack.pop() {
                let (c, r) = ((i % cols) as i32, (i / cols) as i32);
                for &(dc, dr) in &NEIGHBOURS {
                    let (qc, qr) = (c + dc, r + dr);
                    if qc < 0 || qr < 0 || qc >= cols as i32 || qr >= rows as i32 {
                        continue;
                    }
                    let q = qr as usize * cols + qc as usize;
                    if self.lake[q] == NONE && self.level[q] > h[q] && self.level[q].to_bits() == l
                    {
                        self.lake[q] = id;
                        stack.push(q);
                    }
                }
            }
        }
    }

    /// Each lake's samples drain breadth first to its outlet, which drains
    /// the way the flood came into the lake.
    fn route_lakes(&mut self, cols: usize, rows: usize) {
        let mut queue = VecDeque::new();
        let mut seen = vec![false; self.lake.len()];
        for (id, &o) in self.outlets.iter().enumerate() {
            let o = o as usize;
            self.to[o] = [self.parent[o], NONE];
            self.share[o] = 1.0;
            seen[o] = true;
            queue.push_back(o);
            while let Some(i) = queue.pop_front() {
                let (c, r) = ((i % cols) as i32, (i / cols) as i32);
                for &(dc, dr) in &NEIGHBOURS {
                    let (qc, qr) = (c + dc, r + dr);
                    if qc < 0 || qr < 0 || qc >= cols as i32 || qr >= rows as i32 {
                        continue;
                    }
                    let q = qr as usize * cols + qc as usize;
                    if !seen[q] && self.lake[q] == id as u32 {
                        seen[q] = true;
                        self.to[q] = [i as u32, NONE];
                        self.share[q] = 1.0;
                        queue.push_back(q);
                    }
                }
            }
        }
    }

    /// The samples in drainage order: each after all its receivers. Whether
    /// all have one, as they do unless water runs round on itself.
    fn sort(&mut self, n: usize) -> bool {
        self.start.clear();
        self.start.resize(n + 1, 0);
        self.pending.clear();
        self.pending.resize(n, 0);
        for (i, t) in self.to.iter().enumerate() {
            for &r in t.iter().filter(|&&r| r != NONE) {
                self.start[r as usize + 1] += 1;
                self.pending[i] += 1;
            }
        }
        for i in 0..n {
            self.start[i + 1] += self.start[i];
        }
        self.donors.clear();
        self.donors.resize(self.start[n] as usize, 0);
        let mut fill: Vec<u32> = self.start[..n].to_vec();
        for (i, t) in self.to.iter().enumerate() {
            for &r in t.iter().filter(|&&r| r != NONE) {
                self.donors[fill[r as usize] as usize] = i as u32;
                fill[r as usize] += 1;
            }
        }
        self.order.clear();
        self.order
            .extend((0..n as u32).filter(|&i| self.pending[i as usize] == 0));
        let mut j = 0;
        while j < self.order.len() {
            let i = self.order[j] as usize;
            j += 1;
            for k in self.start[i] as usize..self.start[i + 1] as usize {
                let d = self.donors[k] as usize;
                self.pending[d] -= 1;
                if self.pending[d] == 0 {
                    self.order.push(d as u32);
                }
            }
        }
        self.order.len() == n
    }
}
