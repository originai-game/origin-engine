//! Eyebrows: hairs that stand on the skin along the strokes its paint is
//! shaded for, and follow it through every expression.
use super::lashes::{Strands, strand};
use super::parts::{Expression, Part};
use super::skin::{Skin, strokes};
use crate::generators::finish;
use glam::{DVec2, DVec3};

/// A hair's radius at the root, and how far off the skin it comes, in metres.
const THICK: f64 = 0.00005;
const LIFT: f64 = 0.0008;

/// Where a point of the uv layout lies on a mesh: a face's corners and their shares.
type Spot = ([usize; 3], [f64; 3]);

/// The brows of a person whose skin is `on`, painted as `s`; none without
/// brows, or on a skin that has none of the strokes' places.
pub fn brows(on: &Part, s: &Skin) -> Option<Part> {
    let uv: Vec<DVec2> = on
        .mesh
        .uvs
        .iter()
        .map(|u| DVec2::new(u[0].into(), u[1].into()))
        .collect();
    let strokes = strokes(s);
    let (low, high) = strokes
        .iter()
        .flatten()
        .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(low, high), p| {
            (low.min(*p), high.max(*p))
        });
    let faces: Vec<[usize; 3]> = on
        .mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| i as usize))
        .filter(|t| {
            let [a, b, c] = t.map(|i| uv[i]);
            a.min(b).min(c).cmple(high).all() && a.max(b).max(c).cmpge(low).all()
        })
        .collect();
    let spot = |p: DVec2| -> Option<Spot> {
        faces.iter().find_map(|t| {
            let [a, b, c] = t.map(|i| uv[i] - p);
            let (u, v, w) = (b.perp_dot(c), c.perp_dot(a), a.perp_dot(b));
            let all = u + v + w;
            let shares = [u, v, w].map(|x| x / all);
            (all != 0.0 && shares.iter().all(|x| *x >= -1e-9)).then_some((*t, shares))
        })
    };
    // Every other point: a hair this short bends in three.
    let hairs: Vec<Vec<Spot>> = strokes
        .iter()
        .filter_map(|h| h.iter().step_by(2).map(|p| spot(*p)).collect())
        .collect();
    let root = hairs.first()?.first()?.0[0];
    let grow = |by: Option<&Expression>| -> Strands {
        let mut out = Strands::default();
        let at = |own: &[[f32; 3]], more: Option<&[[f32; 3]]>, (t, shares): &Spot| -> DVec3 {
            t.iter()
                .zip(shares)
                .map(|(&i, w)| {
                    let add = more.map_or(DVec3::ZERO, |m| DVec3::from(m[i].map(f64::from)));
                    (DVec3::from(own[i].map(f64::from)) + add) * *w
                })
                .sum()
        };
        for (h, hair) in hairs.iter().enumerate() {
            let last = hair.len().saturating_sub(1).max(1) as f64;
            // Neighbours cross over and under each other.
            let lift = LIFT * (0.6 + 0.8 * ((h * 7 % 11) as f64 / 10.0));
            let points: Vec<DVec3> = hair
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    let away = 1.0 - k as f64 / last;
                    let n = at(&on.mesh.normals, by.map(|b| &b.normals[..]), s);
                    at(&on.mesh.positions, by.map(|b| &b.positions[..]), s)
                        + n.normalize_or_zero() * (lift * (1.0 - away * away) - THICK)
                })
                .collect();
            let way: Vec<(DVec3, DVec3)> = (0..points.len())
                .map(|k| {
                    let (a, b) = (k.saturating_sub(1), (k + 1).min(points.len() - 1));
                    (points[k], (points[b] - points[a]).normalize_or_zero())
                })
                .collect();
            strand(&mut out, &way, THICK);
        }
        out
    };
    let (positions, normals, uvs, faces) = grow(None);
    let less = |a: &[DVec3], b: &[DVec3]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| (*a - *b).as_vec3().to_array())
            .collect()
    };
    let expressions = on
        .expressions
        .iter()
        .map(|e| {
            let (p, n, ..) = grow(Some(e));
            Expression {
                positions: less(&p, &positions),
                normals: less(&n, &normals),
            }
        })
        .collect();
    Some(Part {
        name: "brows",
        joints: vec![on.joints[root]; positions.len()],
        weights: vec![on.weights[root]; positions.len()],
        mesh: finish(&positions, &normals, &uvs, faces.into_flattened()),
        expressions,
    })
}
