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
    /// The cell's edge (m).
    pub size: f32,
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
    /// (m)
    pub length: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Edit the fluid cells in place without resizing.
    pub cells: Vec<Cell>,
    beds: Arc<[Bed]>,
    faces: Arc<[Face]>,
    kinds: Vec<Kind>,
    /// Which way the bank by each cell faces, out of the water: unit, zero by
    /// none.
    banks: Arc<[Vec2]>,
    /// Integrated outlet volume per transverse strip, reset every step.
    pub(super) escaped: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Fluid,
    Wall,
    Reservoir,
    Outfall(u16),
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
    changes: Vec<Change>,
}

impl Grid {
    /// A dry cell over each of `beds`, joined at `faces`.
    pub fn new(beds: Vec<Bed>, faces: Vec<Face>) -> Self {
        assert!(beds.iter().all(|b| b.size.is_finite() && b.size > 0.0));
        let mut grid = Self {
            cells: vec![Cell::default(); beds.len()],
            kinds: vec![Kind::Fluid; beds.len()],
            beds: beds.into(),
            faces: faces.into(),
            banks: Arc::default(),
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
    pub fn set_reservoir(&mut self, index: usize) {
        self.kinds[index] = Kind::Reservoir;
    }

    pub fn set_outfall(&mut self, index: usize, strip: usize) {
        self.kinds[index] = Kind::Outfall(u16::try_from(strip).expect("strip within channel grid"));
    }

    pub fn set_fluid(&mut self, index: usize) {
        self.kinds[index] = Kind::Fluid;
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
            // How often the fastest wave crosses its cell in a second.
            let mut rate = 0.0_f32;
            work.velocity.clear();
            for (cell, bed) in self.cells.iter().zip(&*self.beds) {
                let velocity = cell.velocity();
                let speed = velocity.abs().max_element() + (g * cell.depth).sqrt();
                rate = rate.max(speed / bed.size);
                work.velocity.push(velocity);
            }
            if rate == 0.0 || !rate.is_finite() {
                break;
            }
            // Each of four sides exports at most speed * depth. Recompute
            // the bound after each update, keeping even a wet front positive.
            let sub_dt = remaining.min(0.24 / rate);
            self.pass(g, sub_dt, &mut work, &mut out);
            for (i, (cell, change)) in self.cells.iter_mut().zip(&work.changes).enumerate() {
                if self.kinds[i] != Kind::Fluid {
                    continue;
                }
                let Bed { size, drag, gain } = self.beds[i];
                let scale = sub_dt / (size * size);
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
            let edge = |i: usize, way: f32| {
                (self.cells[i], work.velocity[i] + work.slopes[i][axis][0] * (way * 0.5 * self.beds[i].size))
            };
            let (flux, _) = across(edge(i, 1.0), edge(j, -1.0), n, g);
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
        self.steepen(work);
        let changes = &mut work.changes;
        for face in &*self.faces {
            let n = if face.along_y { Vec2::Y } else { Vec2::X };
            let kind = |i: u32| self.kinds.get(i as usize).copied().unwrap_or(Kind::Wall);
            let (i, j) = (face.low as usize, face.high as usize);
            match (kind(face.low), kind(face.high)) {
                (Kind::Wall | Kind::Outfall(_), Kind::Wall | Kind::Outfall(_)) => {}
                (Kind::Wall, _) => {
                    changes[j].momentum -= face.length * reflection(self.cells[j], -n, self.banks[j], g);
                }
                (_, Kind::Wall) => {
                    changes[i].momentum -= face.length * reflection(self.cells[i], n, self.banks[i], g);
                }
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
                    let edge = |i: usize, way: f32| {
                        let slope = work.slopes[i][axis][0];
                        let velocity = work.velocity[i] + slope * (way * 0.5 * self.beds[i].size);
                        (self.cells[i], velocity)
                    };
                    let (flux, pressure) = across(edge(i, 1.0), edge(j, -1.0), n, g);
                    changes[i].depth -= face.length * flux.depth;
                    changes[j].depth += face.length * flux.depth;
                    changes[i].momentum -= face.length * (flux.momentum + pressure);
                    changes[j].momentum += face.length * (flux.momentum - pressure);
                }
            }
        }
    }

    /// Find the way the walls about each cell face together, once its kinds
    /// are set. The cells' own edges make a staircase of a bank that runs
    /// across them, and water along it would lose its way at every step. What
    /// closes a reach behind the cells held or drained at its ends is no bank.
    pub(super) fn face_banks(&mut self) {
        let fluid = |i: u32| self.kinds.get(i as usize) == Some(&Kind::Fluid);
        let wall = |i: u32| self.kinds.get(i as usize).is_none_or(|k| *k == Kind::Wall);
        let mut banks = vec![Vec2::ZERO; self.cells.len()];
        for face in &*self.faces {
            let n = face.length * if face.along_y { Vec2::Y } else { Vec2::X };
            if wall(face.low) && fluid(face.high) {
                banks[face.high as usize] -= n;
            } else if fluid(face.low) && wall(face.high) {
                banks[face.low as usize] += n;
            }
        }
        for _ in 0..2 {
            let mut sum = banks.clone();
            for face in &*self.faces {
                if fluid(face.low) && fluid(face.high) {
                    sum[face.low as usize] += banks[face.high as usize];
                    sum[face.high as usize] += banks[face.low as usize];
                }
            }
            banks = sum;
        }
        self.banks = banks.iter().map(|b| b.normalize_or_zero()).collect();
    }

    fn steepen(&self, work: &mut Work) {
        work.slopes.clear();
        work.slopes.resize(self.cells.len(), Default::default());
        for face in &*self.faces {
            let (i, j) = (face.low as usize, face.high as usize);
            let runs = |i: usize| {
                matches!(self.kinds.get(i), Some(Kind::Fluid | Kind::Reservoir))
                    && self.cells[i].depth > DRY
            };
            if !runs(i) || !runs(j) {
                continue;
            }
            let (low, high) = (self.beds[i].size, self.beds[j].size);
            let slope = (work.velocity[j] - work.velocity[i]) / (0.5 * (low + high));
            let axis = usize::from(face.along_y);
            work.slopes[i][axis][1] += slope * (face.length / low);
            work.slopes[j][axis][0] += slope * (face.length / high);
        }
        for [low, high] in work.slopes.iter_mut().flatten() {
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

// Rusanov flux against a ghost with reversed velocity across the `bank`, as
// long as the edge facing `outward` lies along it. Mass and tangential flux
// vanish; omit the cell's own static pressure as in across().
fn reflection(cell: Cell, outward: Vec2, bank: Vec2, g: f32) -> Vec2 {
    let facing = bank.dot(outward);
    // Between banks that face each other it is the edge itself.
    let (bank, facing) = if facing > 0.0 {
        (bank, facing)
    } else {
        (outward, 1.0)
    };
    let u = cell.velocity().dot(bank);
    let speed = u.abs() + (g * cell.depth).sqrt();
    bank * (facing * cell.depth * u * (u + speed))
}

/// Between two cells, each with its velocity at the edge they share.
fn across((left, vl): (Cell, Vec2), (right, vr): (Cell, Vec2), n: Vec2, g: f32) -> (Change, Vec2) {
    let sill = left.bed.max(right.bed);
    let hl = (left.depth - (sill - left.bed)).max(0.0);
    let hr = (right.depth - (sill - right.bed)).max(0.0);
    let ul = vl.dot(n);
    let ur = vr.dot(n);
    let speed = (ul.abs() + (g * hl).sqrt()).max(ur.abs() + (g * hr).sqrt());
    // The momentum along the edge goes with the water through it (the contact
    // wave of Toro's HLLC). Spread as fast as a wave runs, a river's banks
    // held back its middle many times harder than its bed does.
    let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
    let along = if depth > 0.0 {
        vl - n * ul
    } else {
        vr - n * ur
    };
    let through = 0.5 * (hl * ul * ul + hr * ur * ur - speed * (hr * ur - hl * ul));
    let flux = Change {
        depth,
        momentum: n * through + along * depth,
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
        let bed = Bed {
            size: spacing,
            drag: 0.0,
            gain: 0.0,
        };
        Grid::new(vec![bed; columns * rows], faces)
    }

    fn totals(grid: &Grid) -> (f64, Vec2) {
        let area = grid.beds[0].size * grid.beds[0].size;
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
                grid.set_outfall(index, 0);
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
        grid.set_reservoir(0);
        grid.set_reservoir(6);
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
