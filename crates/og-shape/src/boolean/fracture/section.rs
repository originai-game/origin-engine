//! Retriangulate the union of the clipped triangles, including holes.
use super::*;
use glam::DVec2;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

type SectionMesh = (Vec<(DVec3, f64)>, Vec<[usize; 3]>);

/// A roughly uniform mesh of the contact, with the distance to the rim
/// at every sample. The original overlap triangles are not constraints.
pub fn resample(b: &Bond, spacing: f64) -> Option<SectionMesh> {
    let n = b.normal;
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let project = |p: DVec3| DVec2::new(u.dot(p - b.centroid), v.dot(p - b.centroid));
    let mut xy = Vec::new();
    let mut points = Vec::new();
    let mut edges = BTreeMap::new();
    let mut ids = BTreeMap::new();
    let eps = b.area.sqrt() * 1e-7;
    for t in &b.section {
        let tri = t.map(|p| {
            let q = project(p);
            let key = (q / eps).round().as_i64vec2().to_array();
            *ids.entry(key).or_insert_with(|| {
                xy.push(q);
                points.push(p);
                xy.len() - 1
            })
        });
        if tri[0] == tri[1] || tri[1] == tri[2] || tri[2] == tri[0] {
            continue;
        }
        for i in 0..3 {
            let (a, c) = (tri[i], tri[(i + 1) % 3]);
            *edges.entry((a.min(c), a.max(c))).or_insert(0) += 1;
        }
    }
    let rim: Vec<_> = edges
        .into_iter()
        .filter_map(|(e, k)| (k == 1).then_some(e))
        .collect();
    if rim.is_empty() {
        return None;
    }
    let inside = |q: DVec2| {
        rim.iter().fold(false, |odd, &(i, j)| {
            let (a, c) = (xy[i], xy[j]);
            odd ^ ((a.y > q.y) != (c.y > q.y)
                && q.x < a.x + (q.y - a.y) * (c.x - a.x) / (c.y - a.y))
        })
    };
    let mut mesh = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut sites = Vec::new();
    let lo = xy.iter().copied().fold(DVec2::INFINITY, DVec2::min);
    let hi = xy.iter().copied().fold(DVec2::NEG_INFINITY, DVec2::max);
    let step = spacing.max((hi - lo).max_element() / 40.);
    for &(i, j) in &rim {
        let count = (xy[i].distance(xy[j]) / step).ceil() as usize;
        let mut last = None;
        for k in 0..=count {
            let p = if k == count {
                points[j]
            } else {
                points[i].lerp(points[j], k as f64 / count as f64)
            };
            let q = project(p);
            let h = mesh.insert(Point2::new(q.x, q.y)).ok()?;
            if h.index() == sites.len() {
                sites.push((p, 0.));
            }
            if let Some(a) = last
                && a != h
                && mesh.try_add_constraint(a, h).is_empty()
            {
                return None;
            }
            last = Some(h);
        }
    }
    // A jittered triangular lattice avoids long rows of parallel facets.
    let mut state = 17u32;
    let mut jitter = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (f64::from(state) / f64::from(u32::MAX) - 0.5) * 0.52
    };
    for j in 0..=((hi.y - lo.y) / (step * 0.866)).ceil() as usize {
        for i in 0..=((hi.x - lo.x) / step).ceil() as usize {
            let q = lo
                + step
                    * DVec2::new(
                        i as f64 + (j % 2) as f64 * 0.5 + jitter(),
                        j as f64 * 0.866 + jitter(),
                    );
            if !inside(q) {
                continue;
            }
            let distance = rim
                .iter()
                .map(|&(i, j)| {
                    let edge = xy[j] - xy[i];
                    let t = ((q - xy[i]).dot(edge) / edge.length_squared()).clamp(0., 1.);
                    q.distance_squared(xy[i] + edge * t)
                })
                .fold(f64::INFINITY, f64::min)
                .sqrt();
            if distance < step * 0.48 {
                continue;
            }
            let h = mesh.insert(Point2::new(q.x, q.y)).ok()?;
            if h.index() == sites.len() {
                sites.push((b.centroid + u * q.x + v * q.y, distance));
            }
        }
    }
    let mut triangles = Vec::new();
    let mut area = 0.;
    for face in mesh.inner_faces() {
        let t = face.vertices().map(|p| p.index());
        let [a, c, d] = t.map(|i| project(sites[i].0));
        if inside((a + c + d) / 3.) {
            area += (c - a).perp_dot(d - a).abs() * 0.5;
            triangles.push(t);
        }
    }
    ((area - b.area).abs() <= b.area * 1e-5).then_some((sites, triangles))
}
