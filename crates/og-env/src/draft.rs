//! The water a body pushes aside, as the water feels it: a head over each
//! part of the body's footprint. The tick fills it from the volume its
//! buoyancy lifts by (og-physics' cuts); the renderer presses the surface
//! with it.

use og_core::glam::Vec2;

/// The head of water (m) a body presses with over a rectangle, cell by cell
/// along the rectangle's own axes: the volume pushed aside over each cell, by
/// the cell's area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    count: [u8; 2],
    head: [f32; Draft::CELLS],
}

impl Draft {
    /// The most cells a footprint has.
    pub const CELLS: usize = 48;
    /// The least side of a cell (m), but for a footprint smaller still.
    const FINEST: f32 = 0.5;

    /// No water pushed aside under a body of `size` (m, along its axes), in
    /// cells about as long as wide.
    pub fn dry(size: Vec2) -> Draft {
        let size = size.max(Vec2::ZERO);
        let side = (size.x * size.y / Self::CELLS as f32)
            .sqrt()
            .max(Self::FINEST);
        let count = |s: f32| (s / side).clamp(1.0, Self::CELLS as f32) as u8;
        Draft {
            count: [count(size.x), count(size.y)],
            head: [0.0; Self::CELLS],
        }
    }

    /// A body of `size` as deep all over.
    pub fn even(size: Vec2, depth: f32) -> Draft {
        let mut d = Self::dry(size);
        let cells = d.heads().len();
        d.head[..cells].fill(depth.max(0.0));
        d
    }

    /// Adds `volume` (m³) pushed aside evenly over the box of half extents
    /// `reach` at `at` (from the centre), of a footprint of half extents
    /// `half`. What lies past the footprint counts at its edge.
    pub fn push(&mut self, half: Vec2, at: Vec2, reach: Vec2, volume: f32) {
        if volume <= 0.0 {
            return;
        }
        let cell = self.cell(half);
        if cell.min_element() <= 0.0 {
            return;
        }
        let head = volume / (cell.x * cell.y);
        let [columns, rows] = self.count.map(usize::from);
        let (x, z) = (
            Span::over(at.x, reach.x, half.x, columns),
            Span::over(at.y, reach.y, half.y, rows),
        );
        for j in z.cells() {
            for i in x.cells() {
                self.head[j * columns + i] += head * x.share(i) * z.share(j);
            }
        }
    }

    /// Its cells along the two axes.
    pub fn count(&self) -> [u8; 2] {
        self.count
    }

    /// The head over each cell, the first axis fastest.
    pub fn heads(&self) -> &[f32] {
        &self.head[..usize::from(self.count[0]) * usize::from(self.count[1])]
    }

    /// The water pushed aside under a footprint of half extents `half` (m³).
    pub fn volume(&self, half: Vec2) -> f32 {
        let cell = self.cell(half);
        self.heads().iter().sum::<f32>() * cell.x * cell.y
    }

    fn cell(&self, half: Vec2) -> Vec2 {
        2.0 * half / Vec2::new(f32::from(self.count[0]), f32::from(self.count[1]))
    }
}

/// What an interval covers of a row of cells, in cells.
struct Span {
    from: f32,
    to: f32,
    count: usize,
}

impl Span {
    fn over(at: f32, reach: f32, half: f32, count: usize) -> Span {
        /// Of a cell: a point still lies over some of one.
        const LEAST: f32 = 1e-3;
        let n = count as f32;
        let to_cells = |x: f32| (x / (2.0 * half) + 0.5) * n;
        let from = to_cells(at - reach).clamp(0.0, n - LEAST);
        let to = to_cells(at + reach).clamp(from + LEAST, n);
        Span { from, to, count }
    }

    fn cells(&self) -> std::ops::Range<usize> {
        self.from as usize..(self.to.ceil() as usize).min(self.count)
    }

    fn share(&self, i: usize) -> f32 {
        let i = i as f32;
        (self.to.min(i + 1.0) - self.from.max(i)).max(0.0) / (self.to - self.from)
    }
}
