//! Unsplit finite-volume Saint-Venant flow on square cells, which may differ
//! in size: water passes through each edge two of them share. Hydrostatic
//! reconstruction (Audusse et al., 2004) balances pressure against the bed
//! slope, including at the edge of a lake. Each cell's velocity runs on to
//! its edges along a slope no steeper than its neighbours ask for: taken as
//! the same all through, the cells held a river back harder than its bed.
//!
//! The bed holds the water back by `drag · u²`, a square law of its speed
//! (Chézy): what a slope `S` keeps moving at `u` in a depth `h` has
//! `drag = g S h / u²`.

use og_core::glam::Vec2;
use std::sync::Arc;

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
pub static CLOCK: [std::sync::atomic::AtomicU64; 6] = [const { std::sync::atomic::AtomicU64::new(0) }; 6];
fn tick(k: usize, t: &mut std::time::Instant) { CLOCK[k].fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); *t = std::time::Instant::now(); }

/// A change of a cell in one substep too small to be made (m and m²/s): a
/// few roundings of a river a metre deep, which never otherwise ended.
const STILL: f32 = 2e-7;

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

/// The far side of a [`Face`] on the bank.
pub const OUTSIDE: u32 = u32::MAX;

/// An edge water passes through, from the cell on its low side to the one on
/// its high side along x (or y). [`OUTSIDE`] is a wall.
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

/// Per-face flux in the solver, integrated over face length and time at an outfall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Transfer {
    pub volume: f32,
    pub momentum: Vec2,
}

#[derive(Clone, Copy, Default)]
struct Change {
    depth: f32,
    momentum: Vec2,
}

#[derive(Default)]
struct Work {
    velocity: Vec<Vec2>,
    /// How a cell's velocity changes to its neighbours', per metre: along x
    /// and y, first to its low side and its high, then the gentler of them.
    slopes: Vec<[[Vec2; 2]; 2]>,
    /// The edges those are over (m).
    open: Vec<[[f32; 2]; 2]>,
    changes: Vec<Change>,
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
            banks: Arc::default(),
            between: Arc::default(),
            narrow: Arc::default(),
            escaped: Vec::new(),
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
        self.beds = beds.into();
        self.share();
        self.face_banks();
    }

    /// The cells that are parts of others read as those do.
    fn share(&mut self) {
        for i in 0..self.cells.len() {
            if let Kind::Part(j) = self.kinds[i] {
                self.cells[i] = self.cells[j as usize];
            }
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
    pub(super) fn edges(&self) -> usize {
        self.faces.len()
    }

    pub(super) fn is_outfall(&self, i: usize) -> bool {
        matches!(self.kinds.get(i), Some(Kind::Outfall(_)))
    }

    pub(super) fn accepts_impulse(&self, i: usize) -> bool {
        self.kinds.get(i) == Some(&Kind::Fluid) && self.cells[i].depth > DRY
    }

    /// Advance in seconds. Bound the work for extreme inputs rather than
    /// taking an unstable last step if the CFL budget runs out. Also whether
    /// any water moved: where none did, none will until something else does.
    pub fn step(&mut self, dt: f32, gravity: f32) -> (Transfer, bool) {
        let mut out = Transfer::default();
        let mut moved = false;
        self.escaped.fill(0.0);
        if !(dt > 0.0 && dt.is_finite() && gravity.is_finite()) {
            return (out, moved);
        }
        let g = gravity.max(0.0);
        let mut remaining = dt;
        let mut work = Work::default();
        for _ in 0..64 {
            let mut t = std::time::Instant::now();
            // How often the fastest wave crosses its cell in a second.
            let mut rate = 0.0_f32;
            work.velocity.clear();
            for (cell, narrow) in self.cells.iter().zip(&*self.narrow) {
                let velocity = cell.velocity();
                let speed = velocity.abs().max_element() + (g * cell.depth).sqrt();
                rate = rate.max(0.25 * speed * narrow);
                work.velocity.push(velocity);
            }
            if rate == 0.0 || !rate.is_finite() {
                break;
            }
            // Each of four sides exports at most speed * depth. Recompute
            // the bound after each update, keeping even a wet front positive.
            tick(0, &mut t);
            let sub_dt = remaining.min(0.24 / rate);
            self.pass(g, sub_dt, &mut work, &mut out);
            t = std::time::Instant::now();
            for (i, (cell, change)) in self.cells.iter_mut().zip(&work.changes).enumerate() {
                if self.kinds[i] != Kind::Fluid {
                    continue;
                }
                let Bed { area, drag, gain, .. } = self.beds[i];
                let scale = sub_dt / area;
                let depth = (cell.depth + scale * change.depth + sub_dt * gain).max(0.0);
                let mut momentum = cell.momentum + scale * change.momentum;
                if depth <= DRY {
                    momentum = Vec2::ZERO;
                } else {
                    // Implicit in the momentum: it slows the water, never
                    // turns it round.
                    momentum /= 1.0 + sub_dt * drag * momentum.length() / (depth * depth);
                }
                if (depth - cell.depth).abs() > STILL
                    || (momentum - cell.momentum).abs().max_element() > STILL
                {
                    moved = true;
                    cell.depth = depth;
                    cell.momentum = momentum;
                }
            }
            self.share();
            tick(1, &mut t);
            remaining -= sub_dt;
            if remaining <= 0.0 {
                break;
            }
        }
        (out, moved)
    }

    /// The force on each cell's water but its bed's drag, over the water's
    /// density (m⁴/s²).
    pub fn pull(&self, gravity: f32) -> Vec<Vec2> {
        let mut work = Work {
            velocity: self.cells.iter().map(|c| c.velocity()).collect(),
            ..Work::default()
        };
        self.clone()
            .pass(gravity, 0.0, &mut work, &mut Transfer::default());
        work.changes.iter().map(|c| c.momentum).collect()
    }

    /// Water through the faces between cells `side` puts apart, low to high (m3/s).
    #[cfg(test)]
    pub fn through(&self, g: f32, side: impl Fn(usize) -> Option<bool>) -> f32 {
        let mut work = Work {
            velocity: self.cells.iter().map(|c| c.velocity()).collect(),
            ..Work::default()
        };
        self.steepen(&mut work);
        let runs = |i: usize| matches!(self.kinds.get(i), Some(Kind::Fluid | Kind::Reservoir));
        let mut q = 0.0;
        for face in &*self.faces {
            let (i, j) = (face.low as usize, face.high as usize);
            if !runs(i) || !runs(j) {
                continue;
            }
            let (Some(a), Some(b)) = (side(i), side(j)) else { continue };
            if a == b {
                continue;
            }
            let n = if face.along_y { Vec2::Y } else { Vec2::X };
            let axis = usize::from(face.along_y);
            let edge = |i: usize| {
                { (self.cells[i], work.velocity[i] + work.slopes[i][axis][0] * self.reach(i, face)) }
            };
            let (flux, _) = across(edge(i), edge(j), face.bed, n, g);
            q += face.length * flux.depth * if b { 1.0 } else { -1.0 };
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

    /// What passes through every edge in a second.
    fn pass(&mut self, g: f32, sub_dt: f32, work: &mut Work, out: &mut Transfer) {
        work.changes.clear();
        work.changes.resize(self.cells.len(), Change::default());
        let mut t = std::time::Instant::now();
        self.steepen(work);
        tick(2, &mut t);
        let changes = &mut work.changes;
        for face in &*self.faces {
            let n = if face.along_y { Vec2::Y } else { Vec2::X };
            let kind = |i: u32| self.kinds.get(i as usize).copied().unwrap_or(Kind::Wall);
            let (i, j) = (face.low as usize, face.high as usize);
            match (kind(face.low), kind(face.high)) {
                (Kind::Wall | Kind::Outfall(_), Kind::Wall | Kind::Outfall(_)) => {}
                (Kind::Wall, _) | (_, Kind::Wall) => {}
                (Kind::Outfall(strip), Kind::Fluid) => {
                    self.escaped[usize::from(strip)] +=
                        out.drain(self.cells[j], -n, &mut changes[j], face.length, sub_dt);
                }
                (Kind::Fluid, Kind::Outfall(strip)) => {
                    self.escaped[usize::from(strip)] +=
                        out.drain(self.cells[i], n, &mut changes[i], face.length, sub_dt);
                }
                (Kind::Outfall(_), _) | (_, Kind::Outfall(_)) => {}
                _ => {
                    let axis = usize::from(face.along_y);
                    let edge = |i: usize| {
                        let slope = work.slopes[i][axis][0];
                        (self.cells[i], work.velocity[i] + slope * self.reach(i, face))
                    };
                    let (flux, pressure) = across(edge(i), edge(j), face.bed, n, g);
                    changes[i].depth -= face.length * flux.depth;
                    changes[j].depth += face.length * flux.depth;
                    changes[i].momentum -= face.length * (flux.momentum + pressure);
                    changes[j].momentum += face.length * (flux.momentum - pressure);
                }
            }
        }
        tick(3, &mut t);
        for (i, bank) in self.banks.iter().enumerate() {
            if *bank != Vec2::ZERO && self.kinds[i] == Kind::Fluid {
                changes[i].momentum -= reflection(self.cells[i], *bank, g);
            }
        }
        for (i, between) in self.between.iter().enumerate() {
            if *between != Vec2::ZERO && self.kinds[i] == Kind::Fluid {
                for bank in [Vec2::new(between.x, 0.0), Vec2::new(0.0, between.y)] {
                    if bank != Vec2::ZERO {
                        changes[i].momentum -= reflection(self.cells[i], bank, g)
                            + reflection(self.cells[i], -bank, g);
                    }
                }
            }
        }
        tick(4, &mut t);
    }

    /// From the middle of cell `i` to `face`, along the axis it faces.
    fn reach(&self, i: usize, face: &Face) -> f32 {
        let middle = self.beds[i].middle;
        face.at - if face.along_y { middle.y } else { middle.x }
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
            *round = if bed.area > 0.0 { (*round + bank.length()) / bed.area } else { 0.0 };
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
        self.banks = banks.into();
        self.between = between.into();
        self.narrow = narrow.into();
    }

    fn steepen(&self, work: &mut Work) {
        work.slopes.clear();
        work.slopes.resize(self.cells.len(), Default::default());
        work.open.clear();
        work.open.resize(self.cells.len(), Default::default());
        for face in &*self.faces {
            let (i, j) = (face.low as usize, face.high as usize);
            let runs = |i: usize| {
                matches!(self.kinds.get(i), Some(Kind::Fluid | Kind::Reservoir))
                    && self.cells[i].depth > DRY
            };
            if !runs(i) || !runs(j) {
                continue;
            }
            let run = self.reach(i, face) - self.reach(j, face);
            if run <= 0.0 {
                continue;
            }
            let slope = (work.velocity[j] - work.velocity[i]) / run;
            let axis = usize::from(face.along_y);
            work.slopes[i][axis][1] += slope * face.length;
            work.slopes[j][axis][0] += slope * face.length;
            work.open[i][axis][1] += face.length;
            work.open[j][axis][0] += face.length;
        }
        for ([low, high], open) in work.slopes.iter_mut().flatten().zip(work.open.iter().flatten()) {
            *low /= open[0].max(1e-6);
            *high /= open[1].max(1e-6);
            *low = Vec2::new(gentler(low.x, high.x), gentler(low.y, high.y));
        }
    }
}

/// The gentler of two slopes of one sign, none between two that differ:
/// along it to a cell's edge a value stays between its neighbours'.
fn gentler(a: f32, b: f32) -> f32 {
    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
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

/// Between two cells, each with its velocity at the edge they share.
fn across(
    (left, vl): (Cell, Vec2),
    (right, vr): (Cell, Vec2),
    bed: Option<f32>,
    n: Vec2,
    g: f32,
) -> (Change, Vec2) {
    let sill = bed.unwrap_or_else(|| left.bed.max(right.bed));
    let over = |cell: Cell| {
        if cell.depth > DRY {
            (cell.depth - (sill - cell.bed)).max(0.0)
        } else {
            0.0
        }
    };
    let (hl, hr) = (over(left), over(right));
    let ul = vl.dot(n);
    let ur = vr.dot(n);
    let speed = (ul.abs() + (g * hl).sqrt()).max(ur.abs() + (g * hr).sqrt());
    // The momentum along the edge goes with the water through it (the contact
    // wave of Toro's HLLC). Spread as fast as a wave runs, a river's banks
    // held back its middle many times harder than its bed does.
    let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
    // Over an edge deeper than the cell is, no more leaves than it holds.
    let (from, edge) = if depth > 0.0 { (left, hl) } else { (right, hr) };
    let kept = if edge > 2.0 * from.depth { 2.0 * from.depth / edge } else { 1.0 };
    let depth = depth * kept;
    let along = if depth > 0.0 {
        vl - n * ul
    } else {
        vr - n * ur
    };
    let through = 0.5 * (hl * ul * ul + hr * ur * ur - speed * (hr * ur - hl * ul));
    let flux = Change {
        depth,
        momentum: n * (through * kept) + along * depth,
    };
    // Hydrostatic source correction adds p(original) - p(reconstructed)
    // on each side. The original pressures cancel on opposite faces of a
    // cell, leaving half the reconstructed pressure jump pushing both cells.
    let pressure = n * (0.25 * g * (hr - hl) * (hr + hl));
    (flux, pressure)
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
                    at: spacing * (if along_y { low / columns } else { low % columns } + 1) as f32,
                });
            };
            for (at, stride, count, along_y) in [(x, 1, columns, false), (y, columns, rows, true)] {
                if at == 0 {
                    join(OUTSIDE as usize, i, along_y);
                }
                join(
                    i,
                    if at + 1 < count {
                        i + stride
                    } else {
                        OUTSIDE as usize
                    },
                    along_y,
                );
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
                let (out, _) = grid.step(0.01, 9.81);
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
        assert_eq!(grid, before);
        grid.cells[0].depth = 2.0;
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
        assert_eq!(grid, before);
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
