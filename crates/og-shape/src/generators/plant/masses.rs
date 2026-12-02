//! A crown as solid masses, for a faceted look: its leaves gathered into a
//! few clusters (k-means from farthest-point seeds, all in a fixed order),
//! each drawn as the convex hull of a few of its leaves' outermost points,
//! drawn in towards its centre so the hull hugs the leaves instead of
//! their tips, one flat colour a face: the volume of the crown with none
//! of its leaves.

use super::crown::Envelope;
use super::grow::Skeleton;
use super::leaves::Span;
use super::wood::shade_at;
use super::{LeafKind, PlantMesh, wind_of};
use crate::generators::Mesh;
use crate::generators::hull::convex_hull;

use glam::DVec3;

/// The farthest-point subset of `points` of at most `k`, from the first.
fn farthest(points: &[DVec3], k: usize) -> Vec<DVec3> {
    if points.len() <= k {
        return points.to_vec();
    }
    let mut picked = vec![points[0]];
    let mut near: Vec<f64> = points
        .iter()
        .map(|p| p.distance_squared(points[0]))
        .collect();
    while picked.len() < k {
        let (i, _) = near
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0)))
            .expect("points");
        let p = points[i];
        picked.push(p);
        for (d, q) in near.iter_mut().zip(points) {
            *d = d.min(q.distance_squared(p));
        }
    }
    picked
}

/// The crown's leaves as `count` masses of at most `corners` hull points
/// each.
pub(super) fn masses(
    sk: &Skeleton,
    spans: &[Span],
    mesh: &Mesh,
    count: usize,
    corners: usize,
) -> PlantMesh {
    let mut out = PlantMesh {
        leaf_kind: LeafKind::Masses,
        ..PlantMesh::default()
    };
    let anchors: Vec<DVec3> = sk.leaves.iter().map(|l| l.origin).collect();
    if anchors.is_empty() {
        return out;
    }
    let env = sk.envelope.as_ref();
    // Seeds: farthest points from the highest leaf, then a few rounds of
    // Lloyd's iteration.
    let top = (0..anchors.len())
        .max_by(|a, b| anchors[*a].y.total_cmp(&anchors[*b].y).then(b.cmp(a)))
        .expect("a leaf");
    let mut seeds = vec![anchors[top]];
    seeds.extend(farthest(&anchors, count.max(1)).into_iter().skip(1));
    let mut owner = vec![0usize; anchors.len()];
    for _ in 0..10 {
        for (o, a) in owner.iter_mut().zip(&anchors) {
            *o = (0..seeds.len())
                .min_by(|i, j| {
                    a.distance_squared(seeds[*i])
                        .total_cmp(&a.distance_squared(seeds[*j]))
                        .then(i.cmp(j))
                })
                .expect("a seed");
        }
        for (k, s) in seeds.iter_mut().enumerate() {
            let (sum, n) = anchors
                .iter()
                .zip(&owner)
                .filter(|(_, o)| **o == k)
                .fold((DVec3::ZERO, 0usize), |(s, n), (a, _)| (s + *a, n + 1));
            if n > 0 {
                *s = sum / n as f64;
            }
        }
    }
    for k in 0..seeds.len() {
        let mine: Vec<usize> = (0..anchors.len()).filter(|i| owner[*i] == k).collect();
        if mine.is_empty() {
            continue;
        }
        let points: Vec<DVec3> = mine
            .iter()
            .flat_map(|&i| spans[i].vertices.clone())
            .map(|v| DVec3::from(mesh.positions[v as usize].map(f64::from)))
            .collect();
        let centre = points.iter().sum::<DVec3>() / points.len() as f64;
        let hull_points: Vec<DVec3> = farthest(&points, corners)
            .into_iter()
            .map(|p| centre + (p - centre) * 0.85)
            .collect();
        let Ok(solid) = convex_hull(&hull_points) else {
            continue;
        };
        let color = mine.iter().fold([0.0f64; 3], |c, &i| {
            std::array::from_fn(|k| c[k] + f64::from(spans[i].color[k]))
        });
        let color = color.map(|c| c / mine.len() as f64);
        let leaf = &sk.leaves[mine[0]];
        let wind = wind_of(leaf.sway, centre, 0.0);
        face(
            &mut out,
            &solid.positions,
            &solid.triangles,
            color,
            wind,
            env,
        );
        out.leaf_count += mine.len();
    }
    out
}

/// A hull's triangles, flat: three corners of their own a face.
fn face(
    out: &mut PlantMesh,
    positions: &[DVec3],
    triangles: &[[u32; 3]],
    color: [f64; 3],
    wind: [f32; 8],
    env: Option<&Envelope>,
) {
    let m = &mut out.leaves;
    for t in triangles {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let n = (b - a).cross(c - a).normalize_or(DVec3::Y);
        let first = m.positions.len() as u32;
        for p in [a, b, c] {
            let s = shade_at(env, p);
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push([0.0, 0.0]);
            m.colors.push([
                (color[0] * s) as f32,
                (color[1] * s) as f32,
                (color[2] * s) as f32,
                1.0,
            ]);
            out.leaf_wind.push(wind);
        }
        m.indices.extend([first, first + 1, first + 2]);
    }
}
