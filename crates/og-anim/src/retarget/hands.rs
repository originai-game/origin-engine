//! A hand's fingers: at ease while a clip that says nothing of them plays, as
//! a bind pose holds them straight and flat, which no one's hand is, and
//! closed on what hangs in it whatever plays.

use super::*;
use og_core::math::{BVec3, Mat4};
use std::sync::Arc;

/// How far the three joints of the index, middle, ring and little finger are
/// closed towards the palm, counted from the hand, in degrees: the hand of
/// someone who holds nothing closes a little more towards the little finger.
const CLOSED: [[f32; 3]; 4] = [
    [18., 46., 58.],
    [23., 54., 67.],
    [27., 60., 74.],
    [30., 64., 78.],
];
/// The same of the thumb, from where the bind pose has it: 0 at its root.
const THUMB: [f32; 3] = [0., 12., 26.];
/// How far each joint of a finger, and of the thumb, bends into a fist,
/// degrees.
const FIST: [f32; 3] = [85., 100., 65.];
const THUMB_FIST: [f32; 3] = [40., 45., 65.];
/// How far the thumb can open at its root, to get about a thick thing.
const THUMB_OPEN: f32 = 35.;
/// A fist is closed on a thing in this many steps.
const STEPS: u32 = 64;
/// A fingertip over the bone before it, in length.
const TIP: f32 = 0.85;

/// One finger bone of the rest pose.
#[derive(Clone, Copy)]
struct Bone {
    node: u32,
    /// Its joint, and from there to the next one, in model space.
    at: Vec3,
    to: Vec3,
    /// How far the bind pose has it closed, radians.
    bound: f32,
}

struct Finger {
    bones: Vec<Bone>,
    /// What it closes about.
    axis: Vec3,
}

/// A hand's fingers on a rest pose: the thumb, then from the index on.
pub(crate) struct Hand {
    pub node: u32,
    fingers: [Option<Finger>; 5],
    /// Half the way between two fingers: how thick one is.
    pub radius: f32,
}

/// Three corners.
type Triangle = [Vec3; 3];

/// How far each bone of each finger turns from the bind pose, radians.
type Turns = [[f32; 3]; 5];

impl Finger {
    /// How far its bones turn from the bind pose with its joints bent so far,
    /// counted from straight.
    fn bent(&self, bent: &[f32; 3]) -> [f32; 3] {
        let (mut angle, mut out) = (0., [0.; 3]);
        for (k, b) in self.bones.iter().enumerate() {
            angle += bent[k];
            out[k] = angle - b.bound;
        }
        out
    }
}

fn turn(axis: Vec3, angle: f32) -> Quat {
    og_core::math::quat_from_axis_angle(axis, angle)
}

impl HumanoidMap {
    /// The left and the right hand of a skeleton whose rest pose is `rest` in
    /// model space; `None` for one whose palm cannot be told.
    pub(crate) fn hands(&self, rest: &[Trs]) -> [Option<Hand>; 2] {
        FINGERS.map(|base| {
            let hand = parent_bone(base);
            let at = |b: usize| rest.get(self.nodes[b] as usize).map(|t| t.translation);
            let (palm, wrist, middle) = (self.palm(rest, hand)?, at(hand)?, at(base + 6)?);
            let along = (middle - wrist).normalize();
            let spread = at(base + 3)?.distance(at(base + 12)?);
            let fingers = std::array::from_fn(|finger| {
                let first = base + finger * 3;
                let ahead = (at(first + 1)? - at(first)?).try_normalize()?;
                let axis = if finger == 0 {
                    // The thumb closes across the palm, to the other fingers.
                    let across =
                        at(base + 12).map_or(Vec3::ZERO, |little| little - at(first).unwrap());
                    ahead.cross((palm + across.normalize_or_zero()).normalize_or_zero())
                } else {
                    // Across the palm, square to the finger: one bound closed
                    // points the way the palm faces, which tells no axis.
                    along.cross(palm).reject_from_normalized(ahead)
                }
                .try_normalize()?;
                let mut bones: Vec<Bone> = Vec::new();
                for (b, &node) in self.nodes.iter().enumerate().skip(first).take(3) {
                    let Some(from) = at(b) else { break };
                    // The last bone has no next one: it goes on as the one
                    // before it.
                    let next = (b < first + 2).then(|| at(b + 1)).flatten();
                    let last = bones
                        .last()
                        .map_or((Vec3::ZERO, 0.), |l| (l.to * TIP, l.bound));
                    let (to, bound) = next.map_or(last, |n| {
                        let d = n - from;
                        (d, og_core::math::atan2(d.dot(palm), d.dot(along)))
                    });
                    bones.push(Bone {
                        node,
                        at: from,
                        to,
                        bound: if finger == 0 { 0. } else { bound },
                    });
                }
                Some(Finger { bones, axis })
            });
            Some(Hand {
                node: self.nodes[hand],
                fingers,
                radius: spread / 6.,
            })
        })
    }
}

impl Hand {
    /// A finger bound more closed than one at ease stays as it is.
    fn at_ease(&self) -> Turns {
        let mut turns = Turns::default();
        // How much of the way a straight index finger has to close: a hand
        // bound closed keeps its thumb too.
        let mut open = 0.;
        for f in [1, 2, 3, 4, 0] {
            let Some(finger) = &self.fingers[f] else {
                continue;
            };
            for (i, b) in finger.bones.iter().enumerate() {
                turns[f][i] = if f == 0 {
                    THUMB[i].to_radians() * open
                } else {
                    (CLOSED[f - 1][i].to_radians() - b.bound).max(0.)
                };
            }
            if f == 1 {
                open = turns[1][1] / CLOSED[0][1].to_radians();
            }
        }
        turns
    }

    /// The local rotations of the finger bones at ease.
    pub fn ease(&self, skeleton: &SkeletonAsset, rest: &[Trs]) -> Vec<(u32, Quat)> {
        self.posed(skeleton, rest, &self.at_ease(), None)
    }

    fn posed(
        &self,
        skeleton: &SkeletonAsset,
        rest: &[Trs],
        turns: &Turns,
        thumb: Option<Vec3>,
    ) -> Vec<(u32, Quat)> {
        let mut out = Vec::new();
        let mut thumb = thumb;
        for (finger, turns) in self.fingers.iter().zip(turns) {
            let about = thumb.take();
            let mut turned = 0.;
            for (b, &angle) in finger.iter().flat_map(|f| &f.bones).zip(turns) {
                let node = b.node as usize;
                let parent = parent_model(skeleton, rest, node).rotation;
                let by = turn(
                    about.unwrap_or(finger.as_ref().unwrap().axis),
                    angle - turned,
                );
                out.push((b.node, unit(parent.conjugate() * by * rest[node].rotation)));
                turned = angle;
            }
        }
        out
    }

    /// The local rotations of the finger bones closed on `held`: triangles,
    /// and where they are in model space with the hand at rest. Each finger
    /// closes until it meets it, a bone at a time from the hand out. `None`
    /// when fewer than two do: it is not in the hand's reach.
    pub fn closed_on(
        &self,
        skeleton: &SkeletonAsset,
        rest: &[Trs],
        held: &[(Arc<Vec<Triangle>>, Mat4)],
    ) -> Option<Vec<(u32, Quat)>> {
        let held = self.in_reach(held);
        if held.is_empty() {
            return None;
        }
        let ease = self.at_ease();
        let mut turns = ease;
        // Beads along the fingers already closed, which stop the thumb.
        let mut beads: Vec<Vec3> = Vec::new();
        let mut thumb = None;
        let (mut met, mut sum) = ([false; 5], [0f32; 3]);
        for f in [1, 2, 3, 4, 0] {
            let Some(finger) = &self.fingers[f] else {
                continue;
            };
            if f == 0 {
                let count = met.iter().filter(|m| **m).count();
                if count < 2 {
                    return None;
                }
                for g in 1..5 {
                    // One that meets nothing closes as the others did.
                    if let (false, Some(finger)) = (met[g], &self.fingers[g]) {
                        turns[g] = finger.bent(&sum.map(|s| s / count as f32));
                    }
                    beads.extend(self.beads(g, &turns[g], 0, None).map(|b| b.1));
                }
            }
            // The thumb closes to the first two of them.
            if f == 0
                && let Some(b) = finger.bones.first()
            {
                let to = beads[..beads.len() / 2].iter().sum::<Vec3>() / (beads.len() / 2) as f32;
                thumb = b.to.cross(to - b.at - b.to).try_normalize();
            }
            let about = thumb;
            // A finger's points go round its axis, each in a plane of its own:
            // it meets nothing outside those. Each triangle has the ball about
            // it, which is quick to tell from the nearest.
            let axis = about.unwrap_or(finger.axis);
            let (lo, hi) = (self.beads(f, &[0.; 3], 0, about))
                .map(|(_, p)| p.dot(axis))
                .fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d), b.max(d)));
            let near: Vec<(Vec3, f32, &Triangle)> = (held.iter())
                .filter(|t| {
                    let d = t.map(|p| p.dot(axis));
                    d[0].min(d[1]).min(d[2]) < hi + self.radius
                        && d[0].max(d[1]).max(d[2]) > lo - self.radius
                })
                .map(|t| {
                    let middle = (t[0] + t[1] + t[2]) / 3.;
                    (
                        middle,
                        t.map(|p| p.distance(middle)).into_iter().fold(0., f32::max),
                        t,
                    )
                })
                .collect();
            // How far each bone from `free` on is from meeting something.
            let gaps = |bent: &[f32; 3], free: usize| {
                let mut gaps = [f32::MAX; 3];
                for (k, p) in self.beads(f, &finger.bent(bent), free, about) {
                    let mut held = f32::MAX;
                    for (middle, round, t) in &near {
                        let far = held + round;
                        if middle.distance_squared(p) < far * far {
                            held = held.min(on_triangle(p, t).distance(p));
                        }
                    }
                    let own = beads.iter().map(|b| b.distance_squared(p));
                    gaps[k] = gaps[k]
                        .min(held - self.radius)
                        .min(own.fold(f32::MAX, f32::min).sqrt() - 1.6 * self.radius);
                }
                gaps
            };
            let fist = if f == 0 { THUMB_FIST } else { FIST };
            let mut open = 0.;
            while f == 0
                && open < THUMB_OPEN
                && (gaps(&[-open.to_radians(), 0., 0.], 0).iter()).any(|g| *g < 0.)
            {
                open += 2.5;
            }
            let opened = [open, 0., 0.];
            // From straight. What it is in there (the board of a shield it
            // grips by a bar) it has to be clear of before it can meet it.
            let (mut bent, mut free, mut clear) = ([0f32; 3], 0, [false; 3]);
            let mut step = 0;
            while step <= STEPS && free < finger.bones.len() {
                for k in free..3 {
                    let share = step as f32 / STEPS as f32;
                    bent[k] = (share * (fist[k] + opened[k]) - opened[k]).to_radians();
                }
                let gaps = gaps(&bent, free);
                let from = free;
                for k in from..3 {
                    if gaps[k] >= 0. {
                        clear[k] = true;
                    } else if clear[k] {
                        met[f] = true;
                        free = k + 1;
                    }
                }
                // No bone meets anything before it has gone as far as its gap.
                let mut skip = STEPS as f32;
                for (k, gap) in gaps.iter().enumerate().take(finger.bones.len()).skip(free) {
                    let (mut long, mut speed) = (0., 0.);
                    for j in (free..=k).rev() {
                        long += finger.bones[j].to.length();
                        speed += long * (fist[j] + opened[j]).to_radians() / STEPS as f32;
                    }
                    skip = skip.min(gap / speed);
                }
                step += 1 + skip.max(0.) as u32;
            }
            turns[f] = if met[f] { finger.bent(&bent) } else { ease[f] };
            if met[f] && f > 0 {
                for k in 0..3 {
                    sum[k] += bent[k];
                }
            }
        }
        Some(self.posed(skeleton, rest, &turns, thumb))
    }

    /// What of `held` the fingers can reach, in model space.
    fn in_reach(&self, held: &[(Arc<Vec<Triangle>>, Mat4)]) -> Vec<Triangle> {
        let reach = |f: &Finger| {
            let long = f.bones.iter().map(|b| b.to.length()).sum::<f32>() + self.radius;
            f.bones.first().map(|b| (b.at - long, b.at + long))
        };
        let (lo, hi) = (self.fingers.iter().flatten().filter_map(reach))
            .fold((Vec3::MAX, Vec3::MIN), |(a, b), (lo, hi)| {
                (a.min(lo), b.max(hi))
            });
        let touches = |t: &Triangle, lo: Vec3, hi: Vec3| {
            t[0].min(t[1]).min(t[2]).cmple(hi).all() && t[0].max(t[1]).max(t[2]).cmpge(lo).all()
        };
        let mut out = Vec::new();
        for (surface, place) in held {
            // The box about the hand, in the surface's own frame.
            let back = place.inverse();
            let (a, b) = (0..8)
                .map(|i| {
                    let side = |bit: u32| i >> bit & 1 == 1;
                    back.transform_point3(Vec3::select(
                        BVec3::new(side(0), side(1), side(2)),
                        hi,
                        lo,
                    ))
                })
                .fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            out.extend(
                (surface.iter().filter(|t| touches(t, a, b)))
                    .map(|t| t.map(|p| place.transform_point3(p)))
                    .filter(|t| touches(t, lo, hi)),
            );
        }
        out
    }

    /// Points along finger `f` from bone `from` on, turned by `turns`, each
    /// with its bone. The root of the first lies in the palm.
    /// They turn about the finger's own axis, or `about`.
    fn beads<'a>(
        &'a self,
        f: usize,
        turns: &[f32; 3],
        from: usize,
        about: Option<Vec3>,
    ) -> impl Iterator<Item = (usize, Vec3)> + 'a {
        let mut out = Vec::new();
        if let Some(finger) = &self.fingers[f]
            && let Some(first) = finger.bones.first()
        {
            let about = about.unwrap_or(finger.axis);
            let mut at = first.at;
            for (k, b) in finger.bones.iter().enumerate() {
                let to = turn(about, turns[k]) * b.to;
                if k >= from {
                    let start = if k == 0 { 0.55 } else { 0.25 };
                    out.extend(
                        (0..4).map(|i| (k, at + to * (start + (1. - start) * i as f32 / 3.))),
                    );
                }
                at += to;
            }
        }
        out.into_iter()
    }
}

/// The point of a triangle nearest to `p`.
fn on_triangle(p: Vec3, &[a, b, c]: &Triangle) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0. && d2 <= 0. {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0. && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && d4 - d3 >= 0. && d5 - d6 >= 0. {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let sum = va + vb + vc;
    if sum <= 0. {
        return a;
    }
    a + ab * (vb / sum) + ac * (vc / sum)
}
