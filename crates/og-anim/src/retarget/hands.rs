//! How a hand rests while a clip that says nothing of its fingers plays: a
//! bind pose holds them straight and flat, which no one's hand is.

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

impl HumanoidMap {
    /// The local rotations of the finger bones of the left and the right hand
    /// at ease, on a skeleton whose rest pose is `rest` in model space. A
    /// finger bound more closed than that stays as it is. Empty for a hand
    /// whose palm cannot be told.
    pub(crate) fn hands_at_ease(
        &self,
        skeleton: &SkeletonAsset,
        rest: &[Trs],
    ) -> [Vec<(u32, Quat)>; 2] {
        FINGERS.map(|base| {
            let mut out = Vec::new();
            let hand = parent_bone(base);
            let at = |b: usize| rest.get(self.nodes[b] as usize).map(|t| t.translation);
            let (Some(palm), Some(wrist), Some(middle)) =
                (self.palm(rest, hand), at(hand), at(base + 6))
            else {
                return out;
            };
            let along = (middle - wrist).normalize();
            // How much of the way a straight index finger has to close: a
            // hand bound closed keeps its thumb too.
            let mut open = 0.;
            for finger in [1, 2, 3, 4, 0] {
                let first = base + finger * 3;
                let bones = [first, first + 1, first + 2];
                let Some(Some(ahead)) = at(first)
                    .zip(at(first + 1))
                    .map(|(a, b)| (b - a).try_normalize())
                else {
                    continue;
                };
                let towards = if finger == 0 {
                    // The thumb closes across the palm, to the other fingers.
                    let across =
                        at(base + 12).map_or(Vec3::ZERO, |little| little - at(first).unwrap());
                    (palm + across.normalize_or_zero()).normalize_or_zero()
                } else {
                    palm
                };
                let Some(axis) = ahead.cross(towards).try_normalize() else {
                    continue;
                };
                let (mut turned, mut bound) = (0f32, 0f32);
                for (i, b) in bones.into_iter().enumerate() {
                    if self.nodes[b] == NONE {
                        break;
                    }
                    let node = self.nodes[b] as usize;
                    let turn = if finger == 0 {
                        THUMB[i].to_radians() * open
                    } else {
                        // The last bone has no next one: it goes on as the
                        // one before it.
                        if let Some(d) = bones.get(i + 1).and_then(|&n| at(n)) {
                            let d = d - rest[node].translation;
                            bound = og_core::math::atan2(d.dot(palm), d.dot(along));
                        }
                        (CLOSED[finger - 1][i].to_radians() - bound).max(0.)
                    };
                    if finger == 1 && i == 1 {
                        open = turn / CLOSED[0][1].to_radians();
                    }
                    let parent = parent_model(skeleton, rest, node).rotation;
                    let by = og_core::math::quat_from_axis_angle(axis, turn - turned);
                    out.push((
                        node as u32,
                        unit(parent.conjugate() * by * rest[node].rotation),
                    ));
                    turned = turn;
                }
            }
            out
        })
    }
}
