//! Unsplit finite-volume Saint-Venant flow on square cells, which may differ
//! in size: water passes through each edge two of them share. Hydrostatic
//! reconstruction (Audusse et al., 2004) balances pressure against the bed
//! slope, including at the edge of a lake. Each cell's velocity runs on to
//! its edges along a slope no steeper than its neighbours ask for: taken as
//! the same all through, the cells held a river back harder than its bed.
//!
//! The bed holds the water back by `drag · u²`, a square law of its speed
//! (Chézy): what a slope `S` keeps moving at `u` in a depth `h` has
//! `drag = g S h / u²`. A film is held by the water's own thickness besides,
//! `3 ν u / h` (Nusselt): microns of it would run as fast as a jet else.

use og_core::glam::Vec2;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// Bed elevation (m).
    pub bed: f32,
    /// Water column (m).
    pub depth: f32,
    /// Depth times velocity in increasing column and row directions (m²/s).
    pub momentum: Vec2,
}

const DRY: f32 = 1e-6;

/// A change of a cell too slow to be made (m/s and m²/s²): a few roundings of
/// a river a metre deep, which never otherwise ended. It is a rate, so what
/// rests at one length of step rests at every other.
const STILL: f32 = 3e-5;

/// A number no block's water was given before, whatever river it is of. One
/// brought back from a save would come to a count of its steps again.
fn stamp() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// Three times the kinematic viscosity of water at 10 °C (m²/s).
const VISCOUS: f32 = 3.0 * 1.3e-6;

/// Cells that wake and rest together: a run of the curve they are in order
/// of, so a patch of the river.
pub(super) const BLOCK: usize = 64;

impl Cell {
    pub fn velocity(self) -> Vec2 {
        if self.depth > DRY {
            self.momentum / self.depth
        } else {
            Vec2::ZERO
        }
    }
}

/// What is under a cell and does not change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    /// How much of the cell holds water (m²).
    pub area: f32,
    /// The middle of that part.
    pub middle: Vec2,
    /// How wide that part is to water along x and along y (m).
    pub span: Vec2,
    /// How it holds the water back, over the square of the water's speed.
    pub drag: f32,
    /// The water that comes in over it (m/s).
    pub gain: f32,
}

/// An edge water passes through, from the cell on its low side to the one on
/// its high side along x (or y). What no face opens is bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub low: u32,
    pub high: u32,
    pub along_y: bool,
    /// How much of it is open (m).
    pub length: f32,
    /// The mean height of the bed under what is open, None where it steps
    /// between the two cells' own.
    pub bed: Option<f32>,
    /// Where it lies along the axis it faces.
    pub at: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Edit the fluid cells in place without resizing.
    pub cells: Vec<Cell>,
    beds: Arc<[Bed]>,
    faces: Arc<[Face]>,
    kinds: Vec<Kind>,
    ways: Arc<[Way]>,
    /// From the middle of each face's cells to it, along the axis it faces.
    reaches: Arc<[[f32; 2]]>,
    /// The bank along each cell, out of the water and as long as it is: what
    /// the cell's open edges leave of a closed outline.
    banks: Arc<[Vec2]>,
    /// How much of each cell lies between banks that face each other along x
    /// and along y (m). They cancel in `banks`.
    between: Arc<[Vec2]>,
    /// The edges of each cell over its area (1/m).
    narrow: Arc<[f32]>,
    /// Integrated outlet volume per transverse strip, reset every step.
    pub(super) escaped: Vec<f32>,
    patches: Arc<Patches>,
    /// How often the fastest wave of each block crosses its cell in a second.
    rates: Vec<f32>,
    /// The blocks whose water moved in the last substep, or was moved since.
    moved: Vec<bool>,
    /// A number no other state of the block's water has ([`stamp`]).
    stamps: Vec<u64>,
    /// What pours into cells from above in a second.
    pours: Vec<(u32, Change)>,
}

/// How the cells' blocks lie. Its faces are in the order of their low cells,
/// a block's own in one run.
#[derive(Clone, Debug, Default, PartialEq)]
struct Patches {
    /// Where each block's faces begin, and where the last one's end.
    faces: Vec<u32>,
    /// The blocks with a cell within two faces of one of each block's, itself
    /// too: a cell's change is of the water that far around it.
    near: Vec<Vec<u32>>,
    /// The faces to cells a fall drains, and the cells that are parts of
    /// others.
    drains: Vec<u32>,
    parts: Vec<(u32, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Fluid,
    Wall,
    Reservoir,
    Outfall(u16),
    /// Too small for a cell of its own: one with the cell of this index.
    Part(u32),
}

/// What passes through a face, as the kinds of its cells have it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Shut,
    Open,
}

/// The edges worked out side by side: as many as wide registers hold.
const WIDTH: usize = 8;

/// Per-face flux in the solver, integrated over face length and time at an outfall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Transfer {
    pub volume: f32,
    pub momentum: Vec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Change {
    depth: f32,
    momentum: Vec2,
}

/// How a cell's velocity changes to its neighbours', to the low side and to
/// the high: its x and y along x, then along y, each times the length of the
/// edge between, and those lengths (m).
#[derive(Clone, Copy)]
struct Changing {
    sum: [Wide<4>; 2],
    open: [Wide<4>; 2],
}

impl Changing {
    const NONE: Self = Self {
        sum: [Wide::ZERO; 2],
        open: [Wide::ZERO; 2],
    };
}

#[derive(Default)]
struct Work {
    velocity: Vec<Vec2>,
    changing: Vec<Changing>,
    /// The gentler of the two sides' changes per metre, along x and y.
    slopes: Vec<[Vec2; 2]>,
    changes: Vec<Change>,
    /// The blocks that moved, those worked out for it, those near these, and
    /// room to find them in.
    stirred: Vec<u32>,
    awake: Vec<u32>,
    reach: Vec<u32>,
    marks: Vec<bool>,
}

impl Grid {
    /// A dry cell over each of `beds`, joined at `faces`.
    pub fn new(beds: Vec<Bed>, faces: Vec<Face>) -> Self {
        assert!(beds.iter().all(|b| b.area.is_finite() && b.area >= 0.0));
        let mut grid = Self {
            cells: vec![Cell::default(); beds.len()],
            kinds: vec![Kind::Fluid; beds.len()],
            beds: beds.into(),
            faces: faces.into(),
            ways: Arc::default(),
            reaches: Arc::default(),
            banks: Arc::default(),
            between: Arc::default(),
            narrow: Arc::default(),
            escaped: Vec::new(),
            patches: Arc::default(),
            rates: Vec::new(),
            moved: Vec::new(),
            stamps: Vec::new(),
            pours: Vec::new(),
        };
        grid.face_banks();
        grid
    }

    /// Replace columns with slip walls, removing their water.
    pub fn set_walls(&mut self, walls: impl IntoIterator<Item = usize>) {
        for index in walls {
            self.kinds[index] = Kind::Wall;
            self.cells[index].depth = 0.0;
            self.cells[index].momentum = Vec2::ZERO;
        }
        self.face_banks();
    }

    /// Exchange water with neighbours but hold this cell's prescribed
    /// depth and momentum fixed throughout every substep.
    pub fn set_reservoirs(&mut self, cells: impl IntoIterator<Item = usize>) {
        for index in cells {
            self.kinds[index] = Kind::Reservoir;
        }
        self.face_banks();
    }

    /// Drain each cell given into its strip.
    pub fn set_outfalls(&mut self, cells: impl IntoIterator<Item = (usize, usize)>) {
        for (index, strip) in cells {
            let strip = u16::try_from(strip).expect("strip within channel grid");
            self.kinds[index] = Kind::Outfall(strip);
        }
        self.face_banks();
    }

    pub fn set_fluid(&mut self, cells: impl IntoIterator<Item = usize>) {
        for index in cells {
            self.kinds[index] = Kind::Fluid;
        }
        self.face_banks();
    }

    /// Give each cell that holds less than half of what its square would to
    /// the neighbour it opens widest on: a step as short as it asks for would
    /// hold up the whole river.
    pub(super) fn gather(&mut self, whole: impl Fn(usize) -> f32) {
        let count = self.cells.len();
        let mut widest = vec![(0.0f32, u32::MAX); count];
        let better = |i: usize, j: usize| {
            self.kinds[i] == Kind::Fluid
                && self.kinds[j] == Kind::Fluid
                && self.beds[i].area < 0.5 * whole(i)
                && (self.beds[j].area, j) > (self.beds[i].area, i)
        };
        for face in &*self.faces {
            for (i, j) in [(face.low, face.high), (face.high, face.low)] {
                if better(i as usize, j as usize) && face.length > widest[i as usize].0 {
                    widest[i as usize] = (face.length, j);
                }
            }
        }
        let root = |mut i: usize| {
            while widest[i].1 != u32::MAX {
                i = widest[i].1 as usize;
            }
            i
        };
        let mut beds = self.beds.to_vec();
        for i in 0..count {
            let j = root(i);
            if i == j {
                continue;
            }
            let (a, b) = (self.beds[i].area, beds[j].area);
            let (small, large) = (self.cells[i], self.cells[j]);
            let share = a / (a + b);
            let mix = |x: f32, y: f32| x + (y - x) * share;
            self.cells[j] = Cell {
                bed: mix(large.bed, small.bed),
                depth: mix(large.depth, small.depth),
                momentum: large.momentum.lerp(small.momentum, share),
            };
            beds[j].middle = beds[j].middle.lerp(self.beds[i].middle, share);
            beds[j].area += a;
            beds[j].span += self.beds[i].span;
            beds[i].area = 0.0;
            self.kinds[i] = Kind::Part(j as u32);
        }
        // Side by side across an edge, two parts are no wider for it.
        for face in &*self.faces {
            let j = root(face.low as usize);
            if j == root(face.high as usize) {
                beds[j].span[usize::from(face.along_y)] -= face.length;
            }
        }
        self.faces = self
            .faces
            .iter()
            .map(|f| Face {
                low: root(f.low as usize) as u32,
                high: root(f.high as usize) as u32,
                ..*f
            })
            .filter(|f| f.low != f.high)
            .collect();
        Arc::make_mut(&mut self.faces).sort_by_key(|f| f.low);
        self.beds = beds.into();
        self.face_banks();
        self.share();
    }

    /// The cells that are parts of others read as those do.
    fn share(&mut self) {
        for &(i, j) in &self.patches.parts {
            self.cells[i as usize] = self.cells[j as usize];
        }
    }

    /// The cell that holds the water of cell `i`.
    pub(super) fn owner(&self, i: usize) -> usize {
        match self.kinds.get(i) {
            Some(Kind::Part(j)) => *j as usize,
            _ => i,
        }
    }

    /// How much of cell `i` holds water of its own (m²).
    pub(super) fn area(&self, i: usize) -> f32 {
        self.beds[i].area
    }

    #[cfg(test)]
    pub(super) fn middle(&self, i: usize) -> Vec2 {
        self.beds[i].middle
    }

    #[cfg(test)]
    pub(super) fn stirred(&self) -> usize {
        self.moved.iter().filter(|m| **m).count()
    }

    #[cfg(test)]
    pub(super) fn count_faces(&self) -> usize {
        self.faces.len()
    }

    pub(super) fn is_outfall(&self, i: usize) -> bool {
        matches!(self.kinds.get(i), Some(Kind::Outfall(_)))
    }

    pub(super) fn accepts_impulse(&self, i: usize) -> bool {
        self.kinds.get(i) == Some(&Kind::Fluid) && self.cells[i].depth > DRY
    }

    /// The water of cell `i` was changed from outside.
    pub(super) fn wake(&mut self, i: usize) {
        self.moved[i / BLOCK] = true;
        self.stamps[i / BLOCK] = stamp();
    }

    /// Any of the water may have been.
    pub(super) fn wake_all(&mut self) {
        self.moved.fill(true);
        self.stamps.fill(stamp());
    }

    /// Whether none of the water moves, nor will until something moves it.
    pub(super) fn rests(&self) -> bool {
        !self.moved.contains(&true)
    }

    /// The block whose water cell `i` reads as, and what that is stamped with.
    pub(super) fn block_of(&self, i: usize) -> u32 {
        (self.owner(i) / BLOCK) as u32
    }

    pub(super) fn stamp(&self, block: u32) -> u64 {
        self.stamps[block as usize]
    }

    /// What pours into cells from above from now on: (cell, m³/s, m⁴/s²).
    pub(super) fn pour(&mut self, into: impl Iterator<Item = (usize, f32, Vec2)>) {
        let pours: Vec<_> = into
            .map(|(i, depth, momentum)| (i as u32, Change { depth, momentum }))
            .collect();
        if pours == self.pours {
            return;
        }
        for (i, _) in std::mem::replace(&mut self.pours, pours.clone())
            .into_iter()
            .chain(pours)
        {
            self.wake(i as usize);
        }
    }

    /// The blocks near those `from`, in order.
    fn around(&self, from: &[u32], marks: &mut Vec<bool>, out: &mut Vec<u32>) {
        out.clear();
        marks.clear();
        marks.resize(self.moved.len(), false);
        for &b in from {
            for &near in &self.patches.near[b as usize] {
                marks[near as usize] = true;
            }
        }
        out.extend((0..marks.len()).filter(|&b| marks[b]).map(|b| b as u32));
    }

    fn block(&self, b: u32) -> std::ops::Range<usize> {
        let first = b as usize * BLOCK;
        first..(first + BLOCK).min(self.cells.len())
    }

    /// Advance in seconds. Bound the work for extreme inputs rather than
    /// taking an unstable last step if the CFL budget runs out.
    ///
    /// Only the water near what moved is worked out: the rest has all it had
    /// when it last came out unmoved, and would again.
    pub fn step(&mut self, dt: f32, gravity: f32) -> Transfer {
        let mut out = Transfer::default();
        self.escaped.fill(0.0);
        if !(dt > 0.0 && dt.is_finite() && gravity.is_finite()) {
            return out;
        }
        let now = stamp();
        let g = gravity.max(0.0);
        let mut remaining = dt;
        let mut work = Work::default();
        let mut any = false;
        for _ in 0..64 {
            work.stirred.clear();
            for b in 0..self.moved.len() {
                if std::mem::take(&mut self.moved[b]) {
                    work.stirred.push(b as u32);
                    self.stamps[b] = now;
                    self.rates[b] = self
                        .block(b as u32)
                        .map(|i| {
                            let cell = self.cells[i];
                            let speed =
                                cell.velocity().abs().max_element() + (g * cell.depth).sqrt();
                            0.25 * speed * self.narrow[i]
                        })
                        .fold(0.0, f32::max);
                }
            }
            let rate = self.rates.iter().copied().fold(0.0, f32::max);
            if !rate.is_finite() || (rate == 0.0 && self.pours.is_empty()) {
                break;
            }
            // Each of four sides exports at most speed * depth. Recompute
            // the bound after each update, keeping even a wet front positive.
            let sub_dt = remaining.min(0.24 / rate);
            let mut awake = std::mem::take(&mut work.awake);
            self.around(&work.stirred, &mut work.marks, &mut awake);
            if !awake.is_empty() {
                any = true;
                let mut reach = std::mem::take(&mut work.reach);
                self.around(&awake, &mut work.marks, &mut reach);
                self.pass(g, &awake, &reach, &mut work);
                work.reach = reach;
            }
            self.drain(sub_dt, &mut work, &mut out);
            for &b in &awake {
                self.moved[b as usize] = self.settle(b, sub_dt, &work.changes);
            }
            work.awake = awake;
            remaining -= sub_dt;
            if remaining <= 0.0 {
                break;
            }
        }
        for b in 0..self.moved.len() {
            if self.moved[b] {
                self.stamps[b] = now;
            }
        }
        if any {
            self.share();
        }
        out
    }

    /// Make the changes to the water of block `b`. Whether any was.
    fn settle(&mut self, b: u32, sub_dt: f32, changes: &[Change]) -> bool {
        let mut moved = false;
        for i in self.block(b) {
            if self.kinds[i] != Kind::Fluid {
                continue;
            }
            let Bed {
                area, drag, gain, ..
            } = self.beds[i];
            let cell = &mut self.cells[i];
            let rise = changes[i].depth / area + gain;
            let pull = changes[i].momentum / area;
            let held = if cell.depth > DRY {
                (drag * cell.momentum.length() + VISCOUS) / (cell.depth * cell.depth)
                    * cell.momentum
            } else {
                pull - cell.momentum
            };
            if rise.abs() <= STILL && (pull - held).abs().max_element() <= STILL {
                continue;
            }
            moved = true;
            cell.depth = (cell.depth + sub_dt * rise).max(0.0);
            let momentum = cell.momentum + sub_dt * pull;
            // The drag at the speed it leaves: it slows the water, never
            // turns it round, and what it balances it balances at any step.
            cell.momentum = if cell.depth <= DRY {
                Vec2::ZERO
            } else {
                let over = sub_dt / (cell.depth * cell.depth);
                let thick = 1.0 + over * VISCOUS;
                let rough = over * drag * momentum.length();
                momentum * (2.0 / (thick + (thick * thick + 4.0 * rough).sqrt()))
            };
        }
        moved
    }

    /// What drains into a fall over a substep, asleep above it or not.
    fn drain(&mut self, sub_dt: f32, work: &mut Work, out: &mut Transfer) {
        for &k in &self.patches.drains {
            let face = self.faces[k as usize];
            let n = if face.along_y { Vec2::Y } else { Vec2::X };
            let (strip, from, n) = match [face.low, face.high].map(|i| self.kinds[i as usize]) {
                [Kind::Outfall(strip), _] => (strip, face.high as usize, -n),
                [_, Kind::Outfall(strip)] => (strip, face.low as usize, n),
                _ => continue,
            };
            let mut spare = Change::default();
            let change = work.changes.get_mut(from).unwrap_or(&mut spare);
            self.escaped[usize::from(strip)] +=
                out.drain(self.cells[from], n, change, face.length, sub_dt);
        }
    }

    /// The force on each cell's water but its bed's drag, over the water's
    /// density (m⁴/s²).
    pub fn pull(&self, gravity: f32) -> Vec<Vec2> {
        let mut work = Work::default();
        let all: Vec<u32> = (0..self.moved.len() as u32).collect();
        self.pass(gravity, &all, &all, &mut work);
        work.changes.iter().map(|c| c.momentum).collect()
    }

    /// Water through the faces between cells `side` puts apart, low to high (m3/s).
    #[cfg(test)]
    pub fn through(&self, g: f32, side: impl Fn(usize) -> Option<bool>) -> f32 {
        let mut work = Work::default();
        let all: Vec<u32> = (0..self.moved.len() as u32).collect();
        self.pass(g, &all, &all, &mut work);
        let mut q = 0.0;
        for (k, face) in self.faces.iter().enumerate() {
            let (i, j) = (face.low as usize, face.high as usize);
            let (Some(a), Some(b)) = (side(i), side(j)) else {
                continue;
            };
            if self.ways[k] == Way::Open && a != b {
                q += self.edges(k, &[*face], &work).across(g).depth.0[0]
                    * if b { 1.0 } else { -1.0 };
            }
        }
        q
    }

    #[cfg(test)]
    pub fn drag(&self, i: usize) -> f32 {
        self.beds[i].drag
    }

    pub fn set_drag(&mut self, drag: impl Fn(usize) -> f32) {
        for (i, bed) in Arc::make_mut(&mut self.beds).iter_mut().enumerate() {
            bed.drag = drag(i);
        }
    }

    /// The faces of block `b`, [`WIDTH`] at a time, and the index of the first.
    fn faces_of(&self, b: u32) -> impl Iterator<Item = (usize, &[Face])> {
        let [from, to] = [0, 1].map(|k| self.patches.faces[b as usize + k] as usize);
        self.faces[from..to]
            .chunks(WIDTH)
            .enumerate()
            .map(move |(i, faces)| (from + i * WIDTH, faces))
    }

    /// What changes the water of the blocks `awake` in a second, `reach`
    /// being the blocks near those. The others' changes come out wrong.
    fn pass(&self, g: f32, awake: &[u32], reach: &[u32], work: &mut Work) {
        let count = self.cells.len();
        work.velocity.resize(count, Vec2::ZERO);
        work.changing.resize(count, Changing::NONE);
        work.slopes.resize(count, Default::default());
        work.changes.resize(count, Change::default());
        for &b in reach {
            for i in self.block(b) {
                work.velocity[i] = self.cells[i].velocity();
                work.changing[i] = Changing::NONE;
                work.changes[i] = Change::default();
            }
        }
        self.steepen(reach, work);
        for &b in reach {
            for (first, faces) in self.faces_of(b) {
                let through = self.edges(first, faces, work).across(g);
                let changes = &mut work.changes;
                for (k, (face, way)) in faces.iter().zip(&self.ways[first..]).enumerate() {
                    if *way == Way::Shut {
                        continue;
                    }
                    let (i, j) = (face.low as usize, face.high as usize);
                    changes[i].depth -= through.depth.0[k];
                    changes[j].depth += through.depth.0[k];
                    changes[i].momentum -= Vec2::new(through.low[0].0[k], through.low[1].0[k]);
                    changes[j].momentum += Vec2::new(through.high[0].0[k], through.high[1].0[k]);
                }
            }
        }
        let changes = &mut work.changes;
        for i in awake.iter().flat_map(|&b| self.block(b)) {
            if self.kinds[i] != Kind::Fluid {
                continue;
            }
            let (cell, bank, between) = (self.cells[i], self.banks[i], self.between[i]);
            if bank != Vec2::ZERO {
                changes[i].momentum -= reflection(cell, bank, g);
            }
            for bank in [Vec2::new(between.x, 0.0), Vec2::new(0.0, between.y)] {
                if bank != Vec2::ZERO {
                    changes[i].momentum -=
                        reflection(cell, bank, g) + reflection(cell, -bank, g);
                }
            }
        }
        for &(i, pour) in &self.pours {
            changes[i as usize].depth += pour.depth;
            changes[i as usize].momentum += pour.momentum;
        }
    }

    /// `faces`, from the one of index `first` on, and the water either side.
    #[inline(always)]
    fn edges(&self, first: usize, faces: &[Face], work: &Work) -> Edges {
        let mut edges = Edges::NONE;
        for (k, face) in faces.iter().enumerate() {
            let (i, j) = (face.low as usize, face.high as usize);
            let (low, high) = (self.cells[i], self.cells[j]);
            let axis = usize::from(face.along_y);
            let [to_low, to_high] = self.reaches[first + k];
            let vl = work.velocity[i] + work.slopes[i][axis] * to_low;
            let vr = work.velocity[j] + work.slopes[j][axis] * to_high;
            edges.normal[axis].0[k] = 1.0;
            edges.length.0[k] = face.length;
            edges.sill.0[k] = face.bed.unwrap_or_else(|| low.bed.max(high.bed));
            edges.bed[0].0[k] = low.bed;
            edges.bed[1].0[k] = high.bed;
            edges.depth[0].0[k] = low.depth;
            edges.depth[1].0[k] = high.depth;
            edges.velocity[0][0].0[k] = vl.x;
            edges.velocity[0][1].0[k] = vl.y;
            edges.velocity[1][0].0[k] = vr.x;
            edges.velocity[1][1].0[k] = vr.y;
        }
        edges
    }

    /// Find the bank along each cell, once its kinds are set. A cell's open
    /// edges and its bank close about it, so still water pushes it nowhere
    /// whatever way the bank runs.
    fn face_banks(&mut self) {
        let mut banks = vec![Vec2::ZERO; self.cells.len()];
        let mut round = vec![0.0f32; self.cells.len()];
        // What is open along x and y, to the low side and the high.
        let mut open = vec![[Vec2::ZERO; 2]; self.cells.len()];
        for face in &*self.faces {
            let n = face.length * if face.along_y { Vec2::Y } else { Vec2::X };
            let wall = |i: u32| self.kinds.get(i as usize).is_none_or(|k| *k == Kind::Wall);
            if wall(face.low) || wall(face.high) {
                continue;
            }
            for (i, way) in [(face.low as usize, 1.0), (face.high as usize, -1.0)] {
                banks[i] -= way * n;
                round[i] += face.length;
                open[i][usize::from(way > 0.0)][usize::from(face.along_y)] += face.length;
            }
        }
        let between: Vec<Vec2> = self
            .beds
            .iter()
            .zip(&open)
            .map(|(bed, [low, high])| (bed.span - low.max(*high)).max(Vec2::ZERO))
            .collect();
        for (round, between) in round.iter_mut().zip(&between) {
            *round += 2.0 * between.element_sum();
        }
        for ((bank, round), bed) in banks.iter_mut().zip(&mut round).zip(&*self.beds) {
            if bank.length_squared() < 1e-8 * bed.area {
                *bank = Vec2::ZERO;
            }
            *round = if bed.area > 0.0 {
                (*round + bank.length()) / bed.area
            } else {
                0.0
            };
        }
        // A held cell is as wide as those it hands its water to.
        let mut narrow = round.clone();
        for (i, kind) in self.kinds.iter().enumerate() {
            if *kind != Kind::Fluid {
                narrow[i] = 0.0;
            }
        }
        for face in &*self.faces {
            for (i, j) in [(face.low, face.high), (face.high, face.low)] {
                let (i, j) = (i as usize, j as usize);
                if self.kinds.get(i) == Some(&Kind::Reservoir)
                    && self.kinds.get(j) == Some(&Kind::Fluid)
                {
                    narrow[i] = narrow[i].max(round[j]);
                }
            }
        }
        self.ways = self
            .faces
            .iter()
            .map(
                |face| match [face.low, face.high].map(|i| self.kinds[i as usize]) {
                    [Kind::Wall | Kind::Outfall(_), _] | [_, Kind::Wall | Kind::Outfall(_)] => {
                        Way::Shut
                    }
                    _ => Way::Open,
                },
            )
            .collect();
        self.reaches = self
            .faces
            .iter()
            .map(|face| {
                [face.low, face.high]
                    .map(|i| face.at - self.beds[i as usize].middle[usize::from(face.along_y)])
            })
            .collect();
        self.lay_blocks();
        self.banks = banks.into();
        self.between = between.into();
        self.narrow = narrow.into();
    }

    fn lay_blocks(&mut self) {
        let count = self.cells.len().div_ceil(BLOCK);
        let block = |i: u32| i / BLOCK as u32;
        let faces = (0..=count as u32)
            .map(|b| self.faces.partition_point(|f| block(f.low) < b) as u32)
            .collect();
        let mut beside = vec![Vec::new(); self.cells.len()];
        for face in &*self.faces {
            beside[face.low as usize].push(face.high);
            beside[face.high as usize].push(face.low);
        }
        let mut near: Vec<Vec<u32>> = (0..count as u32).map(|b| vec![b]).collect();
        for (i, cells) in beside.iter().enumerate() {
            let near = &mut near[i / BLOCK];
            for &j in cells {
                near.push(block(j));
                near.extend(beside[j as usize].iter().map(|&k| block(k)));
            }
        }
        for near in &mut near {
            near.sort_unstable();
            near.dedup();
        }
        let falls = |i: u32| matches!(self.kinds[i as usize], Kind::Outfall(_));
        let runs = |i: u32| self.kinds[i as usize] == Kind::Fluid;
        self.patches = Arc::new(Patches {
            faces,
            near,
            drains: (0..self.faces.len() as u32)
                .filter(|&k| {
                    let Face { low, high, .. } = self.faces[k as usize];
                    (falls(low) && runs(high)) || (runs(low) && falls(high))
                })
                .collect(),
            parts: (0..self.cells.len() as u32)
                .filter_map(|i| match self.kinds[i as usize] {
                    Kind::Part(j) => Some((i, j)),
                    _ => None,
                })
                .collect(),
        });
        self.moved = vec![true; count];
        self.rates = vec![0.0; count];
        self.stamps = vec![stamp(); count];
    }

    fn steepen(&self, reach: &[u32], work: &mut Work) {
        let Work {
            velocity,
            changing,
            slopes,
            ..
        } = work;
        for &b in reach {
            for (first, faces) in self.faces_of(b) {
                // The run between the middles, the change over it, x and y.
                let mut run: Wide = Wide::ZERO;
                let mut change: [Wide; 2] = [Wide::ZERO; 2];
                let mut length: Wide = Wide::ZERO;
                let reaches = &self.reaches[first..first + faces.len()];
                for (k, (face, [to_low, to_high])) in faces.iter().zip(reaches).enumerate() {
                    let over = velocity[face.high as usize] - velocity[face.low as usize];
                    run.0[k] = to_low - to_high;
                    change[0].0[k] = over.x;
                    change[1].0[k] = over.y;
                    length.0[k] = face.length;
                }
                let [x, y] = change.map(|change| change / run * length);
                for (k, (face, way)) in faces.iter().zip(&self.ways[first..]).enumerate() {
                    let (i, j) = (face.low as usize, face.high as usize);
                    if *way == Way::Open
                        && run.0[k] > 0.0
                        && self.cells[i].depth > DRY
                        && self.cells[j].depth > DRY
                    {
                        let at = 2 * usize::from(face.along_y);
                        for (side, cell) in [(1, i), (0, j)] {
                            let Changing { sum, open } = &mut changing[cell];
                            sum[side].0[at] += x.0[k];
                            sum[side].0[at + 1] += y.0[k];
                            open[side].0[at] += length.0[k];
                            open[side].0[at + 1] += length.0[k];
                        }
                    }
                }
            }
        }
        for &b in reach {
            let block = self.block(b);
            for (slopes, Changing { sum, open }) in
                slopes[block.clone()].iter_mut().zip(&changing[block])
            {
                let [low, high] = [0, 1].map(|side| sum[side] / open[side].max(Wide([1e-6; 4])));
                let [xx, xy, yx, yy] = gentler(low, high).0;
                *slopes = [Vec2::new(xx, xy), Vec2::new(yx, yy)];
            }
        }
    }
}

/// The gentler of two slopes of one sign, none between two that differ:
/// along it to a cell's edge a value stays between its neighbours'.
#[inline(always)]
fn gentler<const N: usize>(a: Wide<N>, b: Wide<N>) -> Wide<N> {
    let less = b.map(f32::abs).above(a.map(f32::abs));
    let gentler = Wide::pick(less, a, b);
    Wide::pick((a * b).above(Wide::ZERO), gentler, Wide::ZERO)
}

impl Transfer {
    // One-way, zero-gradient outlet. Pressure cancels the interior static
    // pressure as in across(). Debit exactly the advective flux we hand on.
    fn drain(&mut self, cell: Cell, n: Vec2, change: &mut Change, length: f32, dt: f32) -> f32 {
        let q = cell.momentum.dot(n).max(0.0);
        let momentum = q * cell.velocity();
        change.depth -= length * q;
        change.momentum -= length * momentum;
        let area_time = length * dt;
        self.volume += q * area_time;
        self.momentum += momentum * area_time;
        q * area_time
    }
}

// Rusanov flux against a ghost with reversed velocity across the bank. Mass and
// tangential flux vanish; omit the cell's own static pressure as in across().
fn reflection(cell: Cell, bank: Vec2, g: f32) -> Vec2 {
    let length = bank.length();
    let u = cell.velocity().dot(bank) / length;
    let speed = u.abs() + (g * cell.depth).sqrt();
    bank * (cell.depth * u * (u + speed))
}

/// A number for each of [`WIDTH`] edges. Every operation runs over all of
/// them on its own, which is what the compiler gives to wide registers.
#[derive(Clone, Copy)]
struct Wide<const N: usize = WIDTH>([f32; N]);

impl<const N: usize> Wide<N> {
    const ZERO: Self = Self([0.0; N]);

    #[inline(always)]
    fn with(self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self(std::array::from_fn(|k| f(self.0[k], other.0[k])))
    }

    #[inline(always)]
    fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self(self.0.map(f))
    }

    #[inline(always)]
    fn max(self, other: Self) -> Self {
        self.with(other, |a, b| if a > b { a } else { b })
    }

    /// All ones where it is above `other`.
    #[inline(always)]
    fn above(self, other: Self) -> [u32; N] {
        std::array::from_fn(|k| u32::from(self.0[k] > other.0[k]).wrapping_neg())
    }

    #[inline(always)]
    fn pick(mask: [u32; N], a: Self, b: Self) -> Self {
        Self(std::array::from_fn(|k| {
            f32::from_bits((a.0[k].to_bits() & mask[k]) | (b.0[k].to_bits() & !mask[k]))
        }))
    }
}

macro_rules! widely {
    ($($name:ident $call:ident $op:tt),*) => {$(
        impl<const N: usize> std::ops::$name for Wide<N> {
            type Output = Self;
            #[inline(always)]
            fn $call(self, other: Self) -> Self {
                self.with(other, |a, b| a $op b)
            }
        }
    )*};
}
widely!(Add add +, Sub sub -, Mul mul *, Div div /);

impl<const N: usize> std::ops::Mul<Wide<N>> for f32 {
    type Output = Wide<N>;
    #[inline(always)]
    fn mul(self, wide: Wide<N>) -> Wide<N> {
        wide.map(|x| self * x)
    }
}

/// [`WIDTH`] edges and the water either side of each, the low side's first.
struct Edges {
    /// 1 along the axis each faces, x or y, 0 along the other.
    normal: [Wide; 2],
    length: Wide,
    /// The bed it passes over.
    sill: Wide,
    bed: [Wide; 2],
    depth: [Wide; 2],
    /// At the edge, along x and y.
    velocity: [[Wide; 2]; 2],
}

/// What passes through [`Edges`]: water to the high side, and the momentum
/// the low side loses and the high gains by it and by the pressure there.
struct Through {
    depth: Wide,
    low: [Wide; 2],
    high: [Wide; 2],
}

impl Edges {
    const NONE: Self = Self {
        normal: [Wide::ZERO; 2],
        length: Wide::ZERO,
        sill: Wide::ZERO,
        bed: [Wide::ZERO; 2],
        depth: [Wide::ZERO; 2],
        velocity: [[Wide::ZERO; 2]; 2],
    };

    fn across(&self, g: f32) -> Through {
        let over = |side: usize| {
            let left = (self.depth[side] - (self.sill - self.bed[side])).max(Wide::ZERO);
            Wide::pick(
                self.depth[side].above(Wide([DRY; WIDTH])),
                left,
                Wide::ZERO,
            )
        };
        let (hl, hr) = (over(0), over(1));
        let [vl, vr] = self.velocity;
        let n = self.normal;
        let ul = vl[0] * n[0] + vl[1] * n[1];
        let ur = vr[0] * n[0] + vr[1] * n[1];
        let wave = |u: Wide, h: Wide| u.map(f32::abs) + (g * h).map(f32::sqrt);
        let speed = wave(ul, hl).max(wave(ur, hr));
        // The momentum along the edge goes with the water through it (the
        // contact wave of Toro's HLLC). Spread as fast as a wave runs, a
        // river's banks held back its middle many times harder than its bed
        // does.
        let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
        // Over an edge deeper than the cell is, no more leaves than it holds.
        let up = depth.above(Wide::ZERO);
        let held = 2.0 * Wide::pick(up, self.depth[0], self.depth[1]);
        let edge = Wide::pick(up, hl, hr);
        let kept = Wide::pick(edge.above(held), held / edge, Wide([1.0; WIDTH]));
        let depth = depth * kept;
        let through = 0.5 * (hl * ul * ul + hr * ur * ur - speed * (hr * ur - hl * ul)) * kept;
        // Hydrostatic source correction adds p(original) - p(reconstructed)
        // on each side. The original pressures cancel on opposite faces of a
        // cell, leaving half the reconstructed pressure jump pushing both
        // cells.
        let pressure = (0.25 * g) * (hr - hl) * (hr + hl);
        let [low, high] = [1.0, -1.0].map(|way: f32| {
            [0, 1].map(|axis| {
                let n = n[axis];
                let along = Wide::pick(up, vl[axis] - n * ul, vr[axis] - n * ur);
                self.length * (n * through + along * depth + way * (n * pressure))
            })
        });
        Through {
            depth: self.length * depth,
            low,
            high,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Row by row, `spacing` apart.
    fn lattice(columns: usize, rows: usize, spacing: f32) -> Grid {
        let mut faces = Vec::new();
        for i in 0..columns * rows {
            let (x, y) = (i % columns, i / columns);
            let mut join = |low: usize, high: usize, along_y| {
                faces.push(Face {
                    low: low as u32,
                    high: high as u32,
                    along_y,
                    length: spacing,
                    bed: None,
                    at: spacing
                        * (if along_y {
                            low / columns
                        } else {
                            low % columns
                        } + 1) as f32,
                });
            };
            for (at, stride, count, along_y) in [(x, 1, columns, false), (y, columns, rows, true)] {
                if at + 1 < count {
                    join(i, i + stride, along_y);
                }
            }
        }
        let beds = (0..columns * rows)
            .map(|i| Bed {
                area: spacing * spacing,
                middle: spacing * Vec2::new((i % columns) as f32 + 0.5, (i / columns) as f32 + 0.5),
                span: Vec2::splat(spacing),
                drag: 0.0,
                gain: 0.0,
            })
            .collect();
        Grid::new(beds, faces)
    }

    fn totals(grid: &Grid) -> (f64, Vec2) {
        let area = grid.beds[0].area;
        let mut volume = 0.0;
        let mut momentum = Vec2::ZERO;
        for cell in &grid.cells {
            assert!(cell.depth.is_finite() && cell.depth >= 0.0);
            assert!(cell.momentum.is_finite());
            volume += f64::from(cell.depth * area);
            momentum += cell.momentum * area;
        }
        (volume, momentum)
    }

    #[test]
    fn banks_a_cell_apart_stop_water_between_them() {
        for (columns, rows, across) in [(9, 1, Vec2::Y), (1, 9, Vec2::X)] {
            let mut grid = lattice(columns, rows, 0.5);
            grid.cells.fill(Cell {
                bed: 0.0,
                depth: 1.0,
                momentum: 0.5 * across,
            });
            let (volume, before) = totals(&grid);
            for _ in 0..6 {
                grid.step(0.1, 9.81);
            }
            let (after, momentum) = totals(&grid);
            assert!((after - volume).abs() < 1e-6);
            assert!(momentum.dot(across).abs() < 0.05 * before.dot(across));
        }
    }

    #[test]
    fn outfalls_export_only_outward_flow_and_carry_tangential_momentum() {
        for (index, n) in [(1, -Vec2::Y), (3, -Vec2::X), (5, Vec2::X), (7, Vec2::Y)] {
            for speed in [-2.0, 2.0] {
                let mut grid = lattice(3, 3, 2.0);
                let velocity = n * speed + n.perp() * 0.5;
                grid.cells.fill(Cell {
                    depth: 0.75,
                    momentum: velocity * 0.75,
                    bed: 0.0,
                });
                for i in 0..9 {
                    if i != 4 {
                        grid.set_walls([i]);
                    }
                }
                grid.escaped.resize(1, 0.0);
                grid.set_outfalls([(index, 0)]);
                let out = grid.step(0.01, 9.81);
                let volume = if speed > 0.0 { 0.03 } else { 0.0 };
                assert!((out.volume - volume).abs() < 1e-6);
                assert!((out.momentum - velocity * volume).length() < 1e-6);
                assert!((4.0 * grid.cells[4].depth + volume - 3.0).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn prescribed_inlet_and_outlet_sustain_uniform_flow_across_substeps() {
        let mut grid = lattice(7, 1, 0.5);
        for cell in &mut grid.cells {
            cell.depth = 1.0;
            cell.momentum = Vec2::X;
        }
        grid.set_reservoirs([0, 6]);
        let before = grid.clone();
        grid.step(0.5, 9.81);
        assert_eq!(grid.cells, before.cells);
        grid.cells[0].depth = 2.0;
        grid.wake(0);
        grid.step(0.1, 9.81);
        assert_eq!(grid.cells[0].depth, 2.0);
        assert_eq!(grid.cells[0].momentum, Vec2::X);
        assert!(grid.cells[1].depth > 1.0);
    }

    #[test]
    fn lake_at_rest_on_a_slope_with_dry_banks() {
        let mut grid = lattice(13, 9, 0.5);
        for (i, c) in grid.cells.iter_mut().enumerate() {
            c.bed = (i % 13 + 2 * (i / 13)) as f32 / 16.0;
            c.depth = (1.0 - c.bed).max(0.0);
        }
        grid.set_walls([30]);
        let before = grid.clone();
        grid.step(1.0, 9.81);
        assert_eq!(grid.cells, before.cells);
    }

    #[test]
    fn off_centre_dam_break_wraps_around_a_wall() {
        let mut grid = lattice(19, 13, 0.25);
        for y in 0..13 {
            if y < 7 {
                for x in 0..5 {
                    grid.cells[y * 19 + x].depth = 1.5;
                }
            }
            if y < 9 {
                grid.set_walls([y * 19 + 6]);
            }
        }
        let (volume, _) = totals(&grid);
        let mut replay = grid.clone();
        for _ in 0..10 {
            grid.step(0.1, 9.81);
            replay.step(0.1, 9.81);
            assert!((totals(&grid).0 - volume).abs() < 1e-5);
        }
        assert_eq!(grid, replay);
        for y in 0..9 {
            assert_eq!(grid.cells[y * 19 + 6], Cell::default());
        }
        assert!(grid.cells[10 * 19 + 8].momentum.x > 0.0);
        assert!(grid.cells[9 * 19 + 4].momentum.y > 0.0);
    }

    #[test]
    fn flat_bed_conserves_both_momentum_components_before_waves_hit_walls() {
        let mut grid = lattice(15, 11, 0.5);
        for cell in &mut grid.cells {
            cell.depth = 1.0;
        }
        grid.cells[5 * 15 + 7].depth = 2.0;
        grid.cells[5 * 15 + 7].momentum = Vec2::new(1.5, -0.5);
        let (volume, momentum) = totals(&grid);
        grid.step(0.08, 9.81);
        let (after, impulse) = totals(&grid);
        assert!((after - volume).abs() < 1e-5);
        assert!((impulse - momentum).length() < 1e-6);
        assert!(grid.cells[5 * 15 + 8].momentum.y < 0.0);
    }
}
