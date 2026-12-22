//! Unsplit finite-volume Saint-Venant flow on square cells. Hydrostatic
//! reconstruction (Audusse et al., 2004) balances pressure against the bed
//! slope, including at the edge of a lake.

use og_core::glam::Vec2;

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

impl Cell {
    pub fn velocity(self) -> Vec2 {
        if self.depth > DRY {
            self.momentum / self.depth
        } else {
            Vec2::ZERO
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Row major. Edit the fluid cells in place without resizing.
    pub cells: Vec<Cell>,
    columns: usize,
    spacing: f32,
    kinds: Vec<Kind>,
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

impl Grid {
    pub fn new(columns: usize, rows: usize, spacing: f32) -> Self {
        assert!(spacing.is_finite() && spacing > 0.0);
        Self {
            cells: vec![Cell::default(); columns * rows],
            columns,
            spacing,
            kinds: vec![Kind::Fluid; columns * rows],
            escaped: Vec::new(),
        }
    }

    /// Replace a column with a slip wall, removing its water.
    pub fn set_wall(&mut self, index: usize) {
        self.kinds[index] = Kind::Wall;
        self.cells[index].depth = 0.0;
        self.cells[index].momentum = Vec2::ZERO;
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
    /// taking an unstable last step if the CFL budget runs out.
    pub fn step(&mut self, dt: f32, gravity: f32) -> Transfer {
        let mut out = Transfer::default();
        self.escaped.fill(0.0);
        if !(dt > 0.0 && dt.is_finite() && gravity.is_finite()) {
            return out;
        }
        let g = gravity.max(0.0);
        let mut remaining = dt;
        let mut changes = vec![Change::default(); self.cells.len()];
        for _ in 0..64 {
            let mut speed = 0.0_f32;
            for cell in &self.cells {
                speed = speed.max(cell.velocity().abs().max_element() + (g * cell.depth).sqrt());
            }
            if speed == 0.0 || !speed.is_finite() {
                break;
            }
            // Each of four faces exports at most speed * depth. Recompute
            // the bound after each update, keeping even a wet front positive.
            let sub_dt = remaining.min(0.24 * self.spacing / speed);
            changes.fill(Change::default());
            for (i, &cell) in self.cells.iter().enumerate() {
                if matches!(self.kinds[i], Kind::Wall | Kind::Outfall(_)) {
                    continue;
                }
                let x = i % self.columns;
                for (n, stride, low, high) in [
                    (Vec2::X, 1, x == 0, x + 1 == self.columns),
                    (
                        Vec2::Y,
                        self.columns,
                        i < self.columns,
                        i + self.columns >= self.cells.len(),
                    ),
                ] {
                    if low || self.kinds[i - stride] == Kind::Wall {
                        changes[i].momentum -= reflection(cell, -n, g);
                    } else if let Kind::Outfall(strip) = self.kinds[i - stride]
                        && self.kinds[i] == Kind::Fluid
                    {
                        self.escaped[usize::from(strip)] +=
                            out.drain(cell, -n, &mut changes[i], sub_dt * self.spacing);
                    }
                    let j = i + stride;
                    if high || self.kinds[j] == Kind::Wall {
                        changes[i].momentum -= reflection(cell, n, g);
                    } else if let Kind::Outfall(strip) = self.kinds[j] {
                        if self.kinds[i] == Kind::Fluid {
                            self.escaped[usize::from(strip)] +=
                                out.drain(cell, n, &mut changes[i], sub_dt * self.spacing);
                        }
                    } else {
                        // Visit each shared face once, before changing either state.
                        let (flux, pressure) = face(cell, self.cells[j], n, g);
                        changes[i].depth -= flux.depth;
                        changes[j].depth += flux.depth;
                        changes[i].momentum -= flux.momentum + pressure;
                        changes[j].momentum += flux.momentum - pressure;
                    }
                }
            }
            let scale = sub_dt / self.spacing;
            for (i, (cell, change)) in self.cells.iter_mut().zip(&changes).enumerate() {
                if self.kinds[i] != Kind::Fluid {
                    continue;
                }
                cell.depth = (cell.depth + scale * change.depth).max(0.0);
                cell.momentum += scale * change.momentum;
                if cell.depth <= DRY {
                    cell.momentum = Vec2::ZERO;
                }
            }
            remaining -= sub_dt;
            if remaining <= 0.0 {
                break;
            }
        }
        out
    }
}

impl Transfer {
    // One-way, zero-gradient outlet. Pressure cancels the interior static
    // pressure as in face(). Debit exactly the advective flux we hand on.
    fn drain(&mut self, cell: Cell, n: Vec2, change: &mut Change, area_time: f32) -> f32 {
        let q = cell.momentum.dot(n).max(0.0);
        let momentum = q * cell.velocity();
        change.depth -= q;
        change.momentum -= momentum;
        self.volume += q * area_time;
        self.momentum += momentum * area_time;
        q * area_time
    }
}

// Rusanov flux against a ghost with reversed normal velocity. Mass and
// tangential flux vanish; omit the cell's own static pressure as in face().
fn reflection(cell: Cell, outward: Vec2, g: f32) -> Vec2 {
    let u = cell.velocity().dot(outward);
    let speed = u.abs() + (g * cell.depth).sqrt();
    outward * (cell.depth * u * (u + speed))
}

fn face(left: Cell, right: Cell, n: Vec2, g: f32) -> (Change, Vec2) {
    let sill = left.bed.max(right.bed);
    let hl = (left.depth - (sill - left.bed)).max(0.0);
    let hr = (right.depth - (sill - right.bed)).max(0.0);
    let vl = left.velocity();
    let vr = right.velocity();
    let ul = vl.dot(n);
    let ur = vr.dot(n);
    let speed = (ul.abs() + (g * hl).sqrt()).max(ur.abs() + (g * hr).sqrt());
    let flux = Change {
        depth: 0.5 * (hl * ul + hr * ur - speed * (hr - hl)),
        momentum: 0.5 * (hl * vl * ul + hr * vr * ur - speed * (hr * vr - hl * vl)),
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

    fn totals(grid: &Grid) -> (f64, Vec2) {
        let area = grid.spacing * grid.spacing;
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
                let mut grid = Grid::new(3, 3, 2.0);
                let velocity = n * speed + n.perp() * 0.5;
                grid.cells.fill(Cell {
                    depth: 0.75,
                    momentum: velocity * 0.75,
                    bed: 0.0,
                });
                for i in 0..9 {
                    if i != 4 {
                        grid.set_wall(i);
                    }
                }
                grid.escaped.resize(1, 0.0);
                grid.set_outfall(index, 0);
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
        let mut grid = Grid::new(7, 1, 0.5);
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
        let mut grid = Grid::new(13, 9, 0.5);
        for (i, c) in grid.cells.iter_mut().enumerate() {
            c.bed = (i % 13 + 2 * (i / 13)) as f32 / 16.0;
            c.depth = (1.0 - c.bed).max(0.0);
        }
        grid.set_wall(30);
        let before = grid.clone();
        grid.step(1.0, 9.81);
        assert_eq!(grid, before);
    }

    #[test]
    fn off_centre_dam_break_wraps_around_a_wall() {
        let mut grid = Grid::new(19, 13, 0.25);
        for y in 0..13 {
            if y < 7 {
                for x in 0..5 {
                    grid.cells[y * 19 + x].depth = 1.5;
                }
            }
            if y < 9 {
                grid.set_wall(y * 19 + 6);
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
        let mut grid = Grid::new(15, 11, 0.5);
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
