//! What a hand does while a clip that says nothing of its fingers plays: it
//! rests, as a bind pose holds them straight and flat, which no one's hand
//! is, or it closes on what hangs in it.

use super::*;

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
/// A fist is closed on a thing in this many steps.
const STEPS: u32 = 48;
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
    radius: f32,
    /// From the wrist to the middle finger's knuckle.
    length: f32,
}

/// How far each bone of each finger turns from the bind pose, radians.
type Turns = [[f32; 3]; 5];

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
                let towards = if finger == 0 {
                    // The thumb closes across the palm, to the other fingers.
                    let across = at(base + 12).map_or(Vec3::ZERO, |little| little - at(first).unwrap());
                    (palm + across.normalize_or_zero()).normalize_or_zero()
                } else {
                    palm
                };
                let axis = ahead.cross(towards).try_normalize()?;
                let mut bones: Vec<Bone> = Vec::new();
                for b in first..first + 3 {
                    let Some(from) = at(b) else { break };
                    // The last bone has no next one: it goes on as the one
                    // before it.
                    let next = (b < first + 2).then(|| at(b + 1)).flatten();
                    let last = bones.last().map_or((Vec3::ZERO, 0.), |l| (l.to * TIP, l.bound));
                    let (to, bound) = next.map_or(last, |n| {
                        let d = n - from;
                        (d, og_core::math::atan2(d.dot(palm), d.dot(along)))
                    });
                    bones.push(Bone {
                        node: self.nodes[b],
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
                length: (middle - wrist).length(),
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
        self.posed(skeleton, rest, &self.at_ease())
    }

    fn posed(&self, skeleton: &SkeletonAsset, rest: &[Trs], turns: &Turns) -> Vec<(u32, Quat)> {
        let mut out = Vec::new();
        for (finger, turns) in self.fingers.iter().zip(turns) {
            let mut turned = 0.;
            for (b, &angle) in finger.iter().flat_map(|f| &f.bones).zip(turns) {
                let node = b.node as usize;
                let parent = parent_model(skeleton, rest, node).rotation;
                let by = turn(finger.as_ref().unwrap().axis, angle - turned);
                out.push((
                    b.node,
                    unit(parent.conjugate() * by * rest[node].rotation),
                ));
                turned = angle;
            }
        }
        out
    }

    /// The local rotations of the finger bones closed on `held`, triangles in
    /// model space with the hand at rest, `grip` of the way from at ease.
    /// Each finger closes until it meets it, a bone at a time from the hand
    /// out. `None` when fewer than two do: it is not in the hand's reach.
    pub fn closed_on(
        &self,
        skeleton: &SkeletonAsset,
        rest: &[Trs],
        held: &[[Vec3; 3]],
        grip: f32,
    ) -> Option<Vec<(u32, Quat)>> {
        let wrist = rest[self.node as usize].translation;
        let near = 2.5 * self.length;
        let (lo, hi) = (wrist - near, wrist + near);
        let held: Vec<[Vec3; 3]> = held
            .iter()
            .filter(|t| {
                let (a, b) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                a.cmple(hi).all() && b.cmpge(lo).all()
            })
            .copied()
            .collect();
        let ease = self.at_ease();
        let mut turns = ease;
        // Beads along the fingers already closed, which stop the thumb.
        let mut beads: Vec<Vec3> = Vec::new();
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
                // One that finds nothing closes as the others did.
                for (g, met) in met.iter().enumerate().skip(1).filter(|(_, m)| !**m) {
                    debug_assert!(!met);
                    turns[g] = sum.map(|s| s / count as f32);
                }
                for (g, turns) in turns.iter().enumerate().skip(1) {
                    beads.extend(self.beads(g, turns, 0).map(|b| b.1));
                }
            }
            let fist = if f == 0 { THUMB_FIST } else { FIST };
            let mut bent = [0f32; 3];
            let mut free = 0;
            for step in 0..=STEPS {
                let share = step as f32 / STEPS as f32;
                for k in free..3 {
                    bent[k] = share * fist[k].to_radians();
                }
                let mut angle = 0.;
                for (k, b) in finger.bones.iter().enumerate() {
                    angle += bent[k];
                    turns[f][k] = (angle - b.bound).max(0.);
                }
                let hit = self
                    .beads(f, &turns[f], free)
                    .filter(|(_, p)| {
                        let r = self.radius * self.radius;
                        held.iter().any(|t| on_triangle(*p, t).distance_squared(*p) < r)
                            || beads.iter().any(|b| b.distance_squared(*p) < 2.6 * r)
                    })
                    .map(|(k, _)| k)
                    .max();
                if let Some(k) = hit {
                    met[f] = true;
                    free = k + 1;
                }
                if free >= finger.bones.len() {
                    break;
                }
            }
            if f > 0 && met[f] {
                for k in 0..3 {
                    sum[k] += turns[f][k];
                }
            }
        }
        for (t, e) in turns.as_flattened_mut().iter_mut().zip(ease.as_flattened()) {
            *t = e + (*t - e) * grip;
        }
        Some(self.posed(skeleton, rest, &turns))
    }

    /// Points along finger `f` from bone `from` on, turned by `turns`, each
    /// with its bone. The root of the first lies in the palm.
    fn beads<'a>(
        &'a self,
        f: usize,
        turns: &[f32; 3],
        from: usize,
    ) -> impl Iterator<Item = (usize, Vec3)> + 'a {
        let mut out = Vec::new();
        if let Some(finger) = &self.fingers[f]
            && let Some(first) = finger.bones.first()
        {
            let mut at = first.at;
            for (k, b) in finger.bones.iter().enumerate() {
                let to = turn(finger.axis, turns[k]) * b.to;
                if k >= from {
                    let start = if k == 0 { 0.55 } else { 0.25 };
                    out.extend((0..4).map(|i| (k, at + to * (start + (1. - start) * i as f32 / 3.))));
                }
                at += to;
            }
        }
        out.into_iter()
    }
}

/// The point of a triangle nearest to `p`.
fn on_triangle(p: Vec3, &[a, b, c]: &[Vec3; 3]) -> Vec3 {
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
