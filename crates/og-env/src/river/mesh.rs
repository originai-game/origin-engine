//! The cells a reach is solved on: squares in a quadtree over the channel,
//! as fine as the water's width asks for and, past a budget, finest where
//! the bed is roughest. Neighbours are at most twice one another's size.
//!
//! A tile is known by where its corner lies on the Z-order curve through the
//! finest lattice. A tile covers one run of the curve, so the leaves in that
//! order are the whole tree, and one search finds the leaf over a point.

use super::River;
use super::shallow::Face;
use og_core::glam::{UVec2, Vec2, Vec3Swizzles};
use std::collections::{BTreeMap, BinaryHeap};
use std::ops::Range;

/// Cells across the water where the budget lets them, and the fewest.
pub const ACROSS: f32 = 16.0;
const COARSE: f32 = 4.0;
/// How many cells a reach is refined to, and how many one so long that
/// [`COARSE`] across takes most of them has over those: for its rocks and
/// rapids, which are no smaller for its length.
const BUDGET: usize = 4096;
const SPARE: usize = 2048;

/// Samples across a cell, and along an edge, that find what is open of it.
const PROBES: usize = 8;

/// The part of a cell that holds water.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// (m²)
    pub area: f32,
    /// Its middle, from the course's grid origin, and a point in it.
    pub middle: Vec2,
    pub at: Vec2,
    /// The mean height of the bed over it (m).
    pub bed: f32,
    /// How wide it is to what runs along x and along y (m).
    pub span: Vec2,
    /// The highest the bed under it stands across the way along x and along
    /// y, in the low half and the high.
    crest: [[f32; 2]; 2],
    /// Which of the cell's probes it holds.
    wet: Wet,
}

/// Probes of a cell, a bit each, along x and then along y.
type Wet = u64;

/// Those beside any of `wet`, across and along.
fn spill(wet: Wet) -> Wet {
    const LOW: Wet = 0x0101_0101_0101_0101;
    (wet & !(LOW << 7)) << 1 | (wet & !LOW) >> 1 | wet << 8 | wet >> 8
}

/// The most of `wet` that is joined: what a wall through the cell leaves on
/// its smaller side is no water of the cell's.
fn joined(wet: Wet) -> Wet {
    let (mut left, mut most) = (wet, 0);
    while left.count_ones() > Wet::count_ones(most) {
        let mut body = left.isolate_lowest_one();
        loop {
            let more = body | spill(body) & wet;
            if more == body {
                break;
            }
            body = more;
        }
        left &= !body;
        if body.count_ones() > most.count_ones() {
            most = body;
        }
    }
    most
}

/// How many ways through `wet` lead side by side from its low side along x
/// to its high side: each keeps as far to one hand as those before leave it.
fn ways(wet: Wet) -> u32 {
    let mut left = wet;
    let mut found = 0;
    for start in 0..PROBES {
        let mut path = Vec::new();
        let mut at = Some((0usize, start, 0usize));
        while let Some((x, y, heading)) = at.take() {
            if left >> (y * PROBES + x) & 1 == 1 {
                left &= !(1 << (y * PROBES + x));
                if x == PROBES - 1 {
                    found += 1;
                    break;
                }
                path.push((x, y, heading, 0));
            }
            // Down y, on along x, up y and back, from the way it came.
            while let Some((x, y, heading, tried)) = path.last_mut() {
                if *tried == 3 {
                    path.pop();
                    continue;
                }
                let turn = (*heading + 3 + *tried) % 4;
                *tried += 1;
                let next = match turn {
                    0 => (x.checked_add(1), Some(*y)),
                    1 => (Some(*x), y.checked_add(1)),
                    2 => (x.checked_sub(1), Some(*y)),
                    _ => (Some(*x), y.checked_sub(1)),
                };
                if let (Some(x), Some(y)) = next
                    && x < PROBES
                    && y < PROBES
                {
                    at = Some((x, y, turn));
                    break;
                }
            }
        }
    }
    found
}

fn turned(wet: Wet) -> Wet {
    (0..PROBES * PROBES)
        .filter(|k| wet >> k & 1 == 1)
        .fold(0, |sum, k| sum | 1 << (k % PROBES * PROBES + k / PROBES))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// The finest cell's edge (m) and the lattice's corner from the course's
    /// grid origin.
    spacing: f32,
    first: Vec2,
    /// Each leaf's place on the curve and its level, 0 the finest.
    codes: Vec<u64>,
    levels: Vec<u8>,
    coarsest: u8,
    /// Cardinal neighbours, then diagonals, in stencil order. A missing
    /// neighbour keeps its slot so four-sided reads never take a diagonal.
    neighbours: Vec<[u32; 8]>,
}

fn spread(v: u32) -> u64 {
    let mut v = u64::from(v);
    for (shift, mask) in [
        (16, 0x0000_ffff_0000_ffff),
        (8, 0x00ff_00ff_00ff_00ff),
        (4, 0x0f0f_0f0f_0f0f_0f0f),
        (2, 0x3333_3333_3333_3333),
        (1, 0x5555_5555_5555_5555),
    ] {
        v = (v | v << shift) & mask;
    }
    v
}

fn gather(mut v: u64) -> u32 {
    v &= 0x5555_5555_5555_5555;
    for (shift, mask) in [
        (1, 0x3333_3333_3333_3333),
        (2, 0x0f0f_0f0f_0f0f_0f0f),
        (4, 0x00ff_00ff_00ff_00ff),
        (8, 0x0000_ffff_0000_ffff),
        (16, 0x0000_0000_ffff_ffff),
    ] {
        v = (v | v >> shift) & mask;
    }
    v as u32
}

fn code(at: UVec2) -> u64 {
    spread(at.x) | spread(at.y) << 1
}

fn corner(code: u64) -> UVec2 {
    UVec2::new(gather(code), gather(code >> 1))
}

/// A tile while the tree is made, with the segments that may reach it.
struct Tile {
    level: u8,
    near: Vec<usize>,
}

struct Tree<'a> {
    river: &'a River,
    spacing: f32,
    first: Vec2,
    tiles: BTreeMap<u64, Tile>,
}

impl Tree<'_> {
    fn centre(&self, code: u64, level: u8) -> Vec2 {
        self.first
            + (corner(code).as_vec2() + Vec2::splat(0.5 * (1u32 << level) as f32)) * self.spacing
    }

    /// The segments whose water reaches the tile, and its width there.
    fn reached(&self, code: u64, level: u8, near: &[usize]) -> (Vec<usize>, f32) {
        let p = self.centre(code, level) + self.river.grid_origin;
        let radius = std::f32::consts::FRAC_1_SQRT_2 * (1u32 << level) as f32 * self.spacing;
        let mut best = (f32::MAX, 0.0);
        let kept = near
            .iter()
            .copied()
            .filter(|&i| {
                let (a, b) = (self.river.points[i].xz(), self.river.points[i + 1].xz());
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
                let width =
                    self.river.widths[i] + (self.river.widths[i + 1] - self.river.widths[i]) * t;
                let d = p.distance(a + ab * t);
                if d < best.0 {
                    best = (d, width);
                }
                d <= 0.5 * self.river.widths[i].max(self.river.widths[i + 1]) + radius
            })
            .collect();
        (kept, best.1)
    }

    fn holding(&self, at: UVec2) -> Option<(u64, u8)> {
        let c = code(at);
        let (&start, tile) = self.tiles.range(..=c).next_back()?;
        (c - start < 1 << (2 * tile.level)).then_some((start, tile.level))
    }

    /// Split a tile, its larger neighbours first. The children it leaves.
    fn split(&mut self, at: u64, made: &mut Vec<u64>) {
        let Some(level) = self.tiles.get(&at).map(|t| t.level) else {
            return;
        };
        let size = 1i64 << level;
        let low = corner(at);
        for (x, y) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let (x, y) = (i64::from(low.x) + x * size, i64::from(low.y) + y * size);
            let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
                continue;
            };
            if let Some((start, beside)) = self.holding(UVec2::new(x, y))
                && beside > level
            {
                self.split(start, made);
            }
        }
        let tile = self.tiles.remove(&at).expect("no neighbour holds it");
        let level = level - 1;
        for k in 0..4 {
            let child = at + (k << (2 * level));
            let (near, _) = self.reached(child, level, &tile.near);
            if !near.is_empty() {
                self.tiles.insert(child, Tile { level, near });
                made.push(child);
            }
        }
    }
}

fn probes(middle: Vec2, size: f32) -> impl Iterator<Item = Vec2> {
    let at = move |k: usize| ((k as f32 + 0.5) / PROBES as f32 - 0.5) * size;
    (0..PROBES * PROBES).map(move |k| middle + Vec2::new(at(k % PROBES), at(k / PROBES)))
}

impl Mesh {
    /// A point of cell `i` that is `inside`.
    pub fn within(&self, i: usize, inside: &dyn Fn(Vec2) -> bool) -> Vec2 {
        probes(self.centre(i), self.size(i))
            .find(|p| inside(*p))
            .expect("a cell lies in the channel")
    }

    /// The part of cell `i` where `open` finds a bed under water.
    pub fn part(&self, i: usize, open: &dyn Fn(Vec2) -> Option<f32>) -> Option<Part> {
        let size = self.size(i);
        let (mut n, mut middle, mut bed) = (0.0, Vec2::ZERO, 0.0);
        let mut wet = Vec::new();
        let mut lines = [[false; PROBES]; 2];
        let mut rows = [[[0.0f32; 2]; PROBES]; 2];
        let heights: Vec<_> = probes(self.centre(i), size).map(open).collect();
        let held = joined(
            (heights.iter().enumerate())
                .filter(|(_, height)| height.is_some())
                .fold(0, |sum, (k, _)| sum | 1 << k),
        );
        for (k, p) in probes(self.centre(i), size).enumerate() {
            if let Some(height) = heights[k]
                && held >> k & 1 == 1
            {
                lines[0][k / PROBES] = true;
                lines[1][k % PROBES] = true;
                n += 1.0;
                middle += p;
                bed += height;
                wet.push(p);
                for (rows, k) in rows.iter_mut().zip([k % PROBES, k / PROBES]) {
                    rows[k][0] += height;
                    rows[k][1] += 1.0;
                }
            }
        }
        let middle = middle / n;
        let at = wet.into_iter().min_by(|a, b| {
            a.distance_squared(middle)
                .total_cmp(&b.distance_squared(middle))
        })?;
        Some(Part {
            area: size * size * n / (PROBES * PROBES) as f32,
            middle,
            at,
            bed: bed / n,
            span: Vec2::from(
                lines.map(|l| size * l.iter().filter(|wet| **wet).count() as f32 / PROBES as f32),
            ),
            crest: rows.map(|rows| {
                [&rows[..PROBES / 2], &rows[PROBES / 2..]].map(|half| {
                    half.iter()
                        .filter(|[_, n]| *n > 0.0)
                        .fold(f32::MIN, |most, [sum, n]| most.max(sum / n))
                })
            }),
            wet: held,
        })
    }

    /// Over `segments` of `river`: `ground` is how high the bed stands at a
    /// point of the course's frame, in depths of the water there, None
    /// outside the channel.
    pub fn new(
        river: &River,
        segments: Range<usize>,
        ground: &dyn Fn(Vec2) -> Option<f32>,
    ) -> Mesh {
        let reach = segments.start..=segments.end;
        let widths = &river.widths[reach.clone()];
        let narrow = widths.iter().copied().fold(f32::INFINITY, f32::min);
        let wide = widths.iter().copied().fold(0.0, f32::max);
        let spacing = narrow / ACROSS;
        // The largest tile whose cells keep `across` of them over `width`.
        let level = |width: f32, across: f32| {
            let mut level = 0u8;
            while spacing * (2u32 << level) as f32 <= width / across * 1.0001 && level < 15 {
                level += 1;
            }
            level
        };
        let top = level(wide, COARSE);
        let first = reach
            .clone()
            .map(|i| river.points[i].xz() - river.grid_origin - Vec2::splat(0.5 * river.widths[i]))
            .fold(Vec2::splat(f32::INFINITY), Vec2::min)
            - Vec2::splat(spacing);
        let mut tree = Tree {
            river,
            spacing,
            first,
            tiles: BTreeMap::new(),
        };
        for i in segments.clone() {
            let half = Vec2::splat(0.5 * river.widths[i].max(river.widths[i + 1]));
            let (a, b) = (river.points[i].xz(), river.points[i + 1].xz());
            let edge = spacing * (1u32 << top) as f32;
            let low = ((a.min(b) - half - river.grid_origin - first) / edge).max(Vec2::ZERO);
            let high = (a.max(b) + half - river.grid_origin - first) / edge;
            for y in low.y as u32..=high.y as u32 {
                for x in low.x as u32..=high.x as u32 {
                    tree.tiles
                        .entry(code(UVec2::new(x, y) << u32::from(top)))
                        .or_insert(Tile {
                            level: top,
                            near: Vec::new(),
                        })
                        .near
                        .push(i);
                }
            }
        }
        // As fine as the least that is solved, everywhere.
        let mut queue: Vec<u64> = tree.tiles.keys().copied().collect();
        while let Some(at) = queue.pop() {
            let Some(tile) = tree.tiles.get(&at) else {
                continue;
            };
            let (near, width) = tree.reached(at, tile.level, &tile.near);
            if near.is_empty() {
                tree.tiles.remove(&at);
            } else if tile.level > level(width, COARSE) {
                tree.split(at, &mut queue);
            }
        }
        // Then where the bed strays most from flat, until it is all as fine
        // as asked for or the budget is spent. The ends come first and
        // whatever it is: there the water is handed on.
        let ends = [segments.start, segments.end]
            .map(|i| (river.points[i].xz() - river.grid_origin, river.widths[i]));
        let rough = |tree: &Tree, at: u64| -> Option<(u32, std::cmp::Reverse<u64>, u8)> {
            let tile = &tree.tiles[&at];
            let (_, width) = tree.reached(at, tile.level, &tile.near);
            if tile.level <= level(width, ACROSS) {
                return None;
            }
            let p = tree.centre(at, tile.level);
            let mut stray = 0.0f32;
            if ends.iter().any(|(end, width)| p.distance(*end) < *width) {
                stray = f32::MAX;
            } else {
                let middle = ground(p + river.grid_origin);
                let quarter = 0.25 * spacing * (1u32 << tile.level) as f32;
                for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                    let near = ground(p + river.grid_origin + Vec2::new(x, y) * quarter);
                    stray = stray.max(match (middle, near) {
                        (Some(a), Some(b)) => (a - b).abs().min(0.5 * f32::MAX),
                        // The channel's edge is no roughness: a cell it
                        // cuts holds its own part of the water.
                        _ => 0.0,
                    });
                }
            }
            // Non-negative floats are in the order of their bits.
            Some((stray.to_bits(), std::cmp::Reverse(at), tile.level))
        };
        let mut worst: BinaryHeap<_> = tree
            .tiles
            .keys()
            .filter_map(|&at| rough(&tree, at))
            .collect();
        let mut made = Vec::new();
        let most = BUDGET.max(tree.tiles.len() + SPARE);
        while let Some((stray, std::cmp::Reverse(at), was)) = worst.pop() {
            if tree.tiles.len() >= most && stray != f32::MAX.to_bits() {
                break;
            }
            if tree.tiles.get(&at).is_none_or(|t| t.level != was) {
                continue;
            }
            tree.split(at, &mut made);
            for child in made.drain(..) {
                if tree.tiles.contains_key(&child) {
                    worst.extend(rough(&tree, child));
                }
            }
        }
        let (codes, levels): (Vec<_>, Vec<_>) = tree
            .tiles
            .iter()
            .filter(|&(&at, tile)| {
                let (middle, size) = (
                    tree.centre(at, tile.level),
                    spacing * (1u32 << tile.level) as f32,
                );
                probes(middle, size).any(|p| ground(p + river.grid_origin).is_some())
            })
            .map(|(&at, tile)| (at, tile.level))
            .unzip();
        let mut mesh = Mesh {
            spacing,
            first,
            coarsest: levels.iter().copied().max().unwrap_or(0),
            codes,
            levels,
            neighbours: Vec::new(),
        };
        mesh.neighbours = (0..mesh.len()).map(|i| mesh.neighbours_of(i)).collect();
        mesh
    }

    pub fn len(&self) -> usize {
        self.codes.len()
    }

    /// A cell's edge (m).
    pub fn size(&self, i: usize) -> f32 {
        self.spacing * (1u32 << self.levels[i]) as f32
    }

    /// A cell's middle, from the course's grid origin.
    pub fn centre(&self, i: usize) -> Vec2 {
        let half = 0.5 * (1u32 << self.levels[i]) as f32;
        self.first + (corner(self.codes[i]).as_vec2() + Vec2::splat(half)) * self.spacing
    }

    /// The cell over a point of the finest lattice.
    fn find(&self, x: i64, y: i64) -> Option<usize> {
        let c = code(UVec2::new(u32::try_from(x).ok()?, u32::try_from(y).ok()?));
        let i = self
            .codes
            .partition_point(|&start| start <= c)
            .checked_sub(1)?;
        (c - self.codes[i] < 1 << (2 * self.levels[i])).then_some(i)
    }

    /// The cell over a point, from the course's grid origin.
    pub fn over(&self, p: Vec2) -> Option<usize> {
        let at = ((p - self.first) / self.spacing).floor();
        self.find(at.x as i64, at.y as i64)
    }

    /// Calls `each` with runs of cells, in order, that hold every one within
    /// `radius` of `p` or beside one that is.
    pub fn near(&self, p: Vec2, radius: f32, each: &mut dyn FnMut(Range<usize>)) {
        let Some(&last) = self.codes.last() else {
            return;
        };
        let radius = radius + self.spacing * (1u32 << self.coarsest) as f32;
        let reach = (p - self.first) / self.spacing;
        let mut level = self.coarsest;
        while last >> (2 * u32::from(level)) > 0 {
            level += 1;
        }
        self.near_in(
            0,
            level,
            0..self.codes.len(),
            &(reach, radius / self.spacing),
            each,
        );
    }

    /// [`Mesh::near`] among `cells`, those of the square of `level` at `start`
    /// along the curve.
    fn near_in(
        &self,
        start: u64,
        level: u8,
        cells: Range<usize>,
        within: &(Vec2, f32),
        each: &mut dyn FnMut(Range<usize>),
    ) {
        let (p, radius) = *within;
        let low = corner(start).as_vec2();
        let high = low + Vec2::splat((1u64 << level) as f32);
        if cells.is_empty() || p.distance_squared(p.clamp(low, high)) > radius * radius {
            return;
        }
        let far = (p - low).abs().max((p - high).abs());
        if cells.len() <= 16 || level == 0 || far.length_squared() <= radius * radius {
            each(cells);
            return;
        }
        let quarter = 1u64 << (2 * (level - 1));
        let mut from = cells.start;
        for k in 1..=4 {
            let end = start + k * quarter;
            let to = from + self.codes[from..cells.end].partition_point(|&c| c < end);
            self.near_in(end - quarter, level - 1, from..to, within, each);
            from = to;
        }
    }

    /// The cells `i`'s own width from it across its four edges and, with 8
    /// `sides`, its corners.
    pub fn beside(&self, i: usize, sides: usize) -> impl Iterator<Item = usize> + '_ {
        self.neighbours[i][..sides]
            .iter()
            .copied()
            .filter(|&j| j != u32::MAX)
            .map(|j| j as usize)
    }

    fn neighbours_of(&self, i: usize) -> [u32; 8] {
        let size = 1i64 << self.levels[i];
        let low = corner(self.codes[i]);
        let middle = size / 2;
        let (x, y) = (i64::from(low.x) + middle, i64::from(low.y) + middle);
        [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ]
        .map(|(a, b)| {
            self.find(x + a * size, y + b * size)
                .map_or(u32::MAX, |j| j as u32)
        })
    }

    /// Every edge between two cells once, as long as `open` finds a bed under
    /// water along it that runs on into both cells' `parts`, and no longer
    /// than the way on through either is wide.
    pub fn faces(&self, parts: &[Option<Part>], open: &dyn Fn(Vec2) -> Option<f32>) -> Vec<Face> {
        let mut faces = Vec::with_capacity(2 * self.len());
        for i in 0..self.len() {
            let size = 1i64 << self.levels[i];
            let low = corner(self.codes[i]);
            let (x, y) = (i64::from(low.x), i64::from(low.y));
            let corner = self.first + low.as_vec2() * self.spacing;
            let side = size as f32 * self.spacing;
            for along_y in [false, true] {
                let beside = |k: i64| {
                    if along_y {
                        self.find(x + k, y + size)
                    } else {
                        self.find(x + size, y + k)
                    }
                };
                let half = size / 2;
                let (a, b) = (beside(0), beside(half));
                let whole = [(a, size)];
                let halves = [(a, half), (b, half)];
                let sides: &[_] =
                    if half == 0 || a.is_some_and(|j| self.levels[j] >= self.levels[i]) {
                        &whole
                    } else {
                        &halves
                    };
                for (part, &(j, length)) in sides.iter().enumerate() {
                    let Some(j) = j else { continue };
                    let length = length as f32 * self.spacing;
                    let (mut n, mut bed) = (0.0, 0.0);
                    let mut heights = [None; PROBES];
                    let mut meets = [[false; PROBES]; 2];
                    for k in 0..PROBES {
                        let run = length * (part as f32 + (k as f32 + 0.5) / PROBES as f32);
                        let p = if along_y {
                            Vec2::new(run, side)
                        } else {
                            Vec2::new(side, run)
                        };
                        heights[k] = open(corner + p);
                        for (meets, (cell, last)) in meets.iter_mut().zip([(i, true), (j, false)]) {
                            let from = self.first + self.low(cell);
                            let along = corner + p - from;
                            let along = if along_y { along.x } else { along.y };
                            let lane = (along / self.size(cell) * PROBES as f32) as usize;
                            let row = if last { PROBES - 1 } else { 0 };
                            let bit = if along_y {
                                row * PROBES + lane
                            } else {
                                lane * PROBES + row
                            };
                            meets[k] = parts[cell].is_some_and(|p| p.wet >> bit & 1 == 1);
                        }
                    }
                    let mut end = 0;
                    for run in heights.chunk_by(|a, b| a.is_some() == b.is_some()) {
                        let lanes = end..end + run.len();
                        end = lanes.end;
                        if meets.iter().all(|m| m[lanes.clone()].contains(&true)) {
                            for height in run.iter().flatten() {
                                n += 1.0;
                                bed += height;
                            }
                        }
                    }
                    if n == 0.0 {
                        continue;
                    }
                    faces.push(Face {
                        low: i as u32,
                        high: j as u32,
                        along_y,
                        length: length * n / PROBES as f32,
                        bed: Some(bed / n),
                        at: if along_y { corner.y } else { corner.x } + side,
                    });
                }
            }
        }
        // What is open of each cell's sides, low and high along x and y, and
        // the bed there, weighed by it.
        let mut sides = vec![[[0.0f32; 2]; 2]; self.len()];
        let mut beds = sides.clone();
        for face in &faces {
            let axis = usize::from(face.along_y);
            for (i, side) in [(face.low as usize, 1), (face.high as usize, 0)] {
                sides[i][axis][side] += face.length;
                beds[i][axis][side] += face.length * face.bed.unwrap_or(0.0);
            }
        }
        // A sill inside a cell, higher than the bed at either side, is what
        // the water has to clear at the side it is nearer to.
        for face in &mut faces {
            let axis = usize::from(face.along_y);
            for (i, side) in [(face.low as usize, 1), (face.high as usize, 0)] {
                let (sides, beds) = (sides[i][axis], beds[i][axis]);
                if let Some(part) = &parts[i]
                    && sides[0].min(sides[1]) > 0.0
                    && part.crest[axis][side] > (beds[0] / sides[0]).max(beds[1] / sides[1])
                {
                    face.bed = face.bed.map(|bed| bed.max(part.crest[axis][side]));
                }
            }
        }
        // Where less leads through a cell than into it and out of it, the
        // side the narrows is nearer to is no wider than they are.
        let mut share = vec![[[1.0f32; 2]; 2]; self.len()];
        for (i, part) in parts.iter().enumerate() {
            let Some(part) = part.filter(|p| p.wet != Wet::MAX) else {
                continue;
            };
            let lane = self.size(i) / PROBES as f32;
            for axis in 0..2 {
                let wet = if axis == 0 {
                    part.wet
                } else {
                    turned(part.wet)
                };
                let most = sides[i][axis][0].min(sides[i][axis][1]);
                let width = ways(wet) as f32 * lane;
                if width + lane < most {
                    let across = |x: usize| (wet >> x & 0x0101_0101_0101_0101).count_ones();
                    let narrows = (0..PROBES).min_by_key(|x| across(*x)).unwrap_or(0);
                    let side = usize::from(2 * narrows >= PROBES);
                    share[i][axis][side] = width / sides[i][axis][side];
                }
            }
        }
        for face in &mut faces {
            let axis = usize::from(face.along_y);
            face.length *=
                share[face.low as usize][axis][1].min(share[face.high as usize][axis][0]);
        }
        faces.retain(|face| face.length > 0.0);
        faces
    }

    /// A cell's lowest corner, from the lattice's.
    fn low(&self, i: usize) -> Vec2 {
        corner(self.codes[i]).as_vec2() * self.spacing
    }

    /// What a value held by the cells reads as at `p` (from the course's
    /// grid origin): each cell's share of it and that share's gradient (per
    /// m). Between cells of one size it is bilinear. Where larger ones begin
    /// it goes over, across the last of the smaller, to what those give.
    pub fn stencil(&self, p: Vec2, take: &mut dyn FnMut(usize, f32, Vec2)) {
        let p = (p - self.first) / self.spacing;
        let spacing = self.spacing;
        let take: &mut dyn FnMut(usize, f32, Vec2) = &mut |i, w, slope| take(i, w, slope / spacing);
        let at = p.floor();
        let Some(i) = self.find(at.x as i64, at.y as i64) else {
            // Beside the channel's cells: as the finest near it reads.
            for level in 0..=self.coarsest {
                let size = (1u32 << level) as f32;
                let base = (p / size - Vec2::splat(0.5)).floor();
                if (0..4).any(|k| {
                    let node = (base + Vec2::new((k % 2) as f32, (k / 2) as f32)) * size;
                    self.find(node.x as i64, node.y as i64)
                        .is_some_and(|i| self.levels[i] == level)
                }) {
                    return self.plane(level, p, 1.0, Vec2::ZERO, take);
                }
            }
            return;
        };
        let level = self.levels[i];
        let size = 1i64 << level;
        let low = corner(self.codes[i]);
        let (x, y) = (i64::from(low.x), i64::from(low.y));
        // From the cell's middle, 1 at its edge.
        let off = (p - low.as_vec2()) * (2.0 / size as f32) - Vec2::ONE;
        let side = Vec2::new(
            if off.x < 0.0 { -1. } else { 1. },
            if off.y < 0.0 { -1. } else { 1. },
        );
        let near = off.abs();
        let larger = |a: f32, b: f32| {
            self.find(
                x + size / 2 + a as i64 * size,
                y + size / 2 + b as i64 * size,
            )
            .is_some_and(|j| self.levels[j] > level)
        };
        let mut over = (0.0, Vec2::ZERO);
        let slope = side * (2.0 / size as f32);
        for (is, share, slope) in [
            (larger(side.x, 0.0), near.x, Vec2::new(slope.x, 0.0)),
            (larger(0.0, side.y), near.y, Vec2::new(0.0, slope.y)),
            (
                larger(side.x, side.y),
                near.min_element(),
                if near.x < near.y {
                    Vec2::new(slope.x, 0.0)
                } else {
                    Vec2::new(0.0, slope.y)
                },
            ),
        ] {
            if is && share > over.0 {
                over = (share, slope);
            }
        }
        self.plane(level, p, 1.0 - over.0, -over.1, take);
        if over.0 > 0.0 {
            self.plane(level + 1, p, over.0, over.1, take);
        }
    }

    /// `share` of the bilinear reading at `p` (finest cells) of the lattice
    /// whose cells are at `level`.
    fn plane(
        &self,
        level: u8,
        p: Vec2,
        share: f32,
        slope: Vec2,
        take: &mut dyn FnMut(usize, f32, Vec2),
    ) {
        let size = (1u32 << level) as f32;
        let g = p / size - Vec2::splat(0.5);
        let base = g.floor();
        let f = g - base;
        for k in 0..4 {
            let (x, y) = (k % 2, k / 2);
            let wx = [1.0 - f.x, f.x][x];
            let wy = [1.0 - f.y, f.y][y];
            let rise = Vec2::new(if x == 0 { -wy } else { wy }, if y == 0 { -wx } else { wx });
            let node = (base + Vec2::new(x as f32, y as f32)) * size;
            self.node(
                level,
                (node.x as i64, node.y as i64),
                share * wx * wy,
                share * rise / size + slope * (wx * wy),
                take,
            );
        }
    }

    /// A lattice's cell at `level` in the leaves there are: itself, the
    /// reading at its middle of the larger one it lies in, or the mean of
    /// the smaller.
    fn node(
        &self,
        level: u8,
        at: (i64, i64),
        share: f32,
        slope: Vec2,
        take: &mut dyn FnMut(usize, f32, Vec2),
    ) {
        let (Ok(x), Ok(y)) = (u32::try_from(at.0), u32::try_from(at.1)) else {
            return;
        };
        let half = (1i64 << level) / 2;
        let start = code(UVec2::new(x, y));
        match self.find(at.0, at.1) {
            Some(i) if self.levels[i] == level => take(i, share, slope),
            Some(i) if self.levels[i] > level => {
                let middle = UVec2::new(x, y).as_vec2() + Vec2::splat(0.5 * (1u32 << level) as f32);
                // Constant over the reading's own point.
                let mut inner = |j: usize, w: f32, _: Vec2| take(j, share * w, slope * w);
                self.plane(self.levels[i], middle, 1.0, Vec2::ZERO, &mut inner);
            }
            _ => {
                let from = self.codes.partition_point(|&c| c < start);
                if level > 0
                    && self
                        .codes
                        .get(from)
                        .is_some_and(|&c| c - start < 1 << (2 * level))
                {
                    for (a, b) in [(0, 0), (half, 0), (0, half), (half, half)] {
                        self.node(
                            level - 1,
                            (at.0 + a, at.1 + b),
                            0.25 * share,
                            0.25 * slope,
                            take,
                        );
                    }
                }
            }
        }
    }
}
