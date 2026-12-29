//! A crown in a style's round shapes ([`og_core::form::Form`]): its leaves gathered
//! into a few clusters, each a full round lobe with a ragged fringe of large
//! leaves; a conifer's in skirts, one over another. The lobes stand where
//! the limbs the plant grew put its leaves, so a leaning, broken or open
//! crown keeps its own outline.
//!
//! A lobe is lit as part of the crown: its normals turn from its own towards
//! the crown's dome, and its colour falls off towards the crown's foot. The
//! leaves of the fringe take the normal of the lobe they stand on, so light
//! falls across a lobe and its fringe as one form.

use super::desc::{CrownShape, Growth, Plant};
use super::grow::{Skeleton, Sway};
use super::leaves::Span;
use super::masses::clusters;
use super::{LeafKind, PlantMesh, wind_of};
use crate::generators::icosahedron;

use glam::DVec3;
use og_core::Rng;
use og_core::math::double;
use std::collections::BTreeMap;

/// How finely a level draws the lobes.
#[derive(Clone, Copy)]
pub(super) struct Finish {
    /// At most this many lobes.
    pub lobes: usize,
    /// The icosahedron's subdivision ([`icosahedron`]).
    pub detail: u32,
    /// Leaves in the whole crown's fringe.
    pub fringe: usize,
}

struct Lobe {
    centre: DVec3,
    radii: DVec3,
    color: [f64; 3],
    sway: Sway,
}

impl Lobe {
    /// How far out `p` lies: 1 on its surface.
    fn depth(&self, p: DVec3) -> f64 {
        ((p - self.centre) / self.radii).length()
    }
}

pub(super) fn lobes(p: &Plant, sk: &Skeleton, spans: &[Span], finish: Finish) -> PlantMesh {
    let mut out = PlantMesh {
        leaf_kind: LeafKind::Masses,
        leaf_count: sk.leaves.len(),
        ..PlantMesh::default()
    };
    if sk.leaves.is_empty() {
        return out;
    }
    let cone = p.growth == Growth::Evergreen
        && p.crown.shape.is_none_or(|s| s == CrownShape::Cone)
        && sk.envelope.is_some();
    if cone {
        skirts(p, sk, spans, finish, &mut out);
        return out;
    }
    let anchors: Vec<DVec3> = sk.leaves.iter().map(|l| l.origin).collect();
    let (seeds, owner) = clusters(&anchors, finish.lobes);
    let mut made = Vec::new();
    for k in 0..seeds.len() {
        let mine: Vec<usize> = (0..anchors.len()).filter(|&i| owner[i] == k).collect();
        // A stray twig is no lobe of its own.
        if mine.len() * seeds.len() * 6 < anchors.len() {
            continue;
        }
        let n = mine.len() as f64;
        let centre = mine.iter().map(|&i| anchors[i]).sum::<DVec3>() / n;
        let spread = mine
            .iter()
            .map(|&i| (anchors[i] - centre) * (anchors[i] - centre))
            .sum::<DVec3>()
            / n;
        let own = DVec3::new(spread.x.sqrt(), spread.y.sqrt(), spread.z.sqrt()) * 1.75;
        let even = (own.x + own.y + own.z) / 3.0;
        let round = 0.4 + 0.5 * p.form.roundness;
        // Round lobes run into each other: no sky between them.
        let swell = p.form.push(1.0, 1.15) * (1.0 + 0.28 * p.form.roundness);
        let radii = own.lerp(DVec3::splat(even), round).max(DVec3::splat(0.05)) * swell;
        let color = mine.iter().fold([0.0f64; 3], |c, &i| {
            std::array::from_fn(|a| c[a] + f64::from(spans[i].color[a]) / n)
        });
        made.push(Lobe {
            centre,
            radii,
            color,
            sway: sk.leaves[mine[0]].sway,
        });
    }
    let (lo, hi) = extent(&made);
    let heart = DVec3::new(
        0.5 * (lo.x + hi.x),
        lo.y + 0.35 * (hi.y - lo.y),
        0.5 * (lo.z + hi.z),
    );
    let light = |at: DVec3, normal: DVec3| {
        let up = ((at.y - lo.y) / (hi.y - lo.y).max(1e-6)).clamp(0.0, 1.0);
        0.62 + 0.38 * up + 0.12 * normal.y
    };
    let ball = icosahedron(1.0, finish.detail);
    for (k, lobe) in made.iter().enumerate() {
        let first = out.leaves.positions.len() as u32;
        let mut welded = BTreeMap::new();
        let mut index = Vec::new();
        let mut inside = Vec::new();
        for q in &ball.positions {
            let key = q.map(|v| (f64::from(v) * 4096.0).round() as i32);
            let next = welded.len() as u32;
            index.push(*welded.entry(key).or_insert_with(|| {
                let d = DVec3::from(q.map(f64::from)).normalize();
                let at = lobe.centre + d * lobe.radii * swells(p.seed, k, d, p.form.roundness);
                inside.push(
                    made.iter()
                        .enumerate()
                        .any(|(j, other)| j != k && other.depth(at) < 0.8),
                );
                let own = (d / lobe.radii).normalize();
                let normal = (own * 0.65 + (at - heart).normalize_or(DVec3::Y) * 0.35).normalize();
                push(
                    &mut out,
                    at,
                    normal,
                    lobe.color.map(|c| c * light(at, normal)),
                );
                out.leaf_wind.push(wind_of(lobe.sway, at, 0.12));
                next
            }));
        }
        for t in index.as_chunks::<3>().0 {
            // What another lobe hides is never drawn.
            if t.iter().all(|&v| inside[v as usize]) {
                continue;
            }
            out.leaves.indices.extend(t.map(|v| first + v));
        }
    }
    let total: f64 = made
        .iter()
        .map(|l| l.radii.element_product().powf(2.0 / 3.0))
        .sum();
    let mut rng = Rng::new(p.seed ^ 0x51c6_4e2d);
    for (k, lobe) in made.iter().enumerate() {
        let share = lobe.radii.element_product().powf(2.0 / 3.0) / total;
        let count = (finish.fringe as f64 * share).round() as usize;
        // As many as cover the lobe between them, about one deep.
        let size =
            (9.0 * lobe.radii.element_product().powf(2.0 / 3.0) / count.max(1) as f64).sqrt();
        for i in 0..count {
            // An even spread over the ball, turned by the lobe.
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / count as f64;
            let ring = (1.0 - y * y).max(0.0).sqrt();
            let (s, c) = double::sin_cos(i as f64 * 2.399_963_229_728_653 + k as f64);
            let d = DVec3::new(c * ring, y, s * ring);
            let at = lobe.centre + d * lobe.radii * (0.9 * swells(p.seed, k, d, p.form.roundness));
            if made
                .iter()
                .enumerate()
                .any(|(j, o)| j != k && o.depth(at) < 1.0)
            {
                continue;
            }
            let own = (d / lobe.radii).normalize();
            let normal = (own * 0.65 + (at - heart).normalize_or(DVec3::Y) * 0.35).normalize();
            let tint = light(at, normal) * (0.95 + 0.14 * rng.next_f64());
            let color = lobe.color.map(|c| c * tint);
            leaf(
                &mut out,
                at,
                own,
                normal,
                size * (0.7 + 0.6 * rng.next_f64()),
                color,
                lobe.sway,
                &mut rng,
            );
        }
    }
    out
}

/// A lobe's surface in the direction `d` as a share of its radii: a few
/// broad swells, less of them the rounder the style.
fn swells(seed: u32, lobe: usize, d: DVec3, roundness: f64) -> f64 {
    let at = d * 2.6 + DVec3::splat(lobe as f64 * 7.3);
    let n = og_core::noise::perlin3(seed ^ 0x3c1f, at.x as f32, at.y as f32, at.z as f32);
    1.0 + (0.5 - 0.16 * roundness) * f64::from(n)
}

fn extent(lobes: &[Lobe]) -> (DVec3, DVec3) {
    lobes.iter().fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(lo, hi), l| (lo.min(l.centre - l.radii), hi.max(l.centre + l.radii)),
    )
}

fn push(out: &mut PlantMesh, at: DVec3, normal: DVec3, color: [f64; 3]) {
    let m = &mut out.leaves;
    m.positions.push(at.as_vec3().to_array());
    m.normals.push(normal.as_vec3().to_array());
    m.uvs.push([0.0, 0.0]);
    m.colors
        .push([color[0] as f32, color[1] as f32, color[2] as f32, 1.0]);
}

/// One leaf of the fringe: a broad diamond that leans out of the lobe.
#[allow(clippy::too_many_arguments)]
fn leaf(
    out: &mut PlantMesh,
    foot: DVec3,
    outward: DVec3,
    normal: DVec3,
    size: f64,
    color: [f64; 3],
    sway: Sway,
    rng: &mut Rng,
) {
    let side = outward.any_orthonormal_vector();
    let (s, c) = double::sin_cos(rng.next_f64() * core::f64::consts::TAU);
    let across = side * c + outward.cross(side) * s;
    let along = (outward * 0.45 + across.cross(outward) * 0.9).normalize();
    let first = out.leaves.positions.len() as u32;
    for (u, v, flutter) in [
        (0.0, 0.0, 0.1),
        (0.36, 0.45, 0.3),
        (0.0, 1.0, 0.5),
        (-0.36, 0.45, 0.3),
    ] {
        push(out, foot + (across * u + along * v) * size, normal, color);
        out.leaf_wind.push(wind_of(sway, foot, flutter));
    }
    out.leaves
        .indices
        // Its face to the outside, or it is lit as its own back.
        .extend([0, 2, 1, 0, 3, 2].map(|v| first + v));
}

/// A conifer: skirts one over another, each a cone with a scalloped hem
/// that hangs below its shoulder, narrower towards the top.
fn skirts(p: &Plant, sk: &Skeleton, spans: &[Span], finish: Finish, out: &mut PlantMesh) {
    let env = sk.envelope.as_ref().expect("a cone has an envelope");
    let [lo, hi] = env.bounds();
    let n = spans.len() as f64;
    let color: [f64; 3] =
        std::array::from_fn(|a| spans.iter().map(|s| f64::from(s.color[a])).sum::<f64>() / n);
    let tiers = finish.lobes.div_ceil(2).clamp(3, 7);
    let sides = 10 + 5 * finish.detail as usize;
    let height = hi.y - lo.y;
    let wide = 0.5 * (hi.x - lo.x).max(hi.z - lo.z) * p.form.push(1.0, 1.18);
    let sway = sk.leaves[0].sway;
    let mut rng = Rng::new(p.seed ^ 0x7a91_33b5);
    for t in 0..tiers {
        let from = t as f64 / tiers as f64;
        let foot = lo.y + height * from * 0.94;
        let top = lo.y + height * ((from + 1.75 / tiers as f64) * 0.94).min(1.0);
        let radius = wide * (1.0 - from).powf(0.85) * (0.94 + 0.12 * rng.next_f64());
        let drop = (top - foot) * (0.1 + 0.12 * p.form.roundness);
        let turn = rng.next_f64() * core::f64::consts::TAU;
        let first = out.leaves.positions.len() as u32;
        // Rings from the hem's underside up to the tip.
        let rings = [
            (0.55, 0.12, -0.6),
            (1.0, 0.0, 0.05),
            (0.72, 0.34, 0.45),
            (0.36, 0.7, 0.45),
            (0.0, 1.0, 0.8),
        ];
        for (r, up, lift) in rings {
            for s in 0..sides {
                let a = turn + s as f64 / sides as f64 * core::f64::consts::TAU;
                let (sin, cos) = double::sin_cos(a);
                let d = DVec3::new(cos, 0.0, sin);
                let hem = if r == 1.0 {
                    if s % 2 == 0 { 1.0 } else { 0.0 }
                } else {
                    0.5
                };
                let reach = radius * r * (0.9 + 0.16 * hem);
                let y = foot + (top - foot) * up - if r == 1.0 { drop * hem } else { 0.0 };
                let at = stem_at(sk, y) + d * reach;
                let normal = (d * (1.0 - 0.4 * lift) + DVec3::Y * lift).normalize();
                let shade = (0.66 + 0.34 * (y - lo.y) / height) * (0.72 + 0.34 * r + 0.1 * lift);
                push(out, at, normal, color.map(|c| c * shade));
                out.leaf_wind
                    .push(wind_of(sway, at, (0.1 + 0.15 * r) as f32));
            }
        }
        let sides = sides as u32;
        for ring in 0..rings.len() as u32 - 1 {
            for s in 0..sides {
                let (a, b) = (
                    first + ring * sides + s,
                    first + ring * sides + (s + 1) % sides,
                );
                let (c, d) = (a + sides, b + sides);
                out.leaves.indices.extend([a, c, b]);
                if ring + 2 < rings.len() as u32 {
                    out.leaves.indices.extend([b, c, d]);
                }
            }
        }
    }
}

/// Where the stem stands at the height `y`; past its ends, over them.
fn stem_at(sk: &Skeleton, y: f64) -> DVec3 {
    let along = &sk.limbs[0].sections;
    let next = along
        .partition_point(|s| s.origin.y < y)
        .clamp(1, along.len() - 1);
    let (a, b) = (along[next - 1].origin, along[next].origin);
    let t = ((y - a.y) / (b.y - a.y).max(1e-6)).clamp(0.0, 1.0);
    a.lerp(b, t).with_y(y)
}

/// How many lobes a crown of `leaves` leaves takes at a style's simplicity.
pub(super) fn count(p: &Plant, leaves: usize) -> usize {
    let many = (leaves / 160).clamp(4, 22) as u32;
    p.form.count(many, 4) as usize
}
