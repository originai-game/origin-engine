//! A crown in a few round masses, for a style that draws only the shapes
//! that read from afar ([`og_core::form::Form`]'s simplicity past
//! [`super::desc::MASSED`]): its leaves gathered into clusters, each a full
//! lobe shingled with broad pointed leaves; a conifer's in skirts, one over
//! another, each hem cut into points. The lobes stand where the limbs the
//! plant grew put its leaves, so a leaning, broken or open crown keeps its
//! own outline.
//!
//! A leaf takes the one normal of the lobe under its foot. Flat tones so fall
//! in two or three patches over the crown, and both their edges and the
//! crown's outline are cut in leaves, while inside a patch no leaf shows. A
//! lobe's underside is darker of itself, so a crown in the shade is still
//! lobes, not one flat shape.

use super::desc::{CrownShape, Growth, Plant};
use super::grow::{Limb, Skeleton, Sway};
use super::leaves::Span;
use super::masses::clusters;
use super::{LeafKind, PlantMesh, wind_of};
use crate::generators::icosahedron;

use glam::DVec3;
use og_core::Rng;
use og_core::math::double;
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// How finely a level draws the lobes.
#[derive(Clone, Copy)]
pub(super) struct Finish {
    /// Cuts of an [`icosahedron`]'s edge for a lobe; a skirt's points follow it.
    detail: u32,
    /// Leaves to a lobe's surface, as many as would cover it once at 1.
    cover: f64,
    /// A leaf's length as a share of its lobe's mean radius.
    leaf: f64,
}

pub(super) const NEAR: Finish = Finish {
    detail: 3,
    cover: 0.8,
    leaf: 0.44,
};
pub(super) const FAR: Finish = Finish {
    detail: 1,
    cover: 0.6,
    leaf: 0.56,
};

pub(super) struct Lobe {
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

    fn mean(&self) -> f64 {
        double::cbrt(self.radii.element_product())
    }
}

/// Whether the crown stands in skirts.
fn tiered(p: &Plant) -> bool {
    p.growth == Growth::Evergreen && p.crown.shape.is_none_or(|s| s == CrownShape::Cone)
}

/// How dark a lobe's underside is.
const UNDER: f64 = 0.62;

/// The tone of a lobe's surface that faces `own`.
fn tone(color: [f64; 3], own: DVec3) -> [f64; 3] {
    color.map(|c| if own.y < -0.12 { c * UNDER } else { c })
}

/// The limbs drawn under the lobes `made`: the trunk and the boughs that carry
/// them, each to where the leaves close over it. One that starts among them is
/// left without sections, and none pokes out of a lobe again unless it crosses
/// the open to the next.
pub(super) fn limbs(p: &Plant, sk: &Skeleton, made: &[Lobe]) -> Vec<Limb> {
    let depth = |at: DVec3| made.iter().map(|l| l.depth(at)).fold(f64::MAX, f64::min);
    let mut out: Vec<Limb> = Vec::with_capacity(sk.limbs.len());
    for limb in &sk.limbs {
        let depths: Vec<f64> = limb.sections.iter().map(|s| depth(s.origin)).collect();
        // The first section well inside a lobe, past each stretch in the open.
        let mut end = None;
        let mut open = true;
        for (i, &d) in depths.iter().enumerate() {
            if open && d < 0.7 {
                (end, open) = (Some(i), false);
            }
            open |= d > 1.25;
        }
        let keep = match limb.parent {
            _ if tiered(p) => (limb.level == 0).then_some(depths.len()),
            None => Some(end.map_or(depths.len(), |i| (i + 1).max(2))),
            Some((on, thick)) => {
                let start = limb.sections[0].origin;
                let from = (0..sk.limbs[on].sections.len())
                    .min_by(|&a, &b| {
                        let far =
                            |i: usize| sk.limbs[on].sections[i].origin.distance_squared(start);
                        far(a).total_cmp(&far(b))
                    })
                    .expect("a section");
                // A twig on a stout stem would only be a thorn on it.
                let bough = limb.level == 1 && limb.base_radius > 0.35 * thick;
                let stands = bough && depths[0] > 0.9 && from < out[on].sections.len();
                end.filter(|_| stands).map(|i| (i + 1).max(2))
            }
        };
        let mut limb = limb.clone();
        limb.sections.truncate(keep.unwrap_or(0));
        out.push(limb);
    }
    out
}

/// The crown of `p` over `sk` in the lobes `made` ([`gathered`]), its leaves
/// as grown `spans`.
pub(super) fn lobes(
    p: &Plant,
    sk: &Skeleton,
    spans: &[Span],
    made: &[Lobe],
    finish: Finish,
) -> PlantMesh {
    let mut out = PlantMesh {
        leaf_kind: LeafKind::Masses,
        leaf_count: sk.leaves.len(),
        ..PlantMesh::default()
    };
    if sk.leaves.is_empty() {
        return out;
    }
    if tiered(p) {
        skirts(p, sk, spans, finish, &mut out);
        return out;
    }
    let (lo, hi) = made.iter().fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(lo, hi), l| (lo.min(l.centre - l.radii), hi.max(l.centre + l.radii)),
    );
    let heart = DVec3::new(
        0.5 * (lo.x + hi.x),
        lo.y + 0.3 * (hi.y - lo.y),
        0.5 * (lo.z + hi.z),
    );
    // A lobe turns to the light as itself, and a little as part of its crown.
    let turned = |own: DVec3, at: DVec3| {
        (own * 0.75 + (at - heart).normalize_or(DVec3::Y) * 0.25).normalize_or(own)
    };
    let ball = icosahedron(1.0, finish.detail);
    let mut rng = Rng::new(p.seed ^ 0x51c6_4e2d);
    for (k, lobe) in made.iter().enumerate() {
        let hidden = |at: DVec3, by: f64| {
            made.iter()
                .enumerate()
                .any(|(j, other)| j != k && other.depth(at) < by)
        };
        let surface = |d: DVec3| lobe.centre + d * lobe.radii * swell(p.seed, k, d);
        let first = out.leaves.positions.len() as u32;
        let (mut welded, mut index, mut inside) = (BTreeMap::new(), Vec::new(), Vec::new());
        for (i, q) in ball.positions.iter().enumerate() {
            // A face is of one tone.
            let face: DVec3 = ball.positions[i / 3 * 3..][..3]
                .iter()
                .map(|q| DVec3::from(q.map(f64::from)))
                .sum();
            let color = tone(lobe.color, (face / lobe.radii).normalize());
            let key = (
                q.map(|v| (f64::from(v) * 4096.0).round() as i32),
                color != lobe.color,
            );
            let next = welded.len() as u32;
            index.push(*welded.entry(key).or_insert_with(|| {
                let d = DVec3::from(q.map(f64::from)).normalize();
                let at = surface(d);
                inside.push(hidden(at, 0.85));
                let normal = turned((d / lobe.radii).normalize(), at);
                push(&mut out, at, normal, color, wind_of(lobe.sway, at, 0.1));
                next
            }));
        }
        for t in index.as_chunks::<3>().0 {
            // What another lobe hides is never drawn.
            if !t.iter().all(|&v| inside[v as usize]) {
                out.leaves.indices.extend(t.map(|v| first + v));
            }
        }
        let size = finish.leaf * lobe.mean();
        // A leaf of length 1 covers about a third.
        let count = (finish.cover * 2.0 * TAU * lobe.mean() * lobe.mean() / (0.34 * size * size))
            .round() as usize;
        for i in 0..count {
            // An even spread over the ball, turned by the lobe.
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / count as f64;
            let ring = (1.0 - y * y).max(0.0).sqrt();
            let (s, c) = double::sin_cos(i as f64 * 2.399_963_229_728_653 + k as f64);
            let d = DVec3::new(c * ring, y, s * ring);
            let foot = surface(d);
            if hidden(foot, 0.97) {
                continue;
            }
            let own = (d / lobe.radii).normalize();
            // Down its lobe, as a shingle lies, each a little its own way.
            let down = (own * own.y - DVec3::Y).normalize_or(own.any_orthonormal_vector());
            let (s, c) = double::sin_cos((rng.next_f64() - 0.5) * 3.2);
            leaf(
                &mut out,
                (foot, own, down * c + own.cross(down) * s),
                size * (0.7 + 0.6 * rng.next_f64()),
                turned(own, foot),
                tone(lobe.color, own),
                lobe.sway,
            );
        }
    }
    out
}

/// The crown's leaves gathered into its lobes; a conifer has skirts instead.
pub(super) fn gathered(p: &Plant, sk: &Skeleton, spans: &[Span]) -> Vec<Lobe> {
    if tiered(p) || sk.leaves.is_empty() {
        return Vec::new();
    }
    let anchors: Vec<DVec3> = sk.leaves.iter().map(|l| l.origin).collect();
    let many = (anchors.len() / 120).clamp(7, 18) as u32;
    let (seeds, owner) = clusters(&anchors, p.form.count(many, 7) as usize);
    let round = 0.5 + 0.5 * p.form.roundness;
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
        let own = DVec3::new(spread.x.sqrt(), spread.y.sqrt(), spread.z.sqrt()) * 1.6;
        // Lobes run into each other: no sky between them.
        let radii =
            own.lerp(DVec3::splat(own.element_sum() / 3.0), round) * p.form.push(1.15, 1.35);
        made.push(Lobe {
            centre,
            radii: radii.max(DVec3::splat(0.05)),
            color: std::array::from_fn(|a| {
                mine.iter()
                    .map(|&i| f64::from(spans[i].color[a]))
                    .sum::<f64>()
                    / n
            }),
            sway: sk.leaves[mine[0]].sway,
        });
    }
    // From the middle out each runs into one further in: none hangs in the air.
    let middle = made.iter().map(|l| l.centre).sum::<DVec3>() / made.len().max(1) as f64;
    let from_middle = |l: &Lobe| l.centre.distance_squared(middle);
    made.sort_by(|a, b| from_middle(a).total_cmp(&from_middle(b)));
    for k in 1..made.len() {
        let (inner, rest) = made.split_at_mut(k);
        let own = &mut rest[0];
        let gap = |l: &Lobe| l.centre.distance(own.centre) - 0.75 * (l.mean() + own.mean());
        let near = (0..k)
            .min_by(|&a, &b| gap(&inner[a]).total_cmp(&gap(&inner[b])))
            .expect("one further in");
        let (to, over) = (inner[near].centre, gap(&inner[near]));
        if over > 0.0 {
            own.centre += (to - own.centre).normalize_or_zero() * over;
        }
    }
    // The stem ends in leaves.
    let top = sk.limbs[0].sections.last().expect("a section").origin;
    if !made.is_empty() && made.iter().all(|l| l.depth(top) > 0.7) {
        let n = made.len() as f64;
        made.push(Lobe {
            centre: top,
            radii: made.iter().map(|l| l.radii).sum::<DVec3>() * (0.8 / n),
            color: std::array::from_fn(|a| made.iter().map(|l| l.color[a]).sum::<f64>() / n),
            sway: sk.leaves[0].sway,
        });
    }
    made
}

/// A lobe's surface in the direction `d` as a share of its radii: a few broad
/// swells.
fn swell(seed: u32, lobe: usize, d: DVec3) -> f64 {
    let at = d * 1.9 + DVec3::splat(lobe as f64 * 7.3);
    let n = og_core::noise::perlin3(seed ^ 0x3c1f, at.x as f32, at.y as f32, at.z as f32);
    1.0 + 0.28 * f64::from(n)
}

fn push(out: &mut PlantMesh, at: DVec3, normal: DVec3, color: [f64; 3], wind: [f32; 8]) {
    let m = &mut out.leaves;
    m.positions.push(at.as_vec3().to_array());
    m.normals.push(normal.as_vec3().to_array());
    m.uvs.push([0.0, 0.0]);
    m.colors
        .push([color[0] as f32, color[1] as f32, color[2] as f32, 1.0]);
    out.leaf_wind.push(wind);
}

/// A broad pointed leaf from `foot` along `along`, its tip lifted off the
/// surface that faces `outward`.
fn leaf(
    out: &mut PlantMesh,
    (foot, outward, along): (DVec3, DVec3, DVec3),
    size: f64,
    normal: DVec3,
    color: [f64; 3],
    sway: Sway,
) {
    let across = along.cross(outward);
    let first = out.leaves.positions.len() as u32;
    for (side, far, lift, flutter) in [
        (0.0, -0.3, -0.16, 0.1),
        (0.36, 0.16, -0.02, 0.25),
        (0.0, 0.7, 0.2, 0.5),
        (-0.36, 0.16, -0.02, 0.25),
    ] {
        let at = foot + (across * side + along * far + outward * lift) * size;
        push(out, at, normal, color, wind_of(sway, foot, flutter));
    }
    out.leaves
        .indices
        .extend([0, 1, 2, 0, 2, 3].map(|v| first + v));
}

/// A conifer: skirts one over another, each a cone whose hem hangs in
/// points, narrower towards the top.
fn skirts(p: &Plant, sk: &Skeleton, spans: &[Span], finish: Finish, out: &mut PlantMesh) {
    let n = spans.len() as f64;
    let color: [f64; 3] =
        std::array::from_fn(|a| spans.iter().map(|s| f64::from(s.color[a])).sum::<f64>() / n);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for l in &sk.leaves {
        (lo, hi) = (lo.min(l.origin.y), hi.max(l.origin.y));
    }
    let height = hi - lo;
    // How far its boughs reach at each height: nine leaves in ten.
    let reach = |from: f64, to: f64| {
        let mut r: Vec<f64> = sk
            .leaves
            .iter()
            .filter(|l| (from..=to).contains(&l.origin.y))
            .map(|l| {
                let d = l.origin - stem_at(sk, l.origin.y);
                double::hypot(d.x, d.z)
            })
            .collect();
        r.sort_by(f64::total_cmp);
        r.get(r.len() * 9 / 10).copied().unwrap_or(0.0)
    };
    let tiers = p.form.count(9, 5) as usize;
    let points = 5 + 3 * finish.detail as usize;
    let sway = sk.leaves[0].sway;
    let mut rng = Rng::new(p.seed ^ 0x7a91_33b5);
    let mut wide = 0.0f64;
    for t in (0..tiers).rev() {
        // Each hangs over the one under it.
        let foot = lo + height * t as f64 / tiers as f64;
        let top = (foot + 1.8 * height / tiers as f64).min(hi + 0.03 * height);
        let radius = (reach(foot, foot + height / tiers as f64) * p.form.push(1.05, 1.25))
            .max(wide * 1.08)
            .max(0.06 * height);
        wide = radius;
        let turn = rng.next_f64() * TAU;
        let hem: Vec<[f64; 3]> = (0..2 * points)
            .map(|s| {
                let a =
                    turn + (s as f64 + 0.5 * (rng.next_f64() - 0.5)) / (2 * points) as f64 * TAU;
                // A point, then the notch beside it.
                let out = match s % 2 {
                    0 => 1.0 + 0.16 * rng.next_f64(),
                    _ => 0.74,
                };
                [a, out, if s % 2 == 0 { -0.16 } else { 0.06 }]
            })
            .collect();
        let first = out.leaves.positions.len() as u32;
        // Its underside, its hem, its shoulder and its tip.
        for (share, up, lift) in [
            (0.3, 0.1, -0.7),
            (1.0, 0.0, 0.35),
            (0.5, 0.45, 0.5),
            (0.0, 1.0, 0.7),
        ] {
            for &[a, far, drop] in &hem {
                let (sin, cos) = double::sin_cos(a);
                let d = DVec3::new(cos, 0.0, sin);
                let (far, drop) = if share == 1.0 {
                    (far, drop)
                } else {
                    (0.9, 0.0)
                };
                let y = foot + (top - foot) * (up + drop);
                let at = stem_at(sk, y) + d * (radius * share * far);
                let normal = (d + DVec3::Y * lift).normalize();
                push(
                    out,
                    at,
                    normal,
                    color,
                    wind_of(sway, at, 0.1 + 0.15 * share as f32),
                );
            }
        }
        let sides = hem.len() as u32;
        for ring in 0..3 {
            for s in 0..sides {
                let (a, b) = (
                    first + ring * sides + s,
                    first + ring * sides + (s + 1) % sides,
                );
                let (c, d) = (a + sides, b + sides);
                out.leaves.indices.extend([a, c, b]);
                if ring < 2 {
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
