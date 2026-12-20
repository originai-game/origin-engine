//! A family skeleton's pose composed for drawing, the same for a humanoid
//! and a quadruped: clips layered over the base motion on part of the body
//! ([`Mask`], [`layer`]), a change of source carried through without a
//! jump ([`Inertia`]), and the feet fitted to the ground under them
//! ([`Footing`]).
//!
//! A [`Pose`] is in the character's frame (the ground under it at the
//! origin, facing +Z): the root's position and each joint's rotation in
//! its parent's frame (the root's in the character's). Everything here is
//! presentation and uses og-core's math, so a host draws the same bits.

use og_core::glam::{Quat, Vec3};
use og_core::math::{acos, atan2, exp, quat_from_axis_angle, quat_from_rotation_arc, quat_slerp};

use super::file::{Leg, Skeleton};
use super::retarget::quat;

/// A pose of a family skeleton in the character's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// The root joint's position, m.
    pub root: Vec3,
    /// Each joint's rotation in its parent's frame; the root's in the character's.
    pub local: Vec<Quat>,
}

impl Pose {
    /// The skeleton at rest, its root over the origin.
    pub fn rest(s: &Skeleton) -> Pose {
        Pose {
            root: Vec3::from_array(s.offsets[0]),
            local: s.rest.iter().map(quat).collect(),
        }
    }

    /// The pose whose joints are at `rot` (in the character's frame), its
    /// root at `root`.
    pub fn from_model(s: &Skeleton, root: Vec3, rot: &[Quat]) -> Pose {
        let local = (0..s.len())
            .map(|j| match s.parents[j] {
                -1 => rot[j],
                p => (rot[p as usize].conjugate() * rot[j]).normalize(),
            })
            .collect();
        Pose { root, local }
    }

    /// Forward kinematics: each joint's position and rotation in the
    /// character's frame.
    pub fn model(&self, s: &Skeleton) -> (Vec<Vec3>, Vec<Quat>) {
        let n = s.len();
        let mut pos = vec![Vec3::ZERO; n];
        let mut rot = vec![Quat::IDENTITY; n];
        for j in 0..n {
            match s.parents[j] {
                -1 => (pos[j], rot[j]) = (self.root, self.local[j]),
                p => {
                    let p = p as usize;
                    rot[j] = (rot[p] * self.local[j]).normalize();
                    pos[j] = pos[p] + rot[p] * Vec3::from_array(s.offsets[j]);
                }
            }
        }
        (pos, rot)
    }
}

/// How much of a layer each joint takes, 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask(pub Vec<f32>);

impl Mask {
    /// Joints named in `names` take the layer with their whole subtree; a
    /// name written `-Neck` takes its subtree out again. The nearest named
    /// joint at or above a joint decides it. No names: every joint but the
    /// root.
    pub fn new(s: &Skeleton, names: &[String]) -> Result<Mask, String> {
        if names.is_empty() {
            return Ok(Mask(
                (0..s.len())
                    .map(|j| if j == 0 { 0.0 } else { 1.0 })
                    .collect(),
            ));
        }
        let mut named: Vec<Option<f32>> = vec![None; s.len()];
        for n in names {
            let (name, w) = match n.strip_prefix('-') {
                Some(rest) => (rest, 0.0),
                None => (n.as_str(), 1.0),
            };
            let j = s.joint(name).ok_or_else(|| {
                format!("mask names '{name}', which is not a joint of the skeleton")
            })?;
            named[j] = Some(w);
        }
        let mut w = vec![0.0; s.len()];
        for j in 0..s.len() {
            w[j] = match (named[j], s.parents[j]) {
                (Some(v), _) => v,
                (None, -1) => 0.0,
                (None, p) => w[p as usize],
            };
        }
        Ok(Mask(w))
    }
}

/// Layers `over` onto `base` where `mask` says, at `weight`: in place of
/// the base's rotations, or, with `reference` (the layer's own neutral
/// pose), as each joint's turn from that reference added to the base's.
/// The base's root position is kept.
pub fn layer(base: &mut Pose, over: &Pose, mask: &Mask, weight: f32, reference: Option<&Pose>) {
    let weight = weight.clamp(0.0, 1.0);
    for j in 0..base.local.len() {
        let w = mask.0[j] * weight;
        if w <= 0.0 {
            continue;
        }
        base.local[j] = match reference {
            None => quat_slerp(base.local[j], over.local[j], w),
            Some(r) => {
                let delta = (r.local[j].conjugate() * over.local[j]).normalize();
                base.local[j] * quat_slerp(Quat::IDENTITY, delta, w)
            }
        }
        .normalize();
    }
}

/// The rotation as a vector along its axis, as long as its angle (the
/// shorter way round).
fn log(q: Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let v = Vec3::new(q.x, q.y, q.z);
    let s = v.length();
    if s < 1e-7 {
        return v * 2.0;
    }
    v * (2.0 * atan2(s, q.w) / s)
}

/// The rotation [`log`] gives `v` for.
fn exp_q(v: Vec3) -> Quat {
    let a = v.length();
    if a < 1e-7 {
        return Quat::from_xyzw(v.x * 0.5, v.y * 0.5, v.z * 0.5, 1.0).normalize();
    }
    quat_from_axis_angle(v / a, a)
}

/// Inertialisation: when the pose's source changes (a clip cut short, a
/// layer dropped, a new family), the drawn pose goes on from where it was
/// heading and settles onto the new source, a critically damped spring of
/// the given half-life per joint, with no jump in any joint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inertia {
    /// The root's offset and its velocity.
    root: (Vec3, Vec3),
    /// Per joint, the rotation offset (as [`log`]) and its velocity.
    rot: Vec<(Vec3, Vec3)>,
    /// The last two poses drawn and the time between them.
    last: Option<(Pose, Option<Pose>, f32)>,
}

/// One step of a critically damped spring towards 0 (Holden's exact form).
fn spring(x: Vec3, v: Vec3, halflife: f32, dt: f32) -> (Vec3, Vec3) {
    let y = 2.0 * core::f32::consts::LN_2 / halflife.max(1e-4);
    let j = v + x * y;
    let e = exp(-y * dt);
    (e * (x + j * dt), e * (v - j * (y * dt)))
}

impl Inertia {
    /// The offset left, its largest joint's angle, rad (0: settled).
    pub fn remaining(&self) -> f32 {
        self.rot.iter().map(|(x, _)| x.length()).fold(0.0, f32::max)
    }

    /// Draws `src`, `dt` after the last pose: with `cut`, the source has
    /// changed since then and the offsets start again from the last pose
    /// carried on at its velocity; otherwise they decay.
    pub fn apply(&mut self, src: &mut Pose, dt: f32, halflife: f32, cut: bool) {
        let n = src.local.len();
        if self.rot.len() != n {
            self.rot = vec![(Vec3::ZERO, Vec3::ZERO); n];
            self.root = (Vec3::ZERO, Vec3::ZERO);
            if self.last.as_ref().is_some_and(|(l, ..)| l.local.len() != n) {
                self.last = None;
            }
        }
        if cut && let Some((last, before, gap)) = &self.last {
            // Where the last pose was heading, now.
            let k = if *gap > 0.0 { dt / gap } else { 0.0 };
            let (root_v, turns): (Vec3, Vec<Vec3>) = match before {
                Some(b) => (
                    (last.root - b.root) * k,
                    (0..n)
                        .map(|j| log(last.local[j] * b.local[j].conjugate()) * k)
                        .collect(),
                ),
                None => (Vec3::ZERO, vec![Vec3::ZERO; n]),
            };
            self.root = (last.root + root_v - src.root, Vec3::ZERO);
            for j in 0..n {
                let ahead = exp_q(turns[j]) * last.local[j];
                self.rot[j] = (log(ahead * src.local[j].conjugate()), Vec3::ZERO);
            }
        } else if dt > 0.0 {
            self.root = spring(self.root.0, self.root.1, halflife, dt);
            for r in &mut self.rot {
                *r = spring(r.0, r.1, halflife, dt);
            }
        }
        src.root += self.root.0;
        for j in 0..n {
            if self.rot[j].0 != Vec3::ZERO {
                src.local[j] = (exp_q(self.rot[j].0) * src.local[j]).normalize();
            }
        }
        let before = self.last.take().map(|(l, ..)| l);
        self.last = Some((src.clone(), before, dt));
    }
}

/// The feet fitted to the ground: per leg the ground's height under its
/// foot and the hips' drop, both eased between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Footing {
    feet: Vec<f32>,
    hips: f32,
    /// The ground's height under each foot and its normal as last fitted.
    pub ground: Vec<(f32, Vec3)>,
}

/// How fast the fitted heights follow the ground, half-life s.
const FOOTING_HALFLIFE: f32 = 0.05;

/// The two-bone rotations (in the character's frame) that put `ankle` on
/// `target`, the knee turning in the plane it bends in now.
fn two_bone(
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    target: Vec3,
    upper: Quat,
    lower: Quat,
) -> (Quat, Quat) {
    let (l1, l2) = ((knee - hip).length(), (ankle - knee).length());
    let to = target - hip;
    let d = to
        .length()
        .clamp((l1 - l2).abs() + 1e-3, (l1 + l2) * 0.999)
        .max(1e-4);
    let dir = to.normalize_or(Vec3::NEG_Y);
    let target = hip + dir * d;
    // The bend's side: the knee's offset off the hip–ankle line.
    let axis = (ankle - hip).normalize_or(Vec3::NEG_Y);
    let mut pole = (knee - hip) - axis * (knee - hip).dot(axis);
    if pole.length_squared() < 1e-8 {
        pole = upper * Vec3::Z;
    }
    let mut side = pole - dir * pole.dot(dir);
    if side.length_squared() < 1e-8 {
        side = dir.any_orthonormal_vector();
    }
    let side = side.normalize();
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let a = acos(cos_a);
    let (s, c) = og_core::math::sin_cos(a);
    let new_knee = hip + (dir * c + side * s) * l1;
    let turn_upper = quat_from_rotation_arc(
        (knee - hip).normalize_or(Vec3::Y),
        (new_knee - hip).normalize(),
    );
    let shin = turn_upper * (ankle - knee);
    let turn_lower = quat_from_rotation_arc(
        shin.normalize_or(Vec3::Y),
        (target - new_knee).normalize_or(Vec3::Y),
    );
    (
        (turn_upper * upper).normalize(),
        (turn_lower * turn_upper * lower).normalize(),
    )
}

impl Footing {
    /// Fits `pose` (its feet on the flat ground at height 0) to the ground
    /// `ground` gives under a point of the character's frame (its height
    /// over the character's origin and its normal; `None` where there is
    /// none, taken as flat). Each leg reaches down or up by the ground's
    /// height under its foot, the hips drop to the lowest foot's, and with
    /// `align` a planted foot (its contacts over half) tilts with the ground.
    pub fn fit(
        &mut self,
        (s, legs): (&Skeleton, &[Leg]),
        pose: &mut Pose,
        contacts: &[f32],
        ground: &dyn Fn(Vec3) -> Option<(f32, Vec3)>,
        dt: f32,
        align: bool,
    ) {
        if legs.is_empty() {
            return;
        }
        let (pos, mut rot) = pose.model(s);
        let first = self.feet.len() != legs.len();
        if first {
            self.feet = vec![0.0; legs.len()];
        }
        let ease = if first || dt <= 0.0 {
            1.0
        } else {
            1.0 - exp(-core::f32::consts::LN_2 * dt / FOOTING_HALFLIFE)
        };
        self.ground.clear();
        let leg_span = |l: &Leg| {
            (pos[l.lower] - pos[l.upper]).length() + (pos[l.foot] - pos[l.lower]).length()
        };
        let mut lowest = f32::INFINITY;
        let mut reach = f32::INFINITY;
        for (i, l) in legs.iter().enumerate() {
            let (h, normal) = ground(pos[l.foot]).unwrap_or((0.0, Vec3::Y));
            self.ground.push((h, normal));
            self.feet[i] += (h - self.feet[i]) * ease;
            lowest = lowest.min(self.feet[i]);
            reach = reach.min(leg_span(l));
        }
        let drop = lowest.clamp(-0.5 * reach, 0.5 * reach);
        self.hips += (drop - self.hips) * ease;
        pose.root.y += self.hips;
        let hips = Vec3::Y * self.hips;
        for (i, l) in legs.iter().enumerate() {
            let n = self.ground[i].1.normalize_or(Vec3::Y);
            let planted = l
                .contacts
                .iter()
                .map(|&c| contacts.get(c).copied().unwrap_or(0.0))
                .fold(0.0, f32::max);
            let tilt = align && planted > 0.5 && n.y < 1.0 - 1e-6;
            // A leg with nothing to reach (flat ground under it and the hips)
            // keeps its pose: the reach clamp would bend a straight knee.
            if (self.feet[i] - self.hips).abs() < 1e-4 && !tilt {
                continue;
            }
            let (hip, knee, ankle) = (pos[l.upper] + hips, pos[l.lower] + hips, pos[l.foot] + hips);
            let target = pos[l.foot] + Vec3::Y * self.feet[i];
            let (upper, lower) = two_bone(hip, knee, ankle, target, rot[l.upper], rot[l.lower]);
            let foot_local = (rot[l.lower].conjugate() * rot[l.foot]).normalize();
            rot[l.upper] = upper;
            rot[l.lower] = lower;
            rot[l.foot] = (lower * foot_local).normalize();
            if tilt {
                let tilt = quat_slerp(
                    Quat::IDENTITY,
                    quat_from_rotation_arc(Vec3::Y, n),
                    ((planted - 0.5) * 2.0).min(1.0),
                );
                rot[l.foot] = (tilt * rot[l.foot]).normalize();
            }
            for j in [l.upper, l.lower, l.foot] {
                let p = s.parents[j];
                pose.local[j] = if p < 0 {
                    rot[j]
                } else {
                    (rot[p as usize].conjugate() * rot[j]).normalize()
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A biped's legs: a root, two hips, knees and ankles, 1 m up.
    fn biped() -> (Skeleton, Vec<Leg>) {
        let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let s = Skeleton {
            names: [
                "root", "hip.L", "knee.L", "foot.L", "hip.R", "knee.R", "foot.R", "spine", "head",
            ]
            .map(String::from)
            .to_vec(),
            parents: vec![-1, 0, 1, 2, 0, 4, 5, 0, 7],
            offsets: vec![
                [0.0, 1.0, 0.0],
                [0.1, 0.0, 0.0],
                [0.0, -0.5, 0.02],
                [0.0, -0.45, 0.0],
                [-0.1, 0.0, 0.0],
                [0.0, -0.5, 0.02],
                [0.0, -0.45, 0.0],
                [0.0, 0.3, 0.0],
                [0.0, 0.3, 0.0],
            ],
            rest: vec![id; 9],
        };
        let legs = vec![
            Leg {
                upper: 1,
                lower: 2,
                foot: 3,
                toe: -1,
                contacts: vec![0],
            },
            Leg {
                upper: 4,
                lower: 5,
                foot: 6,
                toe: -1,
                contacts: vec![1],
            },
        ];
        (s, legs)
    }

    #[test]
    fn a_mask_takes_named_subtrees_and_gives_back_the_excluded() {
        let (s, _) = biped();
        let m = Mask::new(&s, &["spine".into(), "-head".into()]).unwrap();
        assert_eq!(m.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let all = Mask::new(&s, &[]).unwrap();
        assert_eq!(all.0[0], 0.0);
        assert!(all.0[1..].iter().all(|&w| w == 1.0));
        assert!(Mask::new(&s, &["tail".into()]).is_err());
    }

    #[test]
    fn a_layer_changes_only_its_mask_and_an_additive_one_adds_its_turn() {
        let (s, _) = biped();
        let base = Pose::rest(&s);
        let mut over = Pose::rest(&s);
        let bend = quat_from_axis_angle(Vec3::X, 0.6);
        over.local.iter_mut().for_each(|q| *q = bend);
        let mask = Mask::new(&s, &["spine".into()]).unwrap();
        let mut out = base.clone();
        layer(&mut out, &over, &mask, 0.5, None);
        assert_eq!(
            out.local[1], base.local[1],
            "a leg outside the mask keeps the base"
        );
        let half = quat_from_axis_angle(Vec3::X, 0.3);
        assert!(
            out.local[7].angle_between(half) < 1e-4,
            "half way at weight 0.5"
        );
        // Additive: the layer's turn from its reference rides on a base that is already turned.
        let mut turned = base.clone();
        turned.local[8] = quat_from_axis_angle(Vec3::Y, 0.4);
        let mut reference = Pose::rest(&s);
        reference.local[8] = quat_from_axis_angle(Vec3::X, 0.1);
        layer(&mut turned, &over, &mask, 1.0, Some(&reference));
        let want = quat_from_axis_angle(Vec3::Y, 0.4) * quat_from_axis_angle(Vec3::X, 0.5);
        assert!(turned.local[8].angle_between(want) < 1e-4);
    }

    #[test]
    fn a_cut_carries_the_pose_on_without_a_jump_and_settles_on_the_new_source() {
        let (s, _) = biped();
        let mut inertia = Inertia::default();
        let dt = 1.0 / 30.0;
        // The old source swings the knee at 3 rad/s; then the new one holds it at -0.8.
        let mut drawn = Vec::new();
        for f in 0..6 {
            let mut p = Pose::rest(&s);
            p.local[2] = quat_from_axis_angle(Vec3::X, 3.0 * dt * f as f32);
            inertia.apply(&mut p, dt, 0.1, false);
            drawn.push(p.local[2]);
        }
        let mut angles = Vec::new();
        for f in 0..30 {
            let mut p = Pose::rest(&s);
            p.local[2] = quat_from_axis_angle(Vec3::X, -0.8);
            inertia.apply(&mut p, dt, 0.1, f == 0);
            angles.push(p.local[2]);
        }
        // The first frame after the cut is where the swing was heading, not the new source.
        let want = quat_from_axis_angle(Vec3::X, 3.0 * dt * 6.0);
        assert!(angles[0].angle_between(want) < 1e-4, "{:?}", angles[0]);
        let steps: Vec<f32> = angles
            .windows(2)
            .map(|w| w[0].angle_between(w[1]))
            .collect();
        let jump =
            quat_from_axis_angle(Vec3::X, 0.6).angle_between(quat_from_axis_angle(Vec3::X, -0.8));
        assert!(
            steps.iter().all(|&d| d < 0.3 * jump),
            "no frame jumps: {steps:?}"
        );
        assert!(
            angles[29].angle_between(quat_from_axis_angle(Vec3::X, -0.8)) < 2e-3,
            "settled after 1 s"
        );
        assert!(inertia.remaining() < 2e-3);
    }

    #[test]
    fn feet_reach_a_step_and_the_hips_drop_for_the_lower_one() {
        let (s, legs) = biped();
        // The left foot over a 0.12 m step, the right over a 0.1 m dip.
        let ground = |p: Vec3| Some((if p.x > 0.0 { 0.12 } else { -0.1 }, Vec3::Y));
        let mut f = Footing::default();
        let mut pose = Pose::rest(&s);
        // A bent knee, as a standing pose has.
        for k in [2, 5] {
            pose.local[k] = quat_from_axis_angle(Vec3::X, 0.3);
            pose.local[k + 1] = quat_from_axis_angle(Vec3::X, -0.3);
        }
        let (before, _) = pose.model(&s);
        f.fit(
            (&s, &legs),
            &mut pose,
            &[1.0, 1.0],
            &ground,
            1.0 / 30.0,
            true,
        );
        let (after, _) = pose.model(&s);
        assert!(
            (after[3].y - (before[3].y + 0.12)).abs() < 2e-3,
            "left foot on the step: {}",
            after[3].y
        );
        assert!(
            (after[6].y - (before[6].y - 0.1)).abs() < 2e-3,
            "right foot in the dip: {}",
            after[6].y
        );
        assert!(
            (after[0].y - (before[0].y - 0.1)).abs() < 1e-5,
            "the hips drop by the dip"
        );
        for a in [3, 6] {
            assert!(
                (after[a].x - before[a].x).abs() < 0.02 && (after[a].z - before[a].z).abs() < 0.05,
                "foot {a} stays under itself"
            );
        }
        // Bone lengths kept.
        for j in 1..s.len() {
            let p = s.parents[j] as usize;
            let want = Vec3::from_array(s.offsets[j]).length();
            assert!(((after[j] - after[p]).length() - want).abs() < 1e-4);
        }
    }
}
