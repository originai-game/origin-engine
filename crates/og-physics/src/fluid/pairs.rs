//! The particle fluid's neighbour search: a spatial hash of cells one
//! radius wide, the same in two and three dimensions.

use super::solve::Point;

fn bucket_of(c: [i32; 3], mask: u32) -> u32 {
    let h = (c[0] as u32).wrapping_mul(0x8da6_b343)
        ^ (c[1] as u32).wrapping_mul(0xd816_3841)
        ^ (c[2] as u32).wrapping_mul(0xcb1a_b31f);
    (h ^ (h >> 16)) & mask
}

/// The cell itself and the 13 of the 26 around it that come after it
/// (z, then y, then x first). The first five are the cell and the four
/// after it in its own plane: what a 2D fluid searches
/// ([`Point::FORWARD`]).
const FORWARD: [[i32; 3]; 14] = [
    [0, 0, 0],
    [1, 0, 0],
    [-1, 1, 0],
    [0, 1, 0],
    [1, 1, 0],
    [-1, -1, 1],
    [0, -1, 1],
    [1, -1, 1],
    [-1, 0, 1],
    [0, 0, 1],
    [1, 0, 1],
    [-1, 1, 1],
    [0, 1, 1],
    [1, 1, 1],
];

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
    /// the forward cells after it (half the cells around, so each pair is met
    /// once), with bucket hash collisions separated by cell coordinates.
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
                for &[dx, dy, dz] in &FORWARD[..V::FORWARD] {
                    let cell = [c[0] + dx, c[1] + dy, c[2] + dz];
                    let b = bucket_of(cell, mask) as usize;
                    let range = first[b] as usize..first[b + 1] as usize;
                    let own = dx == 0 && dy == 0 && dz == 0;
                    for (&j, (q, cj)) in sorted[range.clone()].iter().zip(&packed[range]) {
                        if *cj != cell || (own && j as usize <= i) {
                            continue;
                        }
                        if (*q - p).length_squared() < h2 {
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
