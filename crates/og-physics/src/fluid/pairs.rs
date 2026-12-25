//! The particle fluid's neighbour search: a spatial hash of cells one
//! radius wide, the same in two and three dimensions.

use super::solve::Point;

/// The bucket of a cell: cells one after the other along x are in buckets
/// one after the other (from the last to the first again), so that a run of
/// them is one or two ranges of particles.
fn bucket_of(c: [i32; 3], mask: u32) -> u32 {
    let row = (c[1] as u32).wrapping_mul(19_349_663) ^ (c[2] as u32).wrapping_mul(83_492_791);
    (row ^ (row >> 15)).wrapping_add(c[0] as u32) & mask
}

/// The rows of cells, as (y, z) from a particle's own, that hold the cells
/// after its own in z, then y, then x: its own row from its cell on, and the
/// whole of the others. The first two are those of a plane.
const ROWS: [[i32; 2]; 5] = [[0, 0], [1, 0], [-1, 1], [0, 1], [1, 1]];

/// Complete, index-sorted particle neighbourhoods in flat CSR layout:
/// particle `i`'s neighbours are `adj[offsets[i]..offsets[i + 1]]`, sorted
/// ascending so per-particle reductions are independent of lane scheduling.
#[derive(Debug, Default)]
pub(crate) struct Neighbours {
    pub offsets: Vec<u32>,
    pub adj: Vec<u32>,
}

impl Neighbours {
    #[inline]
    pub fn of(&self, i: usize) -> &[u32] {
        &self.adj[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }

    /// Drops the pairs `apart` says do not meet; it answers alike for (i, j)
    /// and (j, i).
    pub fn part<V: Point>(&mut self, apart: impl Fn(usize, usize) -> bool + Sync + Send) {
        let n = self.offsets.len() - 1;
        let cut = crate::lanes::map_ranges(n, V::grain(), |particles| {
            let mut cut = Vec::new();
            for i in particles {
                let start = self.offsets[i];
                for (k, &j) in self.of(i).iter().enumerate() {
                    if apart(i, j as usize) {
                        cut.push(start + k as u32);
                    }
                }
            }
            cut
        });
        let cut = cut.concat();
        if cut.is_empty() {
            return;
        }
        let mut gone = cut.iter().peekable();
        let (mut at, mut kept) = (0, 0);
        for i in 0..n {
            for k in at..self.offsets[i + 1] {
                if gone.next_if(|&&c| c == k).is_none() {
                    self.adj[kept as usize] = self.adj[k as usize];
                    kept += 1;
                }
            }
            at = self.offsets[i + 1];
            self.offsets[i + 1] = kept;
        }
        self.adj.truncate(kept as usize);
    }
}

/// Reusable working buffers for spatial-hash pair search and CSR transpose.
#[derive(Debug)]
pub(crate) struct PairsScratch<V> {
    cells: Vec<[i32; 3]>,
    first: Vec<u32>,
    fill: Vec<u32>,
    sorted: Vec<u32>,
    packed: Vec<(V, [i32; 3])>,
}

impl<V> Default for PairsScratch<V> {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            first: Vec::new(),
            fill: Vec::new(),
            sorted: Vec::new(),
            packed: Vec::new(),
        }
    }
}

/// Spatial-hash neighbour search.
pub(crate) struct Pairs;

impl Pairs {
    /// Builds the spatial hash (a bucket per cell of size `h`, at least
    /// twice as many buckets as particles) and fills `out` with complete,
    /// index-sorted CSR neighbourhoods. Each particle tests its own cell and
    /// the cells after it (half the cells around, so each pair is met once) a
    /// row at a time, with bucket hash collisions separated by cell
    /// coordinates.
    pub fn find_neighbours<V: Point>(
        positions: &[V],
        h: f32,
        scratch: &mut PairsScratch<V>,
        out: &mut Neighbours,
    ) {
        let n = positions.len();
        out.offsets.clear();
        out.offsets.resize(n + 1, 0);
        out.adj.clear();
        if n == 0 {
            return;
        }
        let inv = 1.0 / h;
        let table = (2 * n).max(16).next_power_of_two();
        let mask = table as u32 - 1;
        scratch.cells.clear();
        scratch.cells.reserve(n);
        for p in positions {
            scratch.cells.push(p.cell(inv));
        }
        // Counting sort: each bucket's particles in index order, their
        // cells and positions packed alongside.
        scratch.first.clear();
        scratch.first.resize(table + 1, 0);
        for c in &scratch.cells {
            scratch.first[bucket_of(*c, mask) as usize + 1] += 1;
        }
        for k in 0..table {
            scratch.first[k + 1] += scratch.first[k];
        }
        scratch.fill.clear();
        scratch.fill.extend_from_slice(&scratch.first);
        scratch.sorted.resize(n, 0);
        scratch.packed.resize(n, (V::ZERO, [0i32; 3]));
        for (i, c) in scratch.cells.iter().enumerate() {
            let b = bucket_of(*c, mask) as usize;
            let dst = scratch.fill[b] as usize;
            scratch.sorted[dst] = i as u32;
            scratch.packed[dst] = (positions[i], *c);
            scratch.fill[b] += 1;
        }
        let h2 = h * h;
        let cells = &scratch.cells;
        let first = &scratch.first;
        let sorted = &scratch.sorted;
        let packed = &scratch.packed;
        // Each pair once, as (lower, higher); then transposed directly into CSR.
        let search = |particles: std::ops::Range<usize>| {
            let mut found: Vec<(u32, u32)> = Vec::with_capacity(particles.len() * 24);
            for i in particles {
                let (p, c) = (positions[i], cells[i]);
                for (k, &[dy, dz]) in ROWS[..V::ROWS].iter().enumerate() {
                    let own = k == 0;
                    let (y, z) = (c[1] + dy, c[2] + dz);
                    let (from, cells) = if own { (c[0], 2) } else { (c[0] - 1, 3) };
                    let start = bucket_of([from, y, z], mask) as usize;
                    let end = start + cells;
                    let around = end.saturating_sub(table);
                    let runs = [
                        first[start] as usize..first[end - around] as usize,
                        0..first[around] as usize,
                    ];
                    for run in runs {
                        for (&j, (q, cj)) in sorted[run.clone()].iter().zip(&packed[run]) {
                            let near = (*q - p).length_squared() < h2;
                            if !near {
                                continue;
                            }
                            // Other rows share the buckets.
                            let along = cj[0].wrapping_sub(from) as u32;
                            if cj[1] != y || cj[2] != z || along >= cells as u32 {
                                continue;
                            }
                            if own && along == 0 && j as usize <= i {
                                continue;
                            }
                            let i = i as u32;
                            found.push(if i < j { (i, j) } else { (j, i) });
                        }
                    }
                }
            }
            found
        };
        let parts = crate::lanes::map_ranges(n, V::grain(), search);
        let mut total_edges = 0usize;
        for part in &parts {
            total_edges += part.len() * 2;
            for &(i, j) in part {
                out.offsets[i as usize + 1] += 1;
                out.offsets[j as usize + 1] += 1;
            }
        }
        for k in 0..n {
            out.offsets[k + 1] += out.offsets[k];
        }
        scratch.fill.clear();
        scratch.fill.extend_from_slice(&out.offsets);
        out.adj.resize(total_edges, 0);
        for part in &parts {
            for &(i, j) in part {
                let di = scratch.fill[i as usize] as usize;
                out.adj[di] = j;
                scratch.fill[i as usize] += 1;
                let dj = scratch.fill[j as usize] as usize;
                out.adj[dj] = i;
                scratch.fill[j as usize] += 1;
            }
        }
        let ranges = crate::lanes::ranges(n, V::grain());
        if ranges.len() <= 1 {
            for i in 0..n {
                let start = out.offsets[i] as usize;
                let end = out.offsets[i + 1] as usize;
                out.adj[start..end].sort_unstable();
            }
        } else {
            let offsets = &out.offsets;
            let mut rest = out.adj.as_mut_slice();
            let mut chunks: Vec<(std::ops::Range<usize>, &mut [u32])> =
                Vec::with_capacity(ranges.len());
            for r in ranges {
                let len = offsets[r.end] as usize - offsets[r.start] as usize;
                let (head, tail) = rest.split_at_mut(len);
                rest = tail;
                chunks.push((r, head));
            }
            og_lanes::for_each_mut(og_lanes::Site::Physics, &mut chunks, 1, |(r, slice)| {
                let base = offsets[r.start] as usize;
                for i in r.clone() {
                    let s = offsets[i] as usize - base;
                    let e = offsets[i + 1] as usize - base;
                    slice[s..e].sort_unstable();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::solve::jitter;
    use super::*;
    use og_core::glam::{Vec2, Vec3};

    fn finds_every_pair<V: Point>(of: fn(Vec3) -> V) {
        let (mut scratch, mut out) = (PairsScratch::default(), Neighbours::default());
        // From a table so small that rows share buckets and wrap about its
        // end, either side of the origin and far from it.
        for (n, at) in [(1, 0.0), (7, 0.0), (40, -3.0), (300, 0.0), (300, 900.0)] {
            let mut points: Vec<V> = (0..n)
                .map(|i| {
                    let along = |k| at + 1.5 * jitter(n, i, k);
                    of(Vec3::new(along(0), along(1), along(2)))
                })
                .collect();
            points.push(points[0]);
            let h = 0.3;
            Pairs::find_neighbours(&points, h, &mut scratch, &mut out);
            for (i, p) in points.iter().enumerate() {
                let near = |j: &u32| {
                    let j = *j as usize;
                    j != i && (points[j] - *p).length_squared() < h * h
                };
                let expected: Vec<u32> = (0..points.len() as u32).filter(near).collect();
                assert_eq!(out.of(i), expected, "particle {i} of {n} at {at}");
            }
        }
    }

    #[test]
    fn the_search_finds_every_pair_once_in_order() {
        finds_every_pair(|p| p);
        finds_every_pair::<Vec2>(|p| p.truncate());
    }
}
