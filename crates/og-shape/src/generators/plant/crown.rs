//! A crown's volume and the space inside it: the envelope a plant's limbs
//! fill ([`Envelope`], fitted to where its unconstrained growth reaches),
//! and the occupancy its limbs compete for ([`Space`]).
//!
//! The envelope is a level set: [`Envelope::depth`] is 1 on its surface,
//! 0 at its heart and above 1 outside, so "how far in" reads the same for
//! every shape. Growth steers a limb back inside when its next section
//! would leave it and stops it well past it; a child leaves its parent
//! towards the emptier and brighter side ([`Space::score`]); and a leaf is
//! kept with the light that reaches its depth ([`Envelope::exposure`]):
//! the outside of the crown dense, its inside sparse, as a tree's own
//! shade prunes it.

use super::desc::CrownShape;

use glam::{DVec3, Vec3Swizzles};

#[derive(Clone, Copy, Debug)]
pub(super) struct Envelope {
    shape: CrownShape,
    /// The crown's axis (x, z) and its foot and top heights.
    axis: [f64; 2],
    base: f64,
    top: f64,
    radius: f64,
}

/// For the ellipse-like shapes, the height (as a share of the crown's)
/// of their widest row.
fn widest(shape: CrownShape) -> f64 {
    match shape {
        CrownShape::Umbrella => 0.72,
        CrownShape::Weeping => 0.62,
        _ => 0.5,
    }
}

/// The most an umbrella crown's height is of its radius.
const FLAT: f64 = 1.05;

impl Envelope {
    /// The envelope of `shape` over `points` (where unconstrained growth
    /// put its limbs), its foot at `base`: as tall as they reach and as
    /// wide as nine in ten of them, round the trunk's axis `axis`.
    pub fn fit(shape: CrownShape, points: &[DVec3], axis: [f64; 2], base: f64) -> Option<Self> {
        let mut top = base;
        let mut count = 0usize;
        for p in points.iter().filter(|p| p.y >= base) {
            top = top.max(p.y);
            count += 1;
        }
        let h = top - base;
        if count < 4 || h < 1e-3 {
            return None;
        }
        let mut reach: Vec<f64> = Vec::with_capacity(count);
        for p in points.iter().filter(|p| p.y >= base) {
            let (dx, dz) = (p.x - axis[0], p.z - axis[1]);
            let r = (dx * dx + dz * dz).sqrt();
            if shape == CrownShape::Cone {
                let t = (p.y - base) / h;
                if t <= 0.85 {
                    reach.push(r / (1.0 - t).max(0.15));
                }
            } else {
                reach.push(r);
            }
        }
        if reach.len() < 4 {
            reach.clear();
            for p in points.iter().filter(|p| p.y >= base) {
                let (dx, dz) = (p.x - axis[0], p.z - axis[1]);
                reach.push((dx * dx + dz * dz).sqrt());
            }
        }
        reach.sort_by(f64::total_cmp);
        let radius = reach[(reach.len() * 9 / 10).min(reach.len() - 1)].max(0.05);
        // A flat crown is wider than it is high, however far its leader runs.
        let (h, top) = match shape {
            CrownShape::Umbrella => (h.min(FLAT * radius), top.min(base + FLAT * radius)),
            _ => (h, top),
        };
        // A weeping crown's sides hang below the limbs' feet.
        let base = match shape {
            CrownShape::Weeping => base - 0.35 * h,
            _ => base,
        };
        Some(Envelope {
            shape,
            axis,
            base,
            top: top + 0.04 * h,
            radius,
        })
    }

    /// Itself moved `by` of its radius along the level `ahead`.
    pub fn shifted(mut self, by: f64, ahead: DVec3) -> Self {
        self.axis[0] += by * self.radius * ahead.x;
        self.axis[1] += by * self.radius * ahead.z;
        self
    }

    pub fn height(&self) -> f64 {
        self.top - self.base
    }

    /// How deep `p` lies: 0 at the crown's heart, 1 on its surface, more
    /// outside it.
    pub fn depth(&self, p: DVec3) -> f64 {
        let h = self.height();
        let t = (p.y - self.base) / h;
        let (dx, dz) = (p.x - self.axis[0], p.z - self.axis[1]);
        let d = (dx * dx + dz * dz).sqrt() / self.radius;
        match self.shape {
            CrownShape::Cone => {
                if t < 0.0 {
                    1.0 - 4.0 * t + d
                } else {
                    d + t
                }
            }
            CrownShape::Column => d.max((2.0 * t - 1.0).abs()),
            _ => {
                let c = widest(self.shape);
                let s = if t < c {
                    (t - c) / c
                } else {
                    (t - c) / (1.0 - c)
                };
                (s * s + d * d).sqrt()
            }
        }
    }

    /// How far from `p` along the unit `dir` the surface lies (0 from
    /// outside it).
    pub fn reach(&self, p: DVec3, dir: DVec3) -> f64 {
        let (mut inside, mut outside) = (0.0, self.height() + 2.0 * self.radius);
        if self.depth(p) >= 1.0 {
            return 0.0;
        }
        // Every shape is convex, so there is one crossing.
        for _ in 0..24 {
            let mid = 0.5 * (inside + outside);
            if self.depth(p + dir * mid) < 1.0 {
                inside = mid;
            } else {
                outside = mid;
            }
        }
        inside
    }

    /// The crown's heart: where radial dome normals fan out from.
    pub fn heart(&self) -> DVec3 {
        let c = match self.shape {
            CrownShape::Cone => 0.3,
            CrownShape::Column => 0.5,
            s => widest(s),
        };
        DVec3::new(self.axis[0], self.base + c * self.height(), self.axis[1])
    }

    /// The direction from `p` into the crown: opposite the envelope's level-set
    /// gradient, so limbs deflect gently along the silhouette instead of
    /// curling inward into a closed cylinder.
    pub fn inward(&self, p: DVec3) -> DVec3 {
        let h = self.height();
        let r = self.radius;
        let t = (p.y - self.base) / h;
        let rad = DVec3::new(p.x - self.axis[0], 0.0, p.z - self.axis[1]);
        let rho = rad.length();
        let rad_dir = if rho > 1e-9 { rad / rho } else { DVec3::ZERO };
        let grad = match self.shape {
            CrownShape::Cone => {
                if t < 0.0 {
                    rad_dir / r - DVec3::Y * (4.0 / h)
                } else {
                    rad_dir / r + DVec3::Y / h
                }
            }
            CrownShape::Column => {
                let d = rho / r;
                let v = 2.0 * t - 1.0;
                if d >= v.abs() {
                    rad_dir
                } else {
                    DVec3::Y * v.signum()
                }
            }
            s => {
                let c = widest(s);
                let scale = if t < c { c } else { 1.0 - c };
                let st = (t - c) / scale;
                rad_dir * (rho / (r * r)) + DVec3::Y * (st / (scale * h))
            }
        };
        (-grad).normalize_or((self.heart() - p).normalize_or(DVec3::NEG_Y))
    }

    /// The direction from the crown's heart out through `p` and a little
    /// up: the way a leaf there faces the sky it sees.
    pub fn outward(&self, p: DVec3) -> DVec3 {
        let r = (p - self.heart()).normalize_or(DVec3::Y);
        (r + DVec3::new(0.0, 0.45, 0.0)).normalize_or(DVec3::Y)
    }

    /// The light reaching depth `p` (0..1): full in the outer `shell` of
    /// the crown, falling to none at its heart.
    pub fn exposure(&self, p: DVec3, shell: f64) -> f64 {
        let shell = shell.clamp(0.05, 1.0);
        ((self.depth(p) - (1.0 - shell)) / shell).clamp(0.0, 1.0)
    }

    /// The crown's box: its foot's corner and its top's.
    pub fn bounds(&self) -> [DVec3; 2] {
        let r = self.radius;
        [
            DVec3::new(self.axis[0] - r, self.base, self.axis[1] - r),
            DVec3::new(self.axis[0] + r, self.top, self.axis[1] + r),
        ]
    }
}

/// The ground (m²) within `reach` of `points` seen from above, and what
/// that encloses: a crown's outline as it is, its bays left out and the
/// gaps inside it filled.
pub(super) fn ground(points: &[DVec3], reach: f64) -> f64 {
    let Some(first) = points.first().map(|p| p.xz()) else {
        return 0.0;
    };
    let (lo, hi) =
        (points.iter().map(|p| p.xz())).fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let span = (hi - lo).max_element() + 2.0 * reach;
    // Four cells to the reach; a crown hundreds of leaves wide takes fewer.
    let cell = (0.25 * reach).max(span / 1024.0);
    let r = reach / cell;
    // One empty cell round it all, for the outside to join up in.
    let pad = r.ceil() + 1.0;
    let [w, h] = ((hi - lo) / cell)
        .to_array()
        .map(|v| (v + 2.0 * pad) as usize + 1);
    let mut covered = vec![false; w * h];
    for p in points {
        let c = (p.xz() - lo) / cell + pad;
        for y in (c.y - r).ceil() as usize..=(c.y + r) as usize {
            let up = y as f64 - c.y;
            let half = (r * r - up * up).max(0.0).sqrt();
            let (from, to) = ((c.x - half).ceil() as usize, (c.x + half) as usize);
            if from <= to {
                covered[y * w + from..=y * w + to].fill(true);
            }
        }
    }
    let mut outside = vec![false; w * h];
    let mut next = vec![0usize];
    outside[0] = true;
    while let Some(i) = next.pop() {
        let (x, y) = (i % w, i / w);
        let beside = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then_some(i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then_some(i + w),
        ];
        for j in beside.into_iter().flatten() {
            if !covered[j] && !outside[j] {
                outside[j] = true;
                next.push(j);
            }
        }
    }
    let inside = outside.iter().filter(|o| !**o).count();
    inside as f64 * cell * cell
}

/// Wood competes as it grows. Sky visibility is forecast from the whole
/// unconstrained canopy, so even the first bud sees the upper branches.
pub(super) struct Space {
    origin: DVec3,
    cell: f64,
    dims: [usize; 3],
    mass: Vec<f64>,
    sky: Vec<f64>,
}

impl Space {
    /// A grid over `env`'s box, about 10 cells across it.
    pub fn new(env: &Envelope, foliage: impl Iterator<Item = (DVec3, f64)>) -> Self {
        let [lo, hi] = env.bounds();
        let size = hi - lo;
        let cell = (size.max_element() / 10.0).max(0.05);
        let pad = DVec3::splat(cell);
        let origin = lo - pad;
        let span = size + 2.0 * pad;
        let dims = [
            ((span.x / cell).ceil() as usize).max(1),
            ((span.y / cell).ceil() as usize).max(1),
            ((span.z / cell).ceil() as usize).max(1),
        ];
        let mut space = Space {
            origin,
            cell,
            dims,
            mass: vec![0.0; dims[0] * dims[1] * dims[2]],
            sky: vec![0.0; dims[0] * dims[1] * dims[2]],
        };
        for (at, area) in foliage {
            if let Some(i) = space.index(at) {
                space.sky[i] += area / (cell * cell);
            }
        }
        // Transmission down each column at cell centres. A leaf halfway
        // through its cell sees half that cell's projected area above it.
        let [nx, ny, nz] = dims;
        for z in 0..nz {
            for x in 0..nx {
                let mut above = 0.0;
                for y in (0..ny).rev() {
                    let i = (z * ny + y) * nx + x;
                    let area = space.sky[i];
                    space.sky[i] = og_core::math::double::exp(-above - 0.5 * area);
                    above += area;
                }
            }
        }
        space
    }

    /// Blend neighbouring columns and heights so a twig crossing a cell
    /// boundary doesn't jump from shadow to full sun.
    pub fn sky(&self, p: DVec3) -> f64 {
        let q = (p - self.origin) / self.cell - DVec3::splat(0.5);
        let base = q.floor();
        let t = q - base;
        let mut light = 0.0;
        for (z, wz) in [(0., 1. - t.z), (1., t.z)] {
            for (y, wy) in [(0., 1. - t.y), (1., t.y)] {
                for (x, wx) in [(0., 1. - t.x), (1., t.x)] {
                    let mut cell = base + DVec3::new(x, y, z);
                    // A hanging limb below the grid still sees the canopy.
                    cell.y = cell.y.max(0.0);
                    light += wx * wy * wz * self.cell_index(cell).map_or(1.0, |i| self.sky[i]);
                }
            }
        }
        light.clamp(0.0, 1.0)
    }

    fn index(&self, p: DVec3) -> Option<usize> {
        self.cell_index((p - self.origin) / self.cell)
    }

    fn cell_index(&self, q: DVec3) -> Option<usize> {
        if q.min_element() < 0.0 {
            return None;
        }
        let (x, y, z) = (q.x as usize, q.y as usize, q.z as usize);
        (x < self.dims[0] && y < self.dims[1] && z < self.dims[2])
            .then(|| (z * self.dims[1] + y) * self.dims[0] + x)
    }

    /// Adds `weight` per metre along the segment from `a` to `b`.
    pub fn add_segment(&mut self, a: DVec3, b: DVec3, weight: f64) {
        let len = a.distance(b);
        let steps = ((len / (0.5 * self.cell)).ceil() as usize).max(1);
        let w = weight * len / steps as f64;
        for k in 0..steps {
            let p = a.lerp(b, (k as f64 + 0.5) / steps as f64);
            if let Some(i) = self.index(p) {
                self.mass[i] += w;
            }
        }
    }

    /// The mass about `p`: its cell's and a share of its neighbours'.
    pub fn around(&self, p: DVec3) -> f64 {
        let mut m = 0.0;
        for dz in [-1.0, 0.0, 1.0] {
            for dy in [-1.0, 0.0, 1.0] {
                for dx in [-1.0, 0.0, 1.0] {
                    let w = if dx == 0.0 && dy == 0.0 && dz == 0.0 {
                        1.0
                    } else {
                        0.15
                    };
                    if let Some(i) = self.index(p + DVec3::new(dx, dy, dz) * self.cell) {
                        m += w * self.mass[i];
                    }
                }
            }
        }
        m / self.cell
    }

    /// Nearer the surface, more open sky and emptier is better. Saturate
    /// crowding so a dense whorl can't overwhelm the silhouette and light.
    pub fn score(&self, env: &Envelope, from: DVec3, to: DVec3, competition: f64) -> f64 {
        let mid = from.lerp(to, 0.6);
        let depth = env.depth(to);
        let light = depth.min(1.0) + self.sky(to);
        let outside = (depth - 1.0).max(0.0);
        let crowding = self.around(mid) + self.around(to);
        light - 2.0 * outside - competition * crowding / (1.0 + crowding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overhead_foliage_breaks_a_tie_between_equally_deep_buds() {
        let env = Envelope {
            shape: CrownShape::Ellipsoid,
            axis: [0.0; 2],
            base: 0.0,
            top: 10.0,
            radius: 5.0,
        };
        let from = DVec3::new(0.0, 4.5, 0.5);
        let left = from - 2.5 * DVec3::X;
        let right = from + 2.5 * DVec3::X;
        let cover = left + 2.0 * DVec3::Y;
        let space = Space::new(&env, std::iter::once((cover, 2.0)));
        assert!(space.sky(left) < space.sky(cover));
        assert!(space.sky(cover) < space.sky(cover + DVec3::Y));
        assert!(space.score(&env, from, left, 1.) < space.score(&env, from, right, 1.));
    }
}
