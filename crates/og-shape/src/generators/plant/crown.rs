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

use glam::DVec3;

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

impl Envelope {
    /// The envelope of `shape` over `points` (where unconstrained growth
    /// put its limbs), its foot at `base`: as tall as they reach and as
    /// wide as nine in ten of them, round the trunk's axis `axis`.
    pub fn fit(shape: CrownShape, points: &[DVec3], axis: [f64; 2], base: f64) -> Option<Self> {
        let mut top = base;
        let mut reach: Vec<f64> = Vec::with_capacity(points.len());
        for p in points.iter().filter(|p| p.y >= base) {
            top = top.max(p.y);
            let (dx, dz) = (p.x - axis[0], p.z - axis[1]);
            reach.push((dx * dx + dz * dz).sqrt());
        }
        if reach.len() < 4 || top - base < 1e-3 {
            return None;
        }
        reach.sort_by(f64::total_cmp);
        let radius = reach[(reach.len() * 9 / 10).min(reach.len() - 1)].max(0.05);
        // A weeping crown's sides hang below the limbs' feet.
        let base = match shape {
            CrownShape::Weeping => base - 0.35 * (top - base),
            _ => base,
        };
        Some(Envelope {
            shape,
            axis,
            base,
            top: top + 0.04 * (top - base),
            radius,
        })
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

    /// The direction from `p` into the crown: towards its heart.
    pub fn inward(&self, p: DVec3) -> DVec3 {
        let c = match self.shape {
            CrownShape::Cone => 0.3,
            CrownShape::Column => 0.5,
            s => widest(s),
        };
        let heart = DVec3::new(self.axis[0], self.base + c * self.height(), self.axis[1]);
        (heart - p).normalize_or(DVec3::NEG_Y)
    }

    /// The direction from the crown's heart out through `p` and a little
    /// up: the way a leaf there faces the sky it sees.
    pub fn outward(&self, p: DVec3) -> DVec3 {
        let r = -self.inward(p);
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

/// What occupies the crown: the length of wood and the leaves in each of
/// its cells.
pub(super) struct Space {
    origin: DVec3,
    cell: f64,
    dims: [usize; 3],
    mass: Vec<f64>,
}

impl Space {
    /// A grid over `env`'s box, about 10 cells across it.
    pub fn new(env: &Envelope) -> Self {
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
        Space {
            origin,
            cell,
            dims,
            mass: vec![0.0; dims[0] * dims[1] * dims[2]],
        }
    }

    fn index(&self, p: DVec3) -> Option<usize> {
        let q = (p - self.origin) / self.cell;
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

    /// The mass about `p`: its cell's and half its neighbours'.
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

    /// How well a limb from `from` to `to` grows: brighter (nearer the
    /// crown's surface and higher) and emptier is better, weighed by
    /// `competition`; outside the crown is worse the farther out.
    pub fn score(&self, env: &Envelope, from: DVec3, to: DVec3, competition: f64) -> f64 {
        let mid = from.lerp(to, 0.6);
        let depth = env.depth(to);
        let light = depth.min(1.0) + 0.3 * ((to.y - env.base) / env.height()).clamp(0.0, 1.0);
        let outside = (depth - 1.0).max(0.0);
        light - 2.0 * outside - competition * 0.6 * (self.around(mid) + self.around(to))
    }
}
