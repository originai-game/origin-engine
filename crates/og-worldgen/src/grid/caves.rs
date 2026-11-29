//! Caves by cellular automaton (the 4-5 rule family): cells start as wall
//! by a draw per lattice cell, then each step a cell becomes wall when
//! enough of its eight neighbours are. Every number is the game's.

use crate::region::{Field, Region};
use og_core::hash::{splitmix64, unit24_of64};

/// What [`caves`] is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caves {
    pub seed: u32,
    /// The share of cells that start as wall, 0 to 1.
    pub fill: f32,
    /// Automaton steps.
    pub steps: u32,
    /// An open cell becomes wall with at least this many wall neighbours.
    pub birth: u32,
    /// A wall cell stays wall with at least this many wall neighbours.
    pub survive: u32,
}

/// Whether lattice cell `index` starts as wall: a draw on the cell's index
/// alone, so every region that holds the cell draws the same.
pub fn starts_wall(seed: u32, fill: f32, index: [i64; 2]) -> bool {
    let key = (u64::from(seed) << 32)
        ^ splitmix64(index[0] as u64)
        ^ splitmix64((index[1] as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    unit24_of64(splitmix64(key)) < fill
}

/// The caves over `region`'s interior, 1 wall and 0 open. The automaton
/// runs over the interior with a halo of `steps` cells (a step reads one
/// cell further out), so a cell's value depends on its lattice index alone
/// and adjacent regions agree along their borders. Past the halo every
/// neighbour counts as wall.
pub fn caves(region: Region, desc: &Caves) -> Field<u8> {
    let haloed = region.with_halo(desc.steps);
    let (cols, rows) = (haloed.columns(), haloed.rows());
    let mut cells = Field::from_fn(haloed, |c, r| {
        u8::from(starts_wall(desc.seed, desc.fill, haloed.index(c, r)))
    });
    let mut next = cells.data.clone();
    for _ in 0..desc.steps {
        for r in 0..rows {
            for c in 0..cols {
                let mut walls = 0;
                for dr in -1i64..=1 {
                    for dc in -1i64..=1 {
                        if dr == 0 && dc == 0 {
                            continue;
                        }
                        let (nc, nr) = (c as i64 + dc, r as i64 + dr);
                        let outside = nc < 0 || nr < 0 || nc >= cols as i64 || nr >= rows as i64;
                        if outside || cells.at(nc as usize, nr as usize) == 1 {
                            walls += 1;
                        }
                    }
                }
                let wall = cells.at(c, r) == 1;
                next[r * cols + c] = u8::from(if wall {
                    walls >= desc.survive
                } else {
                    walls >= desc.birth
                });
            }
        }
        std::mem::swap(&mut cells.data, &mut next);
    }
    cells.interior()
}

/// The 4-connected regions of cells equal to `open`: each such cell's region
/// number from 1, in the order a row-major scan first meets them, 0 for every
/// other cell; and each region's cell count (region `k` at `sizes[k - 1]`).
pub fn regions(cells: &Field<u8>, open: u8) -> (Vec<u32>, Vec<u32>) {
    let (cols, rows) = (cells.region.columns(), cells.region.rows());
    let mut labels = vec![0u32; cells.data.len()];
    let mut sizes = Vec::new();
    let mut stack = Vec::new();
    for start in 0..cells.data.len() {
        if cells.data[start] != open || labels[start] != 0 {
            continue;
        }
        let label = sizes.len() as u32 + 1;
        let mut size = 0;
        labels[start] = label;
        stack.push(start);
        while let Some(i) = stack.pop() {
            size += 1;
            let (c, r) = (i % cols, i / cols);
            let mut visit = |j: usize| {
                if cells.data[j] == open && labels[j] == 0 {
                    labels[j] = label;
                    stack.push(j);
                }
            };
            if r > 0 {
                visit(i - cols);
            }
            if c + 1 < cols {
                visit(i + 1);
            }
            if r + 1 < rows {
                visit(i + cols);
            }
            if c > 0 {
                visit(i - 1);
            }
        }
        sizes.push(size);
    }
    (labels, sizes)
}
