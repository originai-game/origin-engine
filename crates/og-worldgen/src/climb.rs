//! Stems that climb a surface: from each root they feel their way over a
//! mesh, up and towards where they do well, round corners and over edges,
//! fork as they go and keep clear of each other. What comes out is a
//! skeleton (og-shape's plant grows wood and leaves on it).

use crate::solid::Solid;
use og_core::glam::{Quat, Vec3};
use og_core::hash::mix64;
use og_core::noise::perlin3;
use og_core::rng::Pcg32;
use std::collections::BTreeMap;

/// How it climbs. Lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climb {
    pub seed: u32,
    /// How far a stem reaches from its root, along itself.
    pub length: f32,
    /// How thick it is at the root.
    pub radius: f32,
    /// Between two rings of a stem.
    pub step: f32,
    /// How strongly it makes for the top, and how much it strays, 0 to 1.
    pub rise: f32,
    pub wander: f32,
    /// Between two forks along a stem, and how near two stems come.
    pub fork: f32,
    pub spacing: f32,
    /// Between two leafy shoots along a stem, and how long they are.
    pub shoots: f32,
    pub shoot: f32,
}

/// A stem or a shoot: its rings and what it leaves. A parent comes first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stem {
    pub parent: Option<usize>,
    pub path: Vec<Vec3>,
    pub radii: Vec<f32>,
}

/// The most stems and shoots of a root, and rings of a stem: the plant's.
pub const MOST: usize = 20_000;
const RINGS: usize = 1024;
/// The turns a tip feels out, in radians.
const TURNS: [f32; 7] = [0.0, 0.35, -0.35, 0.8, -0.8, 1.4, -1.4];

/// A stem while it grows.
struct Tip {
    root: usize,
    stem: usize,
    at: Vec3,
    normal: Vec3,
    way: Vec3,
    /// What is left of its length, and how far to its next fork.
    left: f32,
    fork: f32,
    rng: Pcg32,
}

/// Where the stems are, by cells of their spacing.
struct Taken {
    cell: f32,
    cells: BTreeMap<[i32; 3], Vec<Ring>>,
}

/// A place a stem holds.
struct Ring {
    at: Vec3,
    root: usize,
    stem: usize,
}

impl Taken {
    fn cell(&self, p: Vec3) -> [i32; 3] {
        (p / self.cell).floor().as_ivec3().to_array()
    }

    fn add(&mut self, ring: Ring) {
        let cell = self.cell(ring.at);
        self.cells.entry(cell).or_default().push(ring);
    }

    /// Whether `p` is nearer to a ring than the `room` that one asks for, at
    /// most a cell.
    fn near(&self, p: Vec3, room: impl Fn(&Ring) -> f32) -> bool {
        let [x, y, z] = self.cell(p);
        (-1..=1).any(|i| {
            (-1..=1).any(|j| {
                (-1..=1).any(|k| {
                    let on = self.cells.get(&[x + i, y + j, z + k]);
                    on.into_iter()
                        .flatten()
                        .any(|ring| ring.at.distance(p) < room(ring))
                })
            })
        })
    }
}

/// Grows a plant from each of `roots` over the triangles `corners`, where
/// `favour` says how well it does at each corner (0: it does not grow
/// there). A root further than `length` from the surface grows nothing.
pub fn climb(
    corners: &[[Vec3; 3]],
    favour: &[[f32; 3]],
    roots: &[Vec3],
    c: &Climb,
) -> Vec<Vec<Stem>> {
    let solid = Solid::new(corners.to_vec());
    let place = |q: Vec3, within: f32| {
        let (at, t, [u, v]) = solid.nearest(q, within)?;
        let [a, b, d] = corners[t as usize];
        let good = favour
            .get(t as usize)
            .map_or(1.0, |f| f[0] * (1.0 - u - v) + f[1] * u + f[2] * v);
        Some((at, (b - a).cross(d - a).try_normalize()?, good))
    };
    let mut plants: Vec<Vec<Stem>> = vec![Vec::new(); roots.len()];
    // The way out of the surface at each ring, for the shoots.
    let mut outs: Vec<Vec<Vec<Vec3>>> = vec![Vec::new(); roots.len()];
    let mut taken = Taken {
        cell: c.spacing,
        cells: BTreeMap::new(),
    };
    let thick = |left: f32| (c.radius * (0.1 + 0.9 * left / c.length)).max(3e-4);
    let mut tips = Vec::new();
    for (root, &from) in roots.iter().enumerate() {
        let mut rng = Pcg32::new(mix64(u64::from(c.seed) ^ (root as u64) << 32));
        let Some((at, normal, _)) = place(from, c.length) else {
            continue;
        };
        let up = (Vec3::Y - normal * normal.y).try_normalize();
        let way = up.unwrap_or_else(|| normal.any_orthonormal_vector());
        plants[root].push(Stem {
            parent: None,
            path: vec![at + normal * thick(c.length)],
            radii: vec![thick(c.length)],
        });
        outs[root].push(vec![normal]);
        let fork = c.fork * (0.3 + rng.next_f32());
        tips.push(Tip {
            root,
            stem: 0,
            at,
            normal,
            way,
            left: c.length,
            fork,
            rng,
        });
    }
    // All tips a ring at a time, so none is shut out by one that grew first.
    while !tips.is_empty() {
        let mut next = Vec::with_capacity(tips.len());
        for mut tip in tips {
            let (root, stem) = (tip.root, tip.stem);
            let rings = plants[root][stem].path.len();
            if tip.left < c.step || rings >= RINGS {
                continue;
            }
            let from = plants[root][stem].path[0];
            let mut best: Option<(f32, Vec3, Vec3, Vec3)> = None;
            for turn in TURNS {
                let way =
                    Quat::from_vec4(og_core::math::quat_from_axis_angle(tip.normal, turn).into())
                        * tip.way;
                let lift = tip.at + tip.normal * (0.25 * c.step);
                // Something stands in its way, or it feels for the surface.
                let ahead = solid.hit(lift, way, false).filter(|h| h.0 < c.step);
                let to = ahead.map_or(tip.at + way * c.step, |h| lift + way * h.0);
                let Some(mut on) = place(to, c.step) else {
                    continue;
                };
                // The surface ends under it: over the edge and on behind.
                let over = on.0.distance(tip.at) < 0.5 * c.step;
                if over {
                    let round = tip.at + way * (0.3 * c.step) - tip.normal * c.step;
                    let Some(behind) = place(round, c.step) else {
                        continue;
                    };
                    on = behind;
                }
                let (at, normal, good) = on;
                let moved = at - tip.at;
                let Some(way) = (moved - normal * moved.dot(normal)).try_normalize() else {
                    continue;
                };
                // Not back on itself, nor through a thin wall to its far side.
                if good <= 0.0
                    || moved.length() < 0.2 * c.step
                    || (!over && solid.crosses(lift, at, normal))
                {
                    continue;
                }
                let room = |ring: &Ring| {
                    // Two that part at a fork are close at first.
                    let parting = |fork: Vec3| c.spacing.min(0.45 * at.distance(fork));
                    let stems = &plants[root];
                    if ring.root != root {
                        c.spacing
                    } else if ring.stem == stem {
                        let behind = ring.at.distance(tip.at) < 1.5 * c.spacing;
                        if behind { 0.0 } else { c.spacing }
                    } else if stems[stem].parent == Some(ring.stem) {
                        parting(from)
                    } else if stems[ring.stem].parent == Some(stem) {
                        parting(stems[ring.stem].path[0])
                    } else {
                        c.spacing
                    }
                };
                if taken.near(at, room) {
                    continue;
                }
                let q = at / (6.0 * c.step);
                let stray = perlin3(c.seed ^ stem as u32, q.x, q.y, q.z);
                let score = c.rise * moved.normalize_or_zero().y + good - 0.25 * turn.abs()
                    + c.wander * (1.5 * stray * turn.signum() + tip.rng.next_f32() - 0.5);
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, at, normal, way));
                }
            }
            let Some((_, at, normal, way)) = best else {
                continue;
            };
            tip.left -= at.distance(tip.at).max(0.5 * c.step);
            tip.fork -= c.step;
            (tip.at, tip.normal, tip.way) = (at, normal, way);
            let ring = at + normal * thick(tip.left);
            if ring.distance_squared(plants[root][stem].path[rings - 1]) < 1e-10 {
                continue;
            }
            plants[root][stem].path.push(ring);
            plants[root][stem].radii.push(thick(tip.left));
            outs[root][stem].push(normal);
            taken.add(Ring { at, root, stem });
            if tip.fork <= 0.0 && plants[root].len() < MOST / 8 && tip.left > 4.0 * c.step {
                tip.fork = c.fork * (0.6 + 0.8 * tip.rng.next_f32());
                let side = if tip.rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
                let turn = side * (0.6 + 0.6 * tip.rng.next_f32());
                let mut rng = Pcg32::new(mix64(
                    u64::from(tip.rng.next_u32()) ^ (plants[root].len() as u64) << 32,
                ));
                let left = tip.left * (0.5 + 0.4 * rng.next_f32());
                plants[root].push(Stem {
                    parent: Some(stem),
                    path: vec![ring],
                    radii: vec![thick(left)],
                });
                outs[root].push(vec![normal]);
                next.push(Tip {
                    root,
                    stem: plants[root].len() - 1,
                    at,
                    normal,
                    way: og_core::math::quat_from_axis_angle(normal, turn) * way,
                    left,
                    fork: c.fork * (0.4 + 0.8 * rng.next_f32()),
                    rng,
                });
            }
            next.push(tip);
        }
        tips = next;
    }
    for (root, (stems, outs)) in plants.iter_mut().zip(&outs).enumerate() {
        // A fork that found no way on leaves nothing.
        let mut kept = vec![usize::MAX; stems.len()];
        let mut all: Vec<Stem> = Vec::new();
        let mut rng = Pcg32::new(mix64(u64::from(c.seed ^ 0x51f7) ^ (root as u64) << 32));
        let mut shoots = Vec::new();
        for (i, stem) in stems.iter().enumerate() {
            if stem.path.len() < 2 {
                continue;
            }
            kept[i] = all.len();
            let on = all.len();
            all.push(Stem {
                parent: stem.parent.map(|p| kept[p]),
                ..stem.clone()
            });
            let mut run = c.shoots * rng.next_f32();
            for k in 1..stem.path.len() {
                run -= stem.path[k].distance(stem.path[k - 1]);
                if c.shoot <= 0.0 || run > 0.0 {
                    continue;
                }
                run = c.shoots * (0.6 + 0.8 * rng.next_f32());
                let (at, out) = (stem.path[k], outs[i][k]);
                let along = (stem.path[k] - stem.path[k - 1]).normalize_or_zero();
                let side = out.cross(along) * (2.0 * rng.next_f32() - 1.0);
                let way = (0.9 * out + 0.9 * side + 0.35 * along).normalize_or(out);
                let long = c.shoot * (0.6 + 0.8 * rng.next_f32());
                let thin = (0.35 * stem.radii[k]).clamp(3e-4, 0.004);
                shoots.push(Stem {
                    parent: Some(on),
                    path: vec![
                        at,
                        at + way * (0.5 * long),
                        at + way * (0.85 * long) + Vec3::Y * (0.3 * long),
                    ],
                    radii: vec![thin, 0.7 * thin, 0.4 * thin]
                        .into_iter()
                        .map(|r| r.max(1e-4))
                        .collect(),
                });
            }
        }
        shoots.truncate(MOST - all.len());
        all.extend(shoots);
        *stems = all;
    }
    plants
}
