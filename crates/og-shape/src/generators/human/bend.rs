//! How flesh bends: shapes that keep a joint's volume where linear skinning
//! loses it, each at its full weight in one sampled pose of one joint.
//!
//! A pose's target turns every vertex about its centre of rotation (Le and
//! Hodgins 2016), then lies about the joints on a smoothed surface that has
//! the rest pose's detail back. The shape is what skinning lacks of the
//! target, taken back to the rest pose.
use super::{Bone, Model, Shaped};
use crate::generators::{normalize, vertex_normals};
use glam::{DMat3, DQuat, DVec3, Vec3};
use og_core::math::double::{cos, exp, sin, to_radians};
use og_core::math::shared_swing;
use std::collections::BTreeMap;

/// The share of an arm's turn its collarbone makes.
pub const COLLARBONE: f32 = 0.33;
/// Passes that widen the shoulder's hand-over from collarbone to arm, and
/// how far from the joint they reach, in metres.
const WIDEN: usize = 60;
const WIDEN_NEAR: f64 = 0.10;
const WIDEN_FAR: f64 = 0.17;
/// Smoothing passes of a target.
const SMOOTH: usize = 40;
/// Shorter pushes are left out, in metres.
const LEAST: f64 = 5e-5;

/// Where a thigh's shapes are sampled: degrees forward and out.
pub(super) const THIGHS: [(f64, f64); 7] = [
    (45.0, 0.0),
    (90.0, 0.0),
    (120.0, 0.0),
    (-25.0, 0.0),
    (0.0, 45.0),
    (80.0, 45.0),
    (110.0, 25.0),
];

/// What of a joint's pose its shapes are sampled over.
#[derive(Clone, Debug, PartialEq)]
pub enum Samples {
    /// Radians about `axis` from rest, ascending.
    Angles { axis: DVec3, at: Vec<f64> },
    /// Where the bone points, `rest` at rest, in its parent's frame.
    Directions { rest: DVec3, at: Vec<DVec3> },
}

/// A joint's shapes: one per sample, from `first` on.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    pub bone: usize,
    pub first: usize,
    pub samples: Samples,
}

/// What a shape adds at rest to a surface's vertices and to their normals.
pub(super) struct Shape {
    pub positions: Vec<DVec3>,
    pub normals: Vec<DVec3>,
}

type Shares = Vec<(usize, f64)>;

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Each vertex's neighbours along the edges of `faces`.
fn neighbours(vertices: usize, faces: &[[u32; 3]]) -> Vec<Vec<u32>> {
    let mut near = vec![Vec::new(); vertices];
    for t in faces {
        for k in 0..3 {
            near[t[k] as usize].extend([t[(k + 1) % 3], t[(k + 2) % 3]]);
        }
    }
    for n in &mut near {
        n.sort_unstable();
        n.dedup();
    }
    near
}

fn find(bones: &[Bone], name: &str) -> Result<usize, String> {
    bones
        .iter()
        .position(|b| b.name == name)
        .ok_or_else(|| format!("the human's skeleton has no bone '{name}'"))
}

/// Widens the shoulders' hand-over from collarbone to arm: too narrow, a
/// raised arm folds the skin on top of the joint.
pub(super) fn widen(m: &Model, s: &mut Shaped) -> Result<(), String> {
    let near = neighbours(s.positions.len(), &m.triangles);
    for name in ["leftUpperArm", "rightUpperArm"] {
        let joint = s.bones[find(&s.bones, name)?].head;
        let ease: Vec<(usize, f64)> = (0..s.positions.len())
            .filter(|&i| !near[i].is_empty())
            .map(|i| {
                let d = s.positions[i].distance(joint);
                (i, smooth((WIDEN_FAR - d) / (WIDEN_FAR - WIDEN_NEAR)))
            })
            .filter(|e| e.1 > 0.0)
            .collect();
        let mut shares: BTreeMap<usize, BTreeMap<u16, f64>> = BTreeMap::new();
        for &(i, _) in &ease {
            for k in near[i].iter().map(|&k| k as usize).chain([i]) {
                shares.entry(k).or_insert_with(|| {
                    let mut own = BTreeMap::new();
                    for (j, w) in s.joints[k].iter().zip(s.weights[k]) {
                        *own.entry(*j).or_default() += f64::from(w);
                    }
                    own
                });
            }
        }
        for _ in 0..WIDEN {
            let next: Vec<BTreeMap<u16, f64>> = ease
                .iter()
                .map(|&(i, k)| {
                    let pull = 0.5 * k;
                    let mut sum: BTreeMap<u16, f64> = shares[&i]
                        .iter()
                        .map(|(j, w)| (*j, w * (1.0 - pull)))
                        .collect();
                    let each = pull / near[i].len() as f64;
                    for n in &near[i] {
                        for (j, w) in &shares[&(*n as usize)] {
                            *sum.entry(*j).or_default() += w * each;
                        }
                    }
                    sum
                })
                .collect();
            for (&(i, _), sum) in ease.iter().zip(next) {
                shares.insert(i, sum);
            }
        }
        for &(i, _) in &ease {
            (s.joints[i], s.weights[i]) = super::suit::heaviest(&shares[&i]);
        }
    }
    Ok(())
}

/// A surface to bend and what bends it.
struct Skinned<'a> {
    rest: &'a [DVec3],
    normals: Vec<DVec3>,
    faces: &'a [[u32; 3]],
    shares: Vec<Shares>,
    near: Vec<Vec<u32>>,
    /// `None` where one bone alone moves the vertex.
    centres: Vec<Option<DVec3>>,
    bones: &'a [Bone],
}

/// A pose: the turns of some bones about their own heads.
type Turns = Vec<(usize, DQuat)>;

/// Moves what a shape aims at in its pose: the shape's number, where the pose
/// takes each bone as a rotation and a translation, and the surface.
pub(super) type Settle<'a> = &'a dyn Fn(usize, &[(DQuat, DVec3)], &mut [DVec3]);

impl Skinned<'_> {
    /// Each vertex's centre of rotation: the mean, by area, of the faces
    /// that share its bones as it does.
    fn find_centres(&mut self) {
        let faces: Vec<(DVec3, f64, BTreeMap<usize, f64>)> = self
            .faces
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.rest[i as usize]);
                let mut w: BTreeMap<usize, f64> = BTreeMap::new();
                for &i in t {
                    for &(j, s) in &self.shares[i as usize] {
                        *w.entry(j).or_default() += s / 3.0;
                    }
                }
                let area = (b - a).cross(c - a).length() / 2.0;
                ((a + b + c) / 3.0, area, w)
            })
            .collect();
        // Per two bones: a face's middle, area and share of each.
        type Shared = Vec<(DVec3, f64, f64, f64)>;
        let mut by_pair: BTreeMap<(usize, usize), Shared> = BTreeMap::new();
        for (at, area, w) in &faces {
            let w: Vec<(usize, f64)> = w.iter().map(|(j, s)| (*j, *s)).collect();
            for (x, &(j, wj)) in w.iter().enumerate() {
                for &(k, wk) in &w[x + 1..] {
                    if wj > 1e-4 && wk > 1e-4 {
                        by_pair
                            .entry((j, k))
                            .or_default()
                            .push((*at, *area, wj, wk));
                    }
                }
            }
        }
        self.centres = self
            .shares
            .iter()
            .map(|own| {
                let (mut sum, mut total) = (DVec3::ZERO, 0.0);
                for (x, &(j, vj)) in own.iter().enumerate() {
                    for &(k, vk) in &own[x + 1..] {
                        let Some(pair) = by_pair.get(&(j, k)) else {
                            continue;
                        };
                        for &(at, area, wj, wk) in pair {
                            let off = (vj * wk - vk * wj) / 0.1;
                            let g = vj * vk * wj * wk * exp(-off * off) * area;
                            sum += at * g;
                            total += g;
                        }
                    }
                }
                (total > 1e-14).then(|| sum / total)
            })
            .collect();
    }

    /// Where each bone's turns take it: its rotation and translation.
    fn pose(&self, turns: &Turns) -> Vec<(DQuat, DVec3)> {
        let mut out: Vec<(DQuat, DVec3)> = Vec::with_capacity(self.bones.len());
        for (i, b) in self.bones.iter().enumerate() {
            let (q, t) = b.parent.map_or((DQuat::IDENTITY, DVec3::ZERO), |p| out[p]);
            let own = turns.iter().find(|t| t.0 == i);
            let own = own.map_or(DQuat::IDENTITY, |t| t.1);
            let turned = (q * own).normalize();
            out.push((turned, q * b.head + t - turned * b.head));
        }
        // One hemisphere, so skin never blends a turn with its negative.
        for (q, _) in &mut out {
            if q.w < 0.0 {
                *q = -*q;
            }
        }
        out
    }

    fn relax(&self, v: &mut Vec<DVec3>) {
        let next = v.iter().zip(&self.near).map(|(p, n)| {
            if n.is_empty() {
                return *p;
            }
            let mean = n.iter().map(|&k| v[k as usize]).sum::<DVec3>() / n.len() as f64;
            (*p + mean) * 0.5
        });
        *v = next.collect();
    }

    /// What must be added at rest for skinning to reach the target in the
    /// pose, `flat` the share of the smoothed surface and `keep` that of the
    /// whole push at each vertex, `smoothed` the relaxed rest surface.
    fn shape(
        &self,
        turns: &Turns,
        smoothed: &[DVec3],
        (flat, keep): (&[f64], &[f64]),
        (number, settle): (usize, Settle<'_>),
    ) -> Shape {
        let pose = self.pose(turns);
        let blends: Vec<(DMat3, DVec3, DQuat)> = self
            .shares
            .iter()
            .map(|own| {
                let mut m = DMat3::ZERO;
                let mut t = DVec3::ZERO;
                let mut q = DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0);
                for &(j, w) in own {
                    m += DMat3::from_quat(pose[j].0) * w;
                    t += pose[j].1 * w;
                    q += pose[j].0 * w;
                }
                (m, t, q)
            })
            .collect();
        let skinned: Vec<DVec3> = blends
            .iter()
            .zip(self.rest)
            .map(|((m, t, _), p)| *m * *p + *t)
            .collect();
        let centred: Vec<DVec3> = (0..skinned.len())
            .map(|i| match self.centres[i] {
                Some(c) if !self.near[i].is_empty() => {
                    let (m, t, q) = &blends[i];
                    q.normalize() * (self.rest[i] - c) + *m * c + *t
                }
                _ => skinned[i],
            })
            .collect();
        let mut base: Vec<DVec3> = skinned
            .iter()
            .zip(&centred)
            .map(|(a, b)| (*a + *b) * 0.5)
            .collect();
        // The blended turns smooth as the surface does.
        let mut vector: Vec<DVec3> = blends.iter().map(|b| b.2.xyz()).collect();
        let mut scalar: Vec<DVec3> = blends.iter().map(|b| DVec3::splat(b.2.w)).collect();
        for _ in 0..SMOOTH {
            self.relax(&mut base);
            self.relax(&mut vector);
            self.relax(&mut scalar);
        }
        let mut targets: Vec<DVec3> = (0..skinned.len())
            .map(|i| {
                if self.near[i].is_empty() {
                    return skinned[i];
                }
                let q = DQuat::from_xyzw(vector[i].x, vector[i].y, vector[i].z, scalar[i].x);
                let laid = base[i] + q.normalize() * (self.rest[i] - smoothed[i]);
                centred[i].lerp(laid, flat[i])
            })
            .collect();
        settle(number, &pose, &mut targets);
        let positions: Vec<DVec3> = (0..skinned.len())
            .map(|i| {
                if keep[i] == 0.0 || self.near[i].is_empty() {
                    return DVec3::ZERO;
                }
                // Damped, so a nearly flat blend of turns never throws a
                // vertex far.
                let m = blends[i].0;
                let square = m.transpose() * m + DMat3::from_diagonal(DVec3::splat(0.005));
                let d = square.inverse() * (m.transpose() * (targets[i] - skinned[i])) * keep[i];
                if d.length() < LEAST { DVec3::ZERO } else { d }
            })
            .collect();
        // Normals are the bent surface's own, taken back to rest: at rest
        // the pushed surface lies folded, and its normals bend inside out.
        let bent: Vec<DVec3> = blends
            .iter()
            .zip(self.rest.iter().zip(&positions))
            .map(|((m, t, _), (p, d))| *m * (*p + *d) + *t)
            .collect();
        let normals = vertex_normals(&bent, self.faces.as_flattened())
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                if positions[i] == DVec3::ZERO {
                    return DVec3::ZERO;
                }
                // Skinning turns a normal by its matrix's cofactors, whose
                // inverse is the transpose but for its length.
                normalize(blends[i].0.transpose() * n) - self.normals[i]
            })
            .collect();
        Shape { positions, normals }
    }
}

/// The least turn from one direction to another.
fn swing(from: DVec3, to: DVec3) -> DQuat {
    DQuat::from_rotation_arc(from.normalize(), to.normalize())
}

fn about(axis: DVec3, angle: f64) -> DQuat {
    let v = axis.normalize() * sin(angle / 2.0);
    DQuat::from_xyzw(v.x, v.y, v.z, cos(angle / 2.0))
}

/// The shapes of a surface skinned to `bones`, and the joints that weigh
/// them. `open` are the vertices of its neckline, which no shape moves,
/// `thighs` the poses of a thigh to sample, and `settle` has the last word on
/// where each shape takes the rest.
pub(super) fn bends(
    bones: &[Bone],
    (rest, faces): (&[DVec3], &[[u32; 3]]),
    (joints, weights): (&[[u16; 4]], &[[f32; 4]]),
    open: &[usize],
    thighs: &[(f64, f64)],
    settle: Settle<'_>,
) -> Result<(Vec<Bend>, Vec<Shape>), String> {
    let shares = joints.iter().zip(weights).map(|(j, w)| {
        let mut sum: BTreeMap<usize, f64> = BTreeMap::new();
        for (j, w) in j.iter().zip(w).filter(|(_, w)| **w > 0.0) {
            *sum.entry(usize::from(*j)).or_default() += f64::from(*w);
        }
        sum.into_iter().collect()
    });
    let mut body = Skinned {
        rest,
        normals: vertex_normals(rest, faces.as_flattened()),
        faces,
        shares: shares.collect(),
        near: neighbours(rest.len(), faces),
        centres: Vec::new(),
        bones,
    };
    body.find_centres();
    let mut smoothed = rest.to_vec();
    for _ in 0..SMOOTH {
        body.relax(&mut smoothed);
    }
    let at = |name: &str| find(bones, name).map(|i| (i, bones[i].head));
    let mut flat = vec![0.0f64; rest.len()];
    for side in ["left", "right"] {
        for (joint, inner, outer) in [
            ("UpperArm", 0.15, 0.24),
            ("UpperLeg", 0.14, 0.24),
            ("LowerLeg", 0.10, 0.17),
            ("LowerArm", 0.05, 0.10),
        ] {
            let (_, head) = at(&format!("{side}{joint}"))?;
            for (f, p) in flat.iter_mut().zip(rest) {
                *f = f.max(1.0 - smooth((p.distance(head) - inner) / (outer - inner)));
            }
        }
    }
    let keep: Vec<f64> = rest
        .iter()
        .map(|p| {
            let d = open.iter().map(|&i| rest[i].distance_squared(*p));
            smooth(d.fold(f64::INFINITY, f64::min).sqrt() / 0.03)
        })
        .collect();
    let (mut out, mut shapes) = (Vec::new(), Vec::new());
    let mut add = |bone: usize, samples: Samples, poses: Vec<Turns>| {
        let first = shapes.len();
        let made = poses
            .iter()
            .enumerate()
            .map(|(k, t)| body.shape(t, &smoothed, (&flat, &keep), (first + k, settle)));
        shapes.extend(made);
        out.push(Bend {
            bone,
            first,
            samples,
        });
    };
    let hinge = [45.0, 85.0, 115.0, 135.0].map(to_radians);
    for (side, x) in [("left", 1.0), ("right", -1.0)] {
        let of = |joint: &str| at(&format!("{side}{joint}"));
        let (collar, _) = of("Shoulder")?;
        let ((arm, shoulder), (fore, elbow), (_, hand)) =
            (of("UpperArm")?, of("LowerArm")?, of("Hand")?);
        let ((thigh, hip), (shin, knee)) = (of("UpperLeg")?, of("LowerLeg")?);
        for (bone, axis) in [
            (fore, (hand - elbow).cross(DVec3::Z).normalize()),
            (shin, DVec3::X),
        ] {
            let poses = hinge.map(|a| vec![(bone, about(axis, a))]);
            let at = hinge.to_vec();
            add(bone, Samples::Angles { axis, at }, poses.to_vec());
        }
        let rest = (elbow - shoulder).normalize();
        // Degrees of lift from level and round to the front.
        let poses: Vec<Turns> = [
            (-85.0, 0.0),
            (0.0, 0.0),
            (50.0, 0.0),
            (85.0, 0.0),
            (-45.0, 90.0),
            (0.0, 90.0),
            (50.0, 80.0),
            (-60.0, -90.0),
        ]
        .map(|(lift, round)| {
            let (l, r) = (to_radians(lift), to_radians(round));
            let to = DVec3::new(x * cos(l) * cos(r), sin(l), cos(l) * sin(r));
            let whole = swing(rest, to);
            let (axis, angle) = shared_swing(rest.as_vec3(), Vec3::Y, to.as_vec3(), COLLARBONE);
            let by_collar = about(axis.as_dvec3(), f64::from(angle));
            vec![(collar, by_collar), (arm, by_collar.inverse() * whole)]
        })
        .to_vec();
        let at = poses.iter().map(|t| t[1].1 * rest).collect();
        add(arm, Samples::Directions { rest, at }, poses);
        let rest = (knee - hip).normalize();
        let at = thighs
            .iter()
            .map(|&(forward, out)| {
                let (f, o) = (to_radians(forward), to_radians(out));
                DVec3::new(x * sin(o), -cos(o) * cos(f), cos(o) * sin(f))
            })
            .collect::<Vec<_>>();
        let poses = at.iter().map(|d| vec![(thigh, swing(rest, *d))]).collect();
        add(thigh, Samples::Directions { rest, at }, poses);
    }
    Ok((out, shapes))
}
