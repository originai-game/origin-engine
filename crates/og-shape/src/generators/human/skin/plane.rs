//! Square planes of numbers over the head's uv layout, first row at the top.
use super::super::raster;
use super::Model;
use glam::{DVec2, DVec3};
use og_core::math::double::exp;

/// A plane's values, read anywhere in 0..1 by uv.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Plane {
    pub side: usize,
    pub values: Vec<f32>,
}

impl Plane {
    pub fn new(side: usize) -> Self {
        Self {
            side,
            values: vec![0.0; side * side],
        }
    }

    /// Averaged by halves until it is no finer than `side`.
    pub fn no_finer_than(mut self, side: usize) -> Self {
        while self.side > side {
            let half = self.side / 2;
            let at = |x: usize, y: usize| self.values[y * self.side + x];
            let values = (0..half * half)
                .map(|i| {
                    let (x, y) = (2 * (i % half), 2 * (i / half));
                    0.25 * (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1))
                })
                .collect();
            self = Self { side: half, values };
        }
        self
    }

    fn cell(&self, x: f64) -> (isize, f32) {
        let at = x * self.side as f64 - 0.5;
        (at.floor() as isize, (at - at.floor()) as f32)
    }

    fn clamped(&self, i: isize) -> usize {
        i.clamp(0, self.side as isize - 1) as usize
    }

    pub fn linear(&self, u: f64, v: f64) -> f32 {
        let ((x, fx), (y, fy)) = (self.cell(u), self.cell(v));
        let row = |y: isize| {
            let row = self.clamped(y) * self.side;
            let [a, b] = [x, x + 1].map(|x| self.values[row + self.clamped(x)]);
            a + (b - a) * fx
        };
        let (a, b) = (row(y), row(y + 1));
        a + (b - a) * fy
    }

    /// Through a cubic B-spline, whose slope is as smooth as a normal map
    /// asks for.
    pub fn cubic(&self, u: f64, v: f64) -> f32 {
        let ((x, fx), (y, fy)) = (self.cell(u), self.cell(v));
        let shares = |t: f32| {
            let (s, t2) = (1.0 - t, t * t);
            let t3 = t2 * t;
            [
                s * s * s / 6.0,
                (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0,
                (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0,
                t3 / 6.0,
            ]
        };
        let (across, down) = (shares(fx), shares(fy));
        let columns = [x - 1, x, x + 1, x + 2].map(|x| self.clamped(x));
        let mut sum = 0.0;
        for (k, share) in down.iter().enumerate() {
            let row = self.clamped(y - 1 + k as isize) * self.side;
            let line: f32 = columns
                .iter()
                .zip(across)
                .map(|(&c, s)| self.values[row + c] * s)
                .sum();
            sum += line * share;
        }
        sum
    }

    /// Spread by a Gaussian of `sigma`, in uv.
    pub fn blur(mut self, sigma: f64) -> Self {
        let sigma = sigma * self.side as f64;
        let reach = (3.0 * sigma).ceil() as isize;
        let mut shares: Vec<f32> = (-reach..=reach)
            .map(|i| exp(-0.5 * (i * i) as f64 / (sigma * sigma)) as f32)
            .collect();
        let sum: f32 = shares.iter().sum();
        shares.iter_mut().for_each(|s| *s /= sum);
        let n = self.side;
        // Twice along rows into columns: once each way, and upright again.
        for _ in 0..2 {
            let mut turned = vec![0.0; n * n];
            for y in 0..n {
                let row = &self.values[y * n..][..n];
                for x in 0..n {
                    turned[x * n + y] = shares
                        .iter()
                        .zip(x as isize - reach..)
                        .map(|(s, i)| s * row[self.clamped(i)])
                        .sum();
                }
            }
            self.values = turned;
        }
        self
    }

    /// Calls `f` for each texel whose middle is within `reach` of the box
    /// round `points`, with that middle.
    pub fn near(&mut self, points: &[DVec2], reach: f64, mut f: impl FnMut(DVec2, &mut f32)) {
        let lo = points.iter().copied().reduce(DVec2::min);
        let hi = points.iter().copied().reduce(DVec2::max);
        let (Some(lo), Some(hi)) = (lo, hi) else {
            return;
        };
        let n = self.side as f64;
        let span = |lo: f64, hi: f64| {
            let from = ((lo - reach) * n - 0.5).ceil().max(0.0) as usize;
            from..(((hi + reach) * n - 0.5).floor() + 1.0).clamp(0.0, n) as usize
        };
        for y in span(lo.y, hi.y) {
            for x in span(lo.x, hi.x) {
                let at = DVec2::new(x as f64 + 0.5, y as f64 + 0.5) / n;
                f(at, &mut self.values[y * self.side + x]);
            }
        }
    }

    /// A tapering hair along `points`: `width` across and `strength` opaque
    /// at its root. One thinner than a texel covers its share of it.
    pub fn hair(&mut self, points: &[DVec2], width: f64, strength: f64) {
        let texel = 1.0 / self.side as f64;
        let thick = width.max(texel);
        let strength = strength * (width / thick);
        let last = points.len().saturating_sub(1).max(1) as f64;
        for (i, ends) in points.windows(2).enumerate() {
            self.near(ends, 0.5 * thick + texel, |p, value| {
                let (t, d) = along(p, ends[0], ends[1]);
                let gone = (i as f64 + t) / last;
                let cover = (0.5 + (0.5 * thick - d) / texel).clamp(0.0, 1.0);
                let ink = cover * strength * (1.0 - 0.75 * gone * gone.sqrt());
                *value = value.max(ink as f32);
            });
        }
    }
}

/// Where along `a` to `b` a point is nearest, 0..1, and how far it is.
pub(super) fn along(p: DVec2, a: DVec2, b: DVec2) -> (f64, f64) {
    let e = b - a;
    let t = ((p - a).dot(e) / e.length_squared().max(1e-18)).clamp(0.0, 1.0);
    (t, (p - a - e * t).length())
}

/// The head's vertex groups as soft shapes in uv.
pub(super) struct Regions {
    corners: Vec<DVec3>,
    faces: Vec<[u32; 3]>,
    /// The groups all three of a face's corners are in.
    within: Vec<u64>,
}

impl Regions {
    /// What a region is drawn at: its edges are soft over several texels.
    const SIDE: usize = 512;

    pub fn new(m: &Model) -> Self {
        let skin = m.head_groups.mask("skin");
        let (mut corners, mut within) = (Vec::new(), Vec::new());
        for (t, uvs) in m.head_triangles.iter().zip(m.head_uvs.as_chunks::<3>().0) {
            let all = t
                .iter()
                .fold(u64::MAX, |g, &i| g & m.head_groups.bits[i as usize]);
            if all & skin == 0 {
                continue;
            }
            within.push(all);
            corners.extend(uvs.map(|[u, v]| {
                DVec3::new(f64::from(u), 1.0 - f64::from(v), 0.0) * Self::SIDE as f64
            }));
        }
        let faces = (0..within.len() as u32)
            .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
            .collect();
        Self {
            corners,
            faces,
            within,
        }
    }

    /// 1 inside any of the groups in `mask`, softened over `sigma`.
    pub fn soft(&self, mask: u64, sigma: f64) -> Plane {
        let faces: Vec<[u32; 3]> = self
            .faces
            .iter()
            .zip(&self.within)
            .filter(|(_, g)| *g & mask != 0)
            .map(|(f, _)| *f)
            .collect();
        let drawn = raster::draw(&faces, Self::SIDE, Self::SIDE, |i| self.corners[i as usize]);
        let inside = |f: &u32| f32::from(*f != u32::MAX);
        Plane {
            side: Self::SIDE,
            values: drawn.face.iter().map(inside).collect(),
        }
        .blur(sigma)
    }
}
