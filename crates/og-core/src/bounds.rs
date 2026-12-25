//! [`Region`]: a box, an ellipse or a polygon with a height range, and the
//! nearest point of its edge, the one copy. og.WorldBounds is one, and a
//! terrain's edge stage lays the ground's end along another.

use crate::glam::{DVec2, DVec3, Vec3};

/// The outline over the plane's axes; every other axis is a slab.
#[derive(Clone, Debug, PartialEq)]
enum Outline {
    None,
    Ellipse,
    Polygon(Vec<DVec2>),
}

/// A box, an ellipse or a polygon with a height range.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    lo: DVec3,
    hi: DVec3,
    outline: Outline,
    /// The axes the outline lies along.
    axes: Vec<usize>,
}

/// A region's outline, as [`Region::new`] takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Box,
    Ellipse,
    Polygon,
}

/// The edge nearest a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// How far inside it the point is; negative outside.
    pub distance: f64,
    pub point: DVec3,
    /// Unit, inward.
    pub normal: DVec3,
    /// The slab's axis, or `None` for the outline.
    axis: Option<usize>,
}

impl Region {
    /// `axes` are the plane's; `corners` are pairs along its first two axes
    /// from the middle of `min` and `max`.
    pub fn new(min: Vec3, max: Vec3, form: Form, axes: &[usize], corners: &[f32]) -> Region {
        let (a, b) = (min.as_dvec3(), max.as_dvec3());
        let (lo, hi) = (a.min(b), a.max(b));
        let middle = (lo + hi) * 0.5;
        let two = if axes.len() == 2 { axes } else { &[0, 2] };
        let (outline, axes) = match form {
            Form::Ellipse => (Outline::Ellipse, axes.to_vec()),
            Form::Polygon if corners.len() >= 6 => {
                let points = corners.as_chunks::<2>().0.iter().map(|c| {
                    DVec2::new(
                        middle[two[0]] + f64::from(c[0]),
                        middle[two[1]] + f64::from(c[1]),
                    )
                });
                (Outline::Polygon(points.collect()), two.to_vec())
            }
            _ => (Outline::None, Vec::new()),
        };
        Region {
            lo,
            hi,
            outline,
            axes,
        }
    }

    /// The height of its floor.
    pub fn lowest(&self) -> f64 {
        self.lo.y
    }

    fn flat(&self, p: DVec3) -> DVec2 {
        DVec2::new(p[self.axes[0]], p[self.axes[1]])
    }

    /// `p` with the plane's two axes at `q`.
    fn lift(&self, mut p: DVec3, q: DVec2) -> DVec3 {
        p[self.axes[0]] = q.x;
        p[self.axes[1]] = q.y;
        p
    }

    /// The nearest edge, or outside the one passed farthest.
    pub fn edge(&self, p: DVec3) -> Edge {
        let outline = match &self.outline {
            Outline::None => None,
            Outline::Ellipse => Some(self.ellipse(p)),
            Outline::Polygon(points) => Some(self.polygon(points, p)),
        };
        let slabs = self.slabs(p);
        let nearer = |a: Edge, b: Edge| if b.distance < a.distance { b } else { a };
        let best = match (outline, slabs) {
            (Some(a), Some(b)) => Some(nearer(a, b)),
            (a, b) => a.or(b),
        };
        best.expect("a region has slabs or an ellipsoid")
    }

    /// The nearest edge along the axes the outline does not lie along.
    fn slabs(&self, p: DVec3) -> Option<Edge> {
        let mut best: Option<Edge> = None;
        for axis in (0..3).filter(|a| !self.axes.contains(a)) {
            for (at, sign) in [(self.lo[axis], 1.0), (self.hi[axis], -1.0)] {
                let distance = (p[axis] - at) * sign;
                if best.is_none_or(|b| distance < b.distance) {
                    let (mut point, mut normal) = (p, DVec3::ZERO);
                    point[axis] = at;
                    normal[axis] = sign;
                    best = Some(Edge {
                        distance,
                        point,
                        normal,
                        axis: Some(axis),
                    });
                }
            }
        }
        best
    }

    /// [`Self::edge`]'s distance where it lies in `0..most`; elsewhere any
    /// value on the same side of that range, without the nearest point.
    pub fn inside(&self, p: DVec3, most: f64) -> f64 {
        if self.outline == Outline::Ellipse {
            let (mut out, mut least) = (0.0, f64::MAX);
            for &a in &self.axes {
                let half = ((self.hi[a] - self.lo[a]) * 0.5).max(1e-3);
                let v = (p[a] - (self.lo[a] + self.hi[a]) * 0.5) / half;
                out += v * v;
                least = least.min(half);
            }
            // No nearer than along the shortest axis.
            let near = (1.0 - out.sqrt()) * least;
            let slabs = self.slabs(p).map_or(f64::MAX, |e| e.distance);
            if near <= 0.0 || near.min(slabs) >= most {
                return near.min(slabs);
            }
        }
        self.edge(p).distance
    }

    /// The nearest point of the ellipse (Eberly, "Distance from a Point to
    /// an Ellipse"): the root of a decreasing function, bisected in f64.
    fn ellipse(&self, p: DVec3) -> Edge {
        let n = self.axes.len();
        let (mut half, mut at, mut sign) = ([1.0f64; 3], [0.0f64; 3], [1.0f64; 3]);
        for (k, &a) in self.axes.iter().enumerate() {
            half[k] = ((self.hi[a] - self.lo[a]) * 0.5).max(1e-3);
            let d = p[a] - (self.lo[a] + self.hi[a]) * 0.5;
            sign[k] = if d < 0.0 { -1.0 } else { 1.0 };
            // Off the axes, where the nearest point is one of two.
            at[k] = d.abs().max(half[k] * 1e-9);
        }
        let least = half[..n].iter().copied().fold(f64::MAX, f64::min);
        let (mut ratio, mut z) = ([0.0f64; 3], [0.0f64; 3]);
        for k in 0..n {
            ratio[k] = (half[k] / least) * (half[k] / least);
            z[k] = at[k] / half[k];
        }
        let sum = |s: f64| -> f64 {
            (0..n)
                .map(|k| {
                    let v = ratio[k] * z[k] / (s + ratio[k]);
                    v * v
                })
                .sum::<f64>()
                - 1.0
        };
        let inside = (0..n).map(|k| z[k] * z[k]).sum::<f64>() <= 1.0;
        // Each term alone is at most 1 at the root.
        let mut low = (0..n)
            .map(|k| ratio[k] * (z[k] - 1.0))
            .fold(f64::MIN, f64::max);
        let mut high = if inside {
            0.0
        } else {
            (0..n)
                .map(|k| (ratio[k] * z[k]) * (ratio[k] * z[k]))
                .sum::<f64>()
                .sqrt()
        };
        for _ in 0..200 {
            let mid = (low + high) * 0.5;
            if mid <= low || mid >= high {
                break;
            }
            if sum(mid) > 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        let s = (low + high) * 0.5;
        let (mut point, mut normal, mut away) = (p, DVec3::ZERO, 0.0f64);
        for (k, &a) in self.axes.iter().enumerate() {
            let on = ratio[k] * at[k] / (s + ratio[k]);
            away += (on - at[k]) * (on - at[k]);
            point[a] = (self.lo[a] + self.hi[a]) * 0.5 + sign[k] * on;
            normal[a] = -sign[k] * on / (half[k] * half[k]);
        }
        Edge {
            distance: if inside { away.sqrt() } else { -away.sqrt() },
            point,
            normal: normal.normalize(),
            axis: None,
        }
    }

    fn polygon(&self, points: &[DVec2], p: DVec3) -> Edge {
        let q = self.flat(p);
        let (mut inside, mut area) = (false, 0.0);
        let (mut near, mut least, mut along) = (points[0], f64::MAX, DVec2::X);
        for (a, b) in sides(points) {
            area += a.perp_dot(b);
            if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
            let d = b - a;
            let long = d.length_squared();
            if long <= 0.0 {
                continue;
            }
            let on = a + d * ((q - a).dot(d) / long).clamp(0.0, 1.0);
            if on.distance_squared(q) < least {
                (near, least, along) = (on, on.distance_squared(q), d);
            }
        }
        let away = least.sqrt();
        let out = if inside { q - near } else { near - q };
        // On the edge itself: its own inward side.
        let inward = if away > 1e-9 {
            out / away
        } else {
            along.perp().normalize() * if area < 0.0 { -1.0 } else { 1.0 }
        };
        Edge {
            distance: if inside { away } else { -away },
            point: self.lift(p, near),
            normal: self.lift(DVec3::ZERO, inward),
            axis: None,
        }
    }

    /// `p` brought at least `radius` inside, and the inward normals of the
    /// edges it was brought in from.
    pub fn hold(&self, mut p: DVec3, radius: f64) -> (DVec3, Vec<DVec3>) {
        let mut normals = Vec::new();
        for _ in 0..8 {
            let e = self.edge(p);
            if e.distance >= radius - 1e-9 {
                break;
            }
            p = e.point + e.normal * radius;
            normals.push(e.normal);
        }
        (p, normals)
    }

    /// Where the way from `a` to `b` first leaves a polygon and the inward
    /// normal there. Only a concave outline is left between two points of
    /// it: the other shapes answer `None`.
    pub fn leaves(&self, a: DVec3, b: DVec3) -> Option<(DVec3, DVec3)> {
        let Outline::Polygon(points) = &self.outline else {
            return None;
        };
        let (from, way) = (self.flat(a), self.flat(b) - self.flat(a));
        let (t, side) = sides(points)
            .filter_map(|(c, d)| {
                let side = d - c;
                let across = way.perp_dot(side);
                let t = (c - from).perp_dot(side) / across;
                let u = (c - from).perp_dot(way) / across;
                (across != 0.0 && t > 0.0 && t <= 1.0 && (0.0..=1.0).contains(&u))
                    .then_some((t, side))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))?;
        let n = side.perp().normalize();
        let inward = if n.dot(way) > 0.0 { -n } else { n };
        Some((a + (b - a) * t, self.lift(DVec3::ZERO, inward)))
    }

    /// `p`, past an edge, brought in from the opposite one, `radius` inside.
    pub fn across(&self, mut p: DVec3, radius: f64) -> DVec3 {
        for _ in 0..4 {
            let e = self.edge(p);
            if e.distance >= radius {
                break;
            }
            match e.axis {
                Some(a) => {
                    let (lo, hi) = (self.lo[a] + radius, self.hi[a] - radius);
                    if lo > hi {
                        p[a] = (lo + hi) * 0.5;
                        break;
                    }
                    p[a] = (p[a] + (hi - lo) * e.normal[a]).clamp(lo, hi);
                }
                None => p = self.through(p),
            }
        }
        self.hold(p, radius).0
    }

    /// The outline's point opposite `p` through its middle.
    fn through(&self, p: DVec3) -> DVec3 {
        let middle = (self.lo + self.hi) * 0.5;
        let mut way = DVec3::ZERO;
        for &a in &self.axes {
            way[a] = middle[a] - p[a];
        }
        let far = match &self.outline {
            Outline::Ellipse => {
                let long = (self.axes.iter())
                    .map(|&a| {
                        let v = way[a] / ((self.hi[a] - self.lo[a]) * 0.5).max(1e-3);
                        v * v
                    })
                    .sum::<f64>()
                    .sqrt();
                1.0 / long.max(1e-9)
            }
            Outline::Polygon(points) => {
                let (from, way) = (self.flat(middle), self.flat(way));
                sides(points)
                    .filter_map(|(c, d)| {
                        let side = d - c;
                        let across = way.perp_dot(side);
                        let t = (c - from).perp_dot(side) / across;
                        let u = (c - from).perp_dot(way) / across;
                        (across != 0.0 && t > 0.0 && (0.0..=1.0).contains(&u)).then_some(t)
                    })
                    .min_by(f64::total_cmp)
                    .unwrap_or(0.0)
            }
            Outline::None => 0.0,
        };
        let mut out = p;
        for &a in &self.axes {
            out[a] = middle[a] + way[a] * far;
        }
        out
    }
}

/// A closed polygon's sides.
fn sides(points: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    (0..points.len()).map(|i| (points[i], points[(i + 1) % points.len()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_edge_of_an_ellipse_is_nearest_and_on_it() {
        let r = Region::new(
            Vec3::new(-20.0, -5.0, -10.0),
            Vec3::new(40.0, 50.0, 10.0),
            Form::Ellipse,
            &[0, 2],
            &[],
        );
        let on = |a: f64| {
            let (s, c) = crate::math::double::sin_cos(a);
            DVec3::new(10.0 + 30.0 * c, 0.0, 10.0 * s)
        };
        for p in [
            [10.0, 0.0],
            [35.0, 1.0],
            [12.0, 9.0],
            [70.0, -3.0],
            [-9.0, 40.0],
        ] {
            let p = DVec3::new(p[0], 0.0, p[1]);
            let e = r.edge(p);
            let brute = (0..200_000)
                .map(|i| on(f64::from(i) * std::f64::consts::TAU / 200_000.0).distance(p))
                .fold(f64::MAX, f64::min);
            // The floor is 5 m under the middle of the ellipse.
            let want = brute.min(if e.axis.is_some() { 5.0 } else { f64::MAX });
            assert!((e.distance.abs() - want).abs() < 1e-3, "{p}: {e:?} {want}");
            let (x, z) = ((p.x - 10.0) / 30.0, p.z / 10.0);
            assert_eq!(e.distance > 0.0, x * x + z * z < 1.0, "{p}");
            assert!(r.edge(e.point + e.normal * 0.1).distance > 0.0);
            let quick = r.inside(p, 3.0);
            if (0.0..3.0).contains(&e.distance) {
                assert_eq!(quick, e.distance);
            } else {
                assert!((quick <= 0.0) == (e.distance <= 0.0) && !(0.1..3.0).contains(&quick));
            }
        }
    }
}
