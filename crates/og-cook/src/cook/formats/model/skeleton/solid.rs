//! The model filled in as cells, and its cross-sections split into limbs.
//! A cell is inside where the surface winds round it along most axes, so a
//! hole costs the rays through it and nothing else, and two shells may cross.
use glam::DVec3;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BinaryHeap};

/// Cells along the longest side.
const CELLS: f64 = 220.0;
/// Two humps of a cross-section are one limb where the waist between them is
/// this much of the thinner one.
const WAIST: f64 = 0.86;

pub(super) struct Solid {
    pub n: [usize; 3],
    pub lo: DVec3,
    pub cell: f64,
    inside: Vec<bool>,
    slices: [OnceCell<Vec<Slice>>; 3],
}

/// One limb's cut in a cross-section.
#[derive(Clone, Copy, Debug)]
pub(super) struct Blob {
    /// The middle of its core, so a fold or a sheet that touches it does not
    /// pull it.
    pub centre: DVec3,
    /// The largest circle in it.
    pub radius: f64,
    pub area: f64,
    /// Its bounds across the two other axes, in [`across`] order.
    pub lo: [f64; 2],
    pub hi: [f64; 2],
}

impl Blob {
    /// Whether `p` is over or under it, a blob of a cross-section up Y.
    pub fn covers(&self, p: &DVec3, near: f64) -> bool {
        let inside = |v: f64, k: usize| v > self.lo[k] - near && v < self.hi[k] + near;
        inside(p.z, 0) && inside(p.x, 1)
    }
}

pub(super) struct Slice {
    /// Each cell's blob and one more, 0 outside; the first other axis fastest.
    label: Vec<u16>,
    pub blobs: Vec<Blob>,
}

/// The axes a cross-section along `axis` spans.
pub(super) fn across(axis: usize) -> [usize; 2] {
    [(axis + 1) % 3, (axis + 2) % 3]
}

impl Solid {
    pub fn new(points: &[DVec3], triangles: &[[u32; 3]]) -> Solid {
        let (mut lo, mut hi) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for &p in points {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let cell = (hi - lo).max_element() / CELLS;
        lo -= DVec3::splat(2.0 * cell);
        let n = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / cell).ceil() as usize + 2);
        let mut votes = vec![0i8; n[0] * n[1] * n[2]];
        for axis in 0..3 {
            vote(points, triangles, lo, cell, n, axis, &mut votes);
        }
        Solid {
            n,
            lo,
            cell,
            inside: votes.into_iter().map(|v| v > 0).collect(),
            slices: Default::default(),
        }
    }

    fn index(&self, c: [usize; 3]) -> usize {
        c[0] + self.n[0] * (c[1] + self.n[1] * c[2])
    }

    fn cell_at(&self, p: DVec3) -> Option<[usize; 3]> {
        let c = [0, 1, 2].map(|k| ((p[k] - self.lo[k]) / self.cell).floor());
        (0..3)
            .all(|k| c[k] >= 0.0 && c[k] < self.n[k] as f64)
            .then(|| c.map(|v| v as usize))
    }

    pub fn contains(&self, p: DVec3) -> bool {
        self.cell_at(p).is_some_and(|c| self.inside[self.index(c)])
    }

    /// How far along `way` from `p` the solid goes on, up to `most`.
    pub fn reach(&self, p: DVec3, way: DVec3, most: f64) -> f64 {
        let mut t = 0.0;
        while t < most && self.contains(p + way * (t + 0.5 * self.cell)) {
            t += 0.5 * self.cell;
        }
        t
    }

    /// The cells of `region` reached from the one at `from`, each with the
    /// way to it inside the solid.
    pub fn flood(&self, from: DVec3, region: &dyn Fn(DVec3) -> bool) -> Vec<(f64, DVec3)> {
        self.ways(&[from], region)
            .into_iter()
            .map(|(d, c)| (d, DVec3::from([0, 1, 2].map(|k| self.place(k, c[k])))))
            .collect()
    }

    /// How far inside the body each place is from a line, infinite where no
    /// way leads.
    pub fn far(&self, line: &[DVec3], places: &[DVec3]) -> Vec<f64> {
        let mut from = Vec::new();
        for s in line.windows(2) {
            let steps = (s[0].distance(s[1]) / self.cell).ceil().max(1.0) as usize;
            from.extend((0..=steps).map(|i| s[0].lerp(s[1], i as f64 / steps as f64)));
        }
        let mut far = vec![f64::INFINITY; self.inside.len()];
        for (d, c) in self.ways(&from, &|_| true) {
            far[self.index(c)] = d;
        }
        places
            .iter()
            .map(|p| {
                self.cell_at(*p)
                    .map_or(f64::INFINITY, |c| far[self.index(c)])
            })
            .collect()
    }

    fn ways(&self, from: &[DVec3], region: &dyn Fn(DVec3) -> bool) -> Vec<(f64, [usize; 3])> {
        use std::cmp::Reverse;
        let place = |c: [usize; 3]| DVec3::from([0, 1, 2].map(|k| self.place(k, c[k])));
        let mut way: BTreeMap<usize, u64> = BTreeMap::new();
        let mut heap = BinaryHeap::new();
        for start in from.iter().filter_map(|p| self.cell_at(*p)) {
            heap.push(Reverse((0u64, start)));
            way.insert(self.index(start), 0);
        }
        let mut out = Vec::new();
        while let Some(Reverse((d, c))) = heap.pop() {
            if d > way[&self.index(c)] {
                continue;
            }
            // In thousandths of a cell, so ties fall the same way everywhere.
            out.push((d as f64 / 1000.0 * self.cell, c));
            for i in 0..27usize {
                let step = [i % 3, i / 3 % 3, i / 9];
                let long = step.iter().filter(|s| **s != 1).count();
                let next = [0, 1, 2].map(|k| (c[k] + step[k]).wrapping_sub(1));
                if long == 0 || (0..3).any(|k| next[k] >= self.n[k]) {
                    continue;
                }
                let at = self.index(next);
                if !self.inside[at] || !region(place(next)) {
                    continue;
                }
                let d = d + [0, 1000, 1414, 1732][long];
                let known = way.entry(at).or_insert(u64::MAX);
                if d < *known {
                    *known = d;
                    heap.push(Reverse((d, next)));
                }
            }
        }
        out
    }

    pub fn slices(&self, axis: usize) -> &[Slice] {
        self.slices[axis].get_or_init(|| (0..self.n[axis]).map(|i| self.cut(axis, i)).collect())
    }

    /// The cross-section a place lies in.
    pub fn level(&self, axis: usize, at: f64) -> usize {
        (((at - self.lo[axis]) / self.cell).floor().max(0.0) as usize).min(self.n[axis] - 1)
    }

    pub fn place(&self, axis: usize, level: usize) -> f64 {
        self.lo[axis] + (level as f64 + 0.5) * self.cell
    }

    /// The blob at a place in its cross-section along `axis`, looking up to
    /// `near` around it.
    pub fn blob(&self, axis: usize, p: DVec3, near: f64) -> Option<usize> {
        let c = self.cell_at(p)?;
        let [u, v] = across(axis);
        let slice = &self.slices(axis)[c[axis]];
        let span = (near / self.cell).ceil() as i64;
        let mut best: Option<(i64, u16)> = None;
        for j in -span..=span {
            for i in -span..=span {
                let (x, y) = (c[u] as i64 + i, c[v] as i64 + j);
                if x < 0 || y < 0 || x >= self.n[u] as i64 || y >= self.n[v] as i64 {
                    continue;
                }
                let label = slice.label[x as usize + self.n[u] * y as usize];
                let far = i * i + j * j;
                if label > 0
                    && far as f64 * self.cell * self.cell <= near * near
                    && best.is_none_or(|b| (far, label) < b)
                {
                    best = Some((far, label));
                }
            }
        }
        best.map(|b| usize::from(b.1) - 1)
    }

    fn cut(&self, axis: usize, level: usize) -> Slice {
        let [u, v] = across(axis);
        let (w, h) = (self.n[u], self.n[v]);
        let mut open = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut c = [0; 3];
                (c[axis], c[u], c[v]) = (level, x, y);
                open[x + w * y] = self.inside[self.index(c)];
            }
        }
        let depth = depths(&open, w, h);
        // Cells deepest first join the hump they touch; two humps that meet
        // stay two where the way between them is a waist.
        let mut order: Vec<u32> = (0..(w * h) as u32).filter(|&i| open[i as usize]).collect();
        order.sort_by(|&a, &b| {
            depth[b as usize]
                .total_cmp(&depth[a as usize])
                .then(a.cmp(&b))
        });
        let mut of = vec![u32::MAX; w * h];
        let mut humps: Vec<(u32, f64)> = Vec::new();
        fn root(humps: &[(u32, f64)], mut i: u32) -> u32 {
            while humps[i as usize].0 != i {
                i = humps[i as usize].0;
            }
            i
        }
        for i in order {
            let (x, y) = (i as usize % w, i as usize / w);
            let here = depth[i as usize];
            let mut own = u32::MAX;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (a, b) = (x as i64 + dx, y as i64 + dy);
                    if a < 0 || b < 0 || a >= w as i64 || b >= h as i64 {
                        continue;
                    }
                    let near = of[a as usize + w * b as usize];
                    if near == u32::MAX {
                        continue;
                    }
                    let near = root(&humps, near);
                    if own == u32::MAX {
                        own = near;
                    } else if near != own {
                        let (a, b) = (humps[own as usize].1, humps[near as usize].1);
                        let thin = a.min(b);
                        // A sheet has no hump of its own to lose.
                        let sheets = a.max(b) < 1.5;
                        if (here >= WAIST * thin && thin > 0.45 * a.max(b)) || sheets {
                            let (keep, lose) = if a >= b { (own, near) } else { (near, own) };
                            humps[lose as usize].0 = keep;
                            own = keep;
                        } else if b > a {
                            own = near;
                        }
                    }
                }
            }
            if own == u32::MAX {
                own = humps.len() as u32;
                humps.push((own, here));
            }
            of[i as usize] = own;
        }
        let mut name = vec![0u16; humps.len()];
        let mut sums: Vec<(DVec3, f64, Blob)> = Vec::new();
        let mut label = vec![0u16; w * h];
        for i in 0..w * h {
            if of[i] == u32::MAX {
                continue;
            }
            let r = root(&humps, of[i]);
            if name[r as usize] == 0 {
                name[r as usize] = sums.len() as u16 + 1;
                sums.push((
                    DVec3::ZERO,
                    0.0,
                    Blob {
                        centre: DVec3::ZERO,
                        radius: humps[r as usize].1 * self.cell,
                        area: 0.0,
                        lo: [f64::INFINITY; 2],
                        hi: [f64::NEG_INFINITY; 2],
                    },
                ));
            }
            label[i] = name[r as usize];
            let (sum, mass, blob) = &mut sums[usize::from(label[i]) - 1];
            let mut p = DVec3::ZERO;
            p[axis] = self.place(axis, level);
            p[u] = self.place(u, i % w);
            p[v] = self.place(v, i / w);
            if depth[i] * self.cell >= 0.5 * blob.radius {
                *sum += p;
                *mass += 1.0;
            }
            blob.area += self.cell * self.cell;
            for (k, a) in [u, v].into_iter().enumerate() {
                blob.lo[k] = blob.lo[k].min(p[a] - 0.5 * self.cell);
                blob.hi[k] = blob.hi[k].max(p[a] + 0.5 * self.cell);
            }
        }
        Slice {
            label,
            blobs: sums
                .into_iter()
                .map(|(sum, mass, blob)| Blob {
                    centre: sum / mass,
                    ..blob
                })
                .collect(),
        }
    }
}

/// Adds one axis's say on each cell: how often the surface winds round it on
/// the way in. A ray that does not wind back to nothing went through a hole
/// and says nothing.
fn vote(
    points: &[DVec3],
    triangles: &[[u32; 3]],
    lo: DVec3,
    cell: f64,
    n: [usize; 3],
    axis: usize,
    votes: &mut [i8],
) {
    let [u, v] = across(axis);
    let mut rays: Vec<Vec<(f64, i32)>> = vec![Vec::new(); n[u] * n[v]];
    for t in triangles {
        let p = t.map(|i| (points[i as usize] - lo) / cell - DVec3::splat(0.5));
        let [a, b, c] = p;
        let whole = (b[u] - a[u]) * (c[v] - a[v]) - (b[v] - a[v]) * (c[u] - a[u]);
        if whole == 0.0 {
            continue;
        }
        let span = |k: usize| {
            let (least, most) = (
                a[k].min(b[k]).min(c[k]).ceil().max(0.0) as usize,
                a[k].max(b[k]).max(c[k]).floor(),
            );
            let most = if most < 0.0 { 0 } else { most as usize + 1 };
            least..most.min(n[k])
        };
        for y in span(v) {
            for x in span(u) {
                // Off the grid by a hair, so no ray runs along an edge.
                let (px, py) = (x as f64 + 3.1e-6, y as f64 + 1.7e-6);
                let part = |s: DVec3, e: DVec3| {
                    ((s[u] - px) * (e[v] - py) - (s[v] - py) * (e[u] - px)) / whole
                };
                let (wa, wb, wc) = (part(b, c), part(c, a), part(a, b));
                if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 {
                    let at = wa * a[axis] + wb * b[axis] + wc * c[axis];
                    rays[x + n[u] * y].push((at, if whole > 0.0 { -1 } else { 1 }));
                }
            }
        }
    }
    for (r, ray) in rays.iter_mut().enumerate() {
        if ray.iter().map(|h| h.1).sum::<i32>() != 0 || ray.is_empty() {
            continue;
        }
        ray.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (mut next, mut winds) = (0, 0);
        for i in 0..n[axis] {
            while next < ray.len() && ray[next].0 <= i as f64 {
                winds += ray[next].1;
                next += 1;
            }
            let mut c = [0; 3];
            (c[axis], c[u], c[v]) = (i, r % n[u], r / n[u]);
            votes[c[0] + n[0] * (c[1] + n[1] * c[2])] += if winds > 0 { 1 } else { -1 };
        }
    }
}

/// Each open cell's distance to the nearest closed one, in cells
/// (Felzenszwalb and Huttenlocher's lower envelope of parabolas).
fn depths(open: &[bool], w: usize, h: usize) -> Vec<f64> {
    fn pass(f: &[f64], out: &mut [f64], at: &mut Vec<usize>, from: &mut Vec<f64>) {
        at.clear();
        from.clear();
        for q in 0..f.len() {
            if f[q].is_infinite() {
                continue;
            }
            let value = |p: usize| f[p] + (p * p) as f64;
            let mut s = f64::NEG_INFINITY;
            while let Some(&p) = at.last() {
                s = (value(q) - value(p)) / (2.0 * (q as f64 - p as f64));
                if s > *from.last().expect("one start each") {
                    break;
                }
                at.pop();
                from.pop();
                s = f64::NEG_INFINITY;
            }
            at.push(q);
            from.push(s);
        }
        let mut k = 0;
        for (q, o) in out.iter_mut().enumerate() {
            if at.is_empty() {
                *o = f64::INFINITY;
                continue;
            }
            while k + 1 < at.len() && from[k + 1] < q as f64 {
                k += 1;
            }
            let d = q as f64 - at[k] as f64;
            *o = d * d + f[at[k]];
        }
    }
    let mut grid: Vec<f64> = open
        .iter()
        .map(|&o| if o { f64::INFINITY } else { 0.0 })
        .collect();
    let (mut at, mut from) = (Vec::new(), Vec::new());
    let mut row = vec![0.0; w.max(h)];
    let mut line = vec![0.0; h];
    for x in 0..w {
        for y in 0..h {
            line[y] = grid[x + w * y];
        }
        pass(&line, &mut row[..h], &mut at, &mut from);
        for y in 0..h {
            grid[x + w * y] = row[y];
        }
    }
    for y in 0..h {
        let line = grid[w * y..w * (y + 1)].to_vec();
        pass(&line, &mut row[..w], &mut at, &mut from);
        for x in 0..w {
            grid[x + w * y] = row[x].sqrt();
        }
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from `lo` to `hi`, without its top when `open`.
    fn cuboid(lo: DVec3, hi: DVec3, open: bool, to: &mut (Vec<DVec3>, Vec<[u32; 3]>)) {
        let base = to.0.len() as u32;
        for i in 0..8 {
            let pick = |bit: usize, k: usize| if i >> bit & 1 == 1 { hi[k] } else { lo[k] };
            to.0.push(DVec3::new(pick(0, 0), pick(1, 1), pick(2, 2)));
        }
        let mut quads = vec![
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        if !open {
            quads.push([2, 6, 7, 3]);
        }
        for q in quads {
            to.1.push([base + q[0], base + q[1], base + q[2]]);
            to.1.push([base + q[0], base + q[2], base + q[3]]);
        }
    }

    #[test]
    fn a_holed_shell_is_solid_and_touching_limbs_are_two() {
        let mut m = Default::default();
        // Two posts joined by a thin web, the first without its top.
        cuboid(DVec3::ZERO, DVec3::new(0.2, 1.0, 0.2), true, &mut m);
        cuboid(
            DVec3::new(0.3, 0.0, 0.0),
            DVec3::new(0.5, 1.0, 0.2),
            false,
            &mut m,
        );
        cuboid(
            DVec3::new(0.19, 0.0, 0.08),
            DVec3::new(0.31, 0.5, 0.12),
            false,
            &mut m,
        );
        let s = Solid::new(&m.0, &m.1);
        assert!(s.contains(DVec3::new(0.1, 0.9, 0.1)));
        assert!(s.contains(DVec3::new(0.25, 0.3, 0.1)));
        assert!(!s.contains(DVec3::new(0.25, 0.7, 0.1)));
        for y in [0.3, 0.7] {
            let a = s.blob(1, DVec3::new(0.1, y, 0.1), 0.0).unwrap();
            let b = s.blob(1, DVec3::new(0.4, y, 0.1), 0.0).unwrap();
            assert_ne!(a, b);
            let blob = s.slices(1)[s.level(1, y)].blobs[a];
            assert!((blob.centre.x - 0.1).abs() < 0.02 && (blob.radius - 0.1).abs() < 0.01);
        }
    }
}
