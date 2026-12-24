//! Keeps a garment over those under it as the body bends. Each bends by
//! shapes of its own, so an inner one could come through an outer: every
//! shape of the outer one is laid clear of the inner ones in the same pose.
use super::fit::{Body, GAP};
use crate::generators::vertex_normals;
use glam::{DQuat, DVec3};
use std::collections::BTreeMap;

/// Passes that spread a lift over the cloth round it.
const SPREAD: usize = 32;
/// How far off cloth that a bend pushes up stands, so that it is still clear
/// between one shape's pose and the next.
const STAND: f64 = 0.02;
/// How far along the body cloth can slide over what is under it.
const SLIDE: f64 = 0.25;
/// How deep in it cloth is still lifted out: further in, as where a heel
/// meets the seat, there is no telling which way is out.
const DEEP: f64 = 0.1;

/// The cloth that a garment is laid over.
pub(super) struct Layer<'a> {
    body: &'a Body<'a>,
    /// The faces of that cloth.
    faces: Vec<[u32; 3]>,
    /// The vertices of the garment, each with those that are under it or can
    /// come to be. The rest pose tells: an arm at the side or the other leg
    /// never is, however near a pose brings it.
    over: Vec<(usize, Vec<usize>)>,
    /// All that are under one of these.
    under: Vec<usize>,
    /// Past the edge of that cloth nothing is under the garment.
    edge: Vec<bool>,
}

/// What the posed cloth encloses, by the faces that rays to the sides can
/// meet: it is open at the waist and at the legs' ends, not there.
struct Volume {
    cells: BTreeMap<[i32; 2], Vec<[DVec3; 3]>>,
}

/// The side of a cell across the ray.
const CELL: f64 = 0.02;

fn cell(p: DVec3) -> [i32; 2] {
    [p.y, p.z].map(|x| (x / CELL).floor() as i32)
}

impl Volume {
    fn new(at: &[DVec3], faces: &[[u32; 3]]) -> Self {
        let mut cells: BTreeMap<[i32; 2], Vec<[DVec3; 3]>> = BTreeMap::new();
        for t in faces {
            let t = t.map(|i| at[i as usize]);
            let low = cell(t[0].min(t[1]).min(t[2]));
            let high = cell(t[0].max(t[1]).max(t[2]));
            for y in low[0]..=high[0] {
                for z in low[1]..=high[1] {
                    cells.entry([y, z]).or_default().push(t);
                }
            }
        }
        Self { cells }
    }

    /// Whether the rays from `p` to both sides leave more often than they enter.
    /// One alone would take a point past a sloping edge for one within.
    fn holds(&self, p: DVec3) -> bool {
        let mut out = [0, 0];
        for [a, b, c] in self.cells.get(&cell(p)).into_iter().flatten() {
            let (ab, ac, to) = (*b - *a, *c - *a, p - *a);
            let n = ab.cross(ac);
            if n.x == 0.0 {
                continue;
            }
            let q = DVec3::X.cross(to);
            let (u, v) = (ac.dot(q) / n.x, -ab.dot(q) / n.x);
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                let ahead = to.dot(n) * n.x <= 0.0;
                out[usize::from(ahead)] += if (n.x > 0.0) == ahead { 1 } else { -1 };
            }
        }
        out[0] > 0 && out[1] > 0
    }
}

impl<'a> Layer<'a> {
    /// `cloth` is the garment over the body's vertices, `has` tells which of
    /// them are its own.
    pub fn new(body: &'a Body<'a>, cloth: &[DVec3], has: impl Fn(usize) -> bool) -> Self {
        let clad = |i: u32| body.clad[i as usize].is_some();
        let within = |t: &&[u32; 3]| t.iter().all(|&i| clad(i));
        let faces: Vec<[u32; 3]> = body.faces.iter().filter(within).copied().collect();
        let out = vertex_normals(&body.over, body.faces.as_flattened());
        let facing = vertex_normals(cloth, body.faces.as_flattened());
        let under: Vec<usize> = (0..cloth.len()).filter(|&u| clad(u as u32)).collect();
        let over: Vec<(usize, Vec<usize>)> = (0..cloth.len())
            .filter(|&i| has(i) && !body.near[i].is_empty())
            .map(|i| {
                let near = |&u: &usize| {
                    body.over[u].distance(cloth[i]) < SLIDE && out[u].dot(facing[i]) > 0.3
                };
                (i, under.iter().copied().filter(near).collect())
            })
            .collect();
        let mut under: Vec<usize> = over.iter().flat_map(|o| o.1.iter().copied()).collect();
        under.sort_unstable();
        under.dedup();
        let edge = body.near.iter().map(|n| !n.iter().all(|&i| clad(i)));
        Self {
            body,
            over,
            under,
            edge: edge.collect(),
            faces,
        }
    }

    /// The cloth under the garment as shape `k` and the bones of its pose
    /// have it.
    fn posed(&self, k: usize, pose: &[(DQuat, DVec3)]) -> Vec<DVec3> {
        let b = self.body;
        let at = b.over.iter().zip(&b.clad).map(|(p, c)| {
            let Some(c) = c else { return *p };
            let p = *p + c.bent[k];
            let by = c.joints.iter().zip(c.weights);
            by.map(|(j, w)| {
                let (turn, to) = pose[usize::from(*j)];
                (turn * p + to) * f64::from(w)
            })
            .sum()
        });
        at.collect()
    }

    /// Lifts `cloth` out of what is under it, both as shape `k` and the bones
    /// of its pose have them.
    pub fn clear(&self, k: usize, pose: &[(DQuat, DVec3)], cloth: &mut [DVec3]) {
        let under = self.posed(k, pose);
        // At rest it was laid clear.
        let still = |&u: &usize| under[u].distance_squared(self.body.over[u]) < 1e-12;
        if self.under.iter().all(still) {
            return;
        }
        let out = vertex_normals(&under, self.faces.as_flattened());
        // Where a bend folds the cloth into itself, what the fold swallows is
        // no outside to lie on.
        let volume = Volume::new(&under, &self.faces);
        let mut shows = vec![false; under.len()];
        for &u in &self.under {
            shows[u] = !self.edge[u] && !volume.holds(under[u] + out[u] * 0.001);
        }
        let lift = |near: &[usize], p: DVec3| -> DVec3 {
            let inside = volume.holds(p);
            let above = |u: usize| (p - under[u]).dot(out[u]);
            let mut best = (DEEP * DEEP, None);
            for &u in near {
                let far = under[u].distance_squared(p);
                let counts = if inside {
                    shows[u] && above(u) < 0.0
                } else {
                    shows[u] || self.edge[u]
                };
                if far < best.0 && counts {
                    best = (far, Some(u));
                }
            }
            match best.1 {
                Some(u) if inside => out[u] * (STAND - above(u)),
                Some(u) if shows[u] => out[u] * (GAP - above(u)).clamp(0.0, GAP),
                _ => DVec3::ZERO,
            }
        };
        let mut push = vec![DVec3::ZERO; cloth.len()];
        for _ in 0..SPREAD {
            let next = self.over.iter().map(|(i, near)| {
                let even = (push[*i] + self.body.mean(&push, *i)) * 0.5;
                even + lift(near, cloth[*i] + even)
            });
            let next: Vec<DVec3> = next.collect();
            for ((i, _), p) in self.over.iter().zip(next) {
                push[*i] = p;
            }
        }
        for (i, _) in &self.over {
            cloth[*i] += push[*i];
        }
    }
}
