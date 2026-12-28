//! Inverse kinematics and constraints on a pose: the analytic two-bone
//! solver, FABRIK, the look-at (aim) constraint and joint limits. The IK
//! solvers find new model-space joint positions for a parent-linked chain
//! and then turn each joint (root to tip) by the shortest arc onto them;
//! only local rotations change, so bone lengths are kept exactly. A joint
//! with an [`JointLimit`] is clamped as it is turned.

use crate::asset::{NONE, SkeletonAsset};
use crate::schema::{JointLimit, LookAt};
use crate::scratch::AnimScratch;
use crate::xform::{Trs, nlerp, rotation_arc, unit};
use og_core::glam::{Quat, Vec3};
use og_core::math::{atan2, sin_cos};

/// Carry the bend plane to the new reach axis. Projecting the old thigh
/// directly onto that axis turns a sideways ankle adjustment into knee roll.
pub(crate) fn bend_hint([root, middle, tip]: [Vec3; 3], reach: Vec3) -> Vec3 {
    let axis = (tip - root).normalize_or_zero();
    let upper = middle - root;
    let bend = upper - axis * upper.dot(axis);
    if bend.length_squared() <= 1e-10 * upper.length_squared() {
        // A straight chain has no plane. Preserve the existing solver fallback.
        upper
    } else {
        rotation_arc(axis, reach) * bend
    }
}

/// Signed pelvis drop to keep a planted ankle reachable. The hip can move
/// only along the support axis; if the ankle lies beyond even a horizontal
/// leg, put the hip level with it. Negative values leave room to rise.
/// `to_hip` and `reach` are in model units. For an upright skeleton use
/// the horizontal components directly to avoid cancellation near extension.
pub fn support_drop(to_hip: Vec3, reach: f32, up: Vec3) -> f32 {
    let height = to_hip.dot(up);
    let remaining_squared = if up == Vec3::Y {
        reach * reach - to_hip.with_y(0.).length_squared()
    } else {
        reach * reach - to_hip.length_squared() + height * height
    };
    height - remaining_squared.max(0.).sqrt()
}

/// What a solve did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IkResult {
    /// Tip distance to the target after solving (model units).
    pub error: f32,
    /// The target was within the chain's reach.
    pub reachable: bool,
}

/// The chain of `bones` bones ending at `tip`, from its first joint to the
/// tip (`bones + 1` nodes), or `None` when the hierarchy is too short.
pub fn chain(skeleton: &SkeletonAsset, tip: u32, bones: u32) -> Option<Vec<u32>> {
    let mut nodes = vec![tip];
    let mut n = tip;
    for _ in 0..bones {
        let p = skeleton.nodes.get(n as usize)?.parent;
        if p == NONE {
            return None;
        }
        nodes.push(p);
        n = p;
    }
    nodes.reverse();
    Some(nodes)
}

/// The limit of chain position `i` (`limits` is aligned with the chain, or
/// empty for none).
fn limit_at(limits: &[Option<JointLimit>], i: usize) -> Option<&JointLimit> {
    limits.get(i).and_then(Option::as_ref)
}

impl JointLimit {
    /// `local`, a local rotation of the joint whose rest local rotation is
    /// `rest`, turned back inside the limit: its rotation from rest split
    /// into a swing of `axis` and a twist about it, the swing's angle held
    /// within `swing` and the twist within `twistMin..=twistMax`. Returned
    /// unchanged (bit for bit) when already inside.
    pub fn clamp(&self, rest: Quat, local: Quat) -> Quat {
        let len = self.axis.length();
        if len < 1e-12 || !len.is_finite() {
            return local;
        }
        let a = self.axis / len;
        let mut q = unit(rest.conjugate() * local);
        if q.w < 0.0 {
            q = -q;
        }
        let v = Vec3::new(q.x, q.y, q.z);
        let p = a * v.dot(a);
        let twist = Quat::from_xyzw(p.x, p.y, p.z, q.w);
        let twist = if twist.length_squared() > 1e-12 {
            unit(twist)
        } else {
            Quat::IDENTITY
        };
        let mut swing = unit(q * twist.conjugate());
        if swing.w < 0.0 {
            swing = -swing;
        }
        let theta = 2.0 * atan2(Vec3::new(twist.x, twist.y, twist.z).dot(a), twist.w);
        let sv = Vec3::new(swing.x, swing.y, swing.z);
        let s_len = sv.length();
        let phi = 2.0 * atan2(s_len, swing.w);
        let (lo, hi) = if self.twist_min <= self.twist_max {
            (self.twist_min, self.twist_max)
        } else {
            (self.twist_max, self.twist_min)
        };
        let theta_c = theta.clamp(lo, hi);
        let phi_c = phi.min(self.swing.max(0.0));
        if theta_c == theta && phi_c == phi {
            return local;
        }
        let twist = if theta_c == theta {
            twist
        } else {
            let (s, c) = sin_cos(theta_c * 0.5);
            Quat::from_xyzw(a.x * s, a.y * s, a.z * s, c)
        };
        let swing = if phi_c == phi || s_len < 1e-12 {
            swing
        } else {
            let (s, c) = sin_cos(phi_c * 0.5);
            let ax = sv / s_len;
            Quat::from_xyzw(ax.x * s, ax.y * s, ax.z * s, c)
        };
        unit(rest * swing * twist)
    }
}

/// Turns the chain's joints so their model-space positions become
/// `targets` (one per chain node, the first unchanged), blending each new
/// local rotation with the old one by `weight`; a limited joint's new
/// rotation is clamped before the blend.
fn apply_positions(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    targets: &[Vec3],
    weight: f32,
    limits: &[Option<JointLimit>],
    scratch: &mut AnimScratch,
) {
    scratch.chain_model(skeleton, pose, chain);
    for i in 0..chain.len() - 1 {
        let (j, c) = (chain[i] as usize, chain[i + 1] as usize);
        let from = scratch.model[c].translation - scratch.model[j].translation;
        let to = targets[i + 1] - scratch.model[j].translation;
        let delta = rotation_arc(from, to);
        let new_model_rot = delta * scratch.model[j].rotation;
        let parent_rot = match skeleton.nodes[j].parent {
            NONE => og_core::glam::Quat::IDENTITY,
            p => scratch.model[p as usize].rotation,
        };
        let mut solved = unit(parent_rot.conjugate() * new_model_rot);
        if let Some(l) = limit_at(limits, i) {
            solved = l.clamp(skeleton.nodes[j].rest.rotation, solved);
        }
        pose[j].rotation = nlerp(pose[j].rotation, solved, weight);
        // Re-derive the rest of the chain from the turned joint.
        let parent = match skeleton.nodes[j].parent {
            NONE => Trs::IDENTITY,
            p => scratch.model[p as usize],
        };
        scratch.model[j] = parent.mul(&pose[j]);
        for &k in &chain[i + 1..] {
            let k = k as usize;
            let p = skeleton.nodes[k].parent as usize;
            scratch.model[k] = scratch.model[p].mul(&pose[k]);
        }
    }
}

fn tip_error(
    skeleton: &SkeletonAsset,
    pose: &[Trs],
    tip: u32,
    target: Vec3,
    scratch: &mut AnimScratch,
) -> f32 {
    scratch.chain_model(skeleton, pose, &[tip]);
    (scratch.model[tip as usize].translation - target).length()
}

/// The analytic two-bone solve of `chain` (three nodes: upper, middle,
/// tip) towards `target`, bending towards `pole` (model space; `None` keeps
/// the current bend plane). An unreachable target straightens the chain
/// towards it. `limits` (aligned with `chain`, or empty) clamps each joint
/// as it turns, root first; a target they keep out of reach is missed.
pub fn two_bone(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    pole: Option<Vec3>,
    weight: f32,
    limits: &[Option<JointLimit>],
) -> IkResult {
    let mut scratch = AnimScratch::new();
    two_bone_with_scratch(
        skeleton,
        pose,
        chain,
        target,
        pole,
        weight,
        limits,
        &mut scratch,
    )
}

/// [`two_bone`] reusing `scratch` buffers with zero heap allocations.
#[allow(clippy::too_many_arguments)]
pub fn two_bone_with_scratch(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    pole: Option<Vec3>,
    weight: f32,
    limits: &[Option<JointLimit>],
    scratch: &mut AnimScratch,
) -> IkResult {
    debug_assert_eq!(chain.len(), 3);
    scratch.chain_model(skeleton, pose, chain);
    let a = scratch.model[chain[0] as usize].translation;
    let b = scratch.model[chain[1] as usize].translation;
    let c = scratch.model[chain[2] as usize].translation;
    let (l1, l2) = ((b - a).length(), (c - b).length());
    let to_target = target - a;
    let dist = to_target.length();
    if l1 < 1e-9 || l2 < 1e-9 || dist < 1e-9 {
        return IkResult {
            error: (c - target).length(),
            reachable: false,
        };
    }
    let dir = to_target / dist;
    let reach_max = l1 + l2;
    let reach_min = (l1 - l2).abs();
    let reachable = dist <= reach_max && dist >= reach_min;
    let eps = (reach_max * 1e-5).min(l1.min(l2) * 0.5);
    let hint = pole.map_or_else(|| bend_hint([a, b, c], to_target), |p| p - a);
    if let Some(hinge) =
        limit_at(limits, 1).filter(|l| l.swing == 0.0 && l.axis.length_squared() > 0.0)
    {
        // Solve the middle joint in its hinge plane FIRST. The squared
        // reach is base + ac*cos(theta) + as*sin(theta), including a
        // non-straight rest pose and a hinge not perpendicular to the bone.
        let (root, middle, tip) = (chain[0] as usize, chain[1] as usize, chain[2] as usize);
        let root_rot = scratch.model[root].rotation;
        let middle_scale = scratch.model[middle].scale;
        let parent = skeleton.nodes[root].parent;
        let parent_rotation = if parent == NONE {
            Quat::IDENTITY
        } else {
            scratch.model[parent as usize].rotation
        };
        let rest = skeleton.nodes[middle].rest.rotation;
        let axis = hinge.axis.normalize();
        let axis_root = rest * axis;
        let upper = root_rot.conjugate() * (b - a);
        let lower = rest * (middle_scale * pose[tip].translation);
        let parallel = axis_root * axis_root.dot(lower);
        let perpendicular = lower - parallel;
        let tangent = axis_root.cross(perpendicular);
        let centre = upper + parallel;
        let base = centre.length_squared() + perpendicular.length_squared();
        let ac = 2.0 * centre.dot(perpendicular);
        let as_ = 2.0 * centre.dot(tangent);
        let radius = (ac * ac + as_ * as_).sqrt();
        let phase = atan2(as_, ac);
        let cosine = if radius > 0.0 {
            ((dist * dist - base) / radius).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let angle = atan2((1.0 - cosine * cosine).max(0.0).sqrt(), cosine);
        let lo = hinge.twist_min.min(hinge.twist_max);
        let hi = hinge.twist_min.max(hinge.twist_max);
        let vector = |theta: f32| {
            let (s, c) = sin_cos(theta);
            centre + perpendicular * c + tangent * s
        };
        let mut theta = lo;
        let mut error = (vector(theta).length() - dist).abs();
        for candidate in [
            hi,
            (phase + angle).clamp(lo, hi),
            (phase - angle).clamp(lo, hi),
        ] {
            let e = (vector(candidate).length() - dist).abs();
            if e < error {
                theta = candidate;
                error = e;
            }
        }
        let mut rotation = unit(rotation_arc(root_rot * vector(theta), to_target) * root_rot);
        // Roll the whole solution about the target to follow the pole,
        // without changing the selected hinge angle or its reachable length.
        let hint = hint - dir * hint.dot(dir);
        let knee = rotation * upper;
        let knee = knee - dir * knee.dot(dir);
        if hint.length_squared() > 1e-12 && knee.length_squared() > 1e-12 {
            rotation = unit(arc_about(dir, knee, hint) * rotation);
        }
        let mut root_rotation = unit(parent_rotation.conjugate() * rotation);
        if let Some(limit) = limit_at(limits, 0) {
            root_rotation = limit.clamp(skeleton.nodes[root].rest.rotation, root_rotation);
        }
        let (s, c) = sin_cos(theta * 0.5);
        pose[root].rotation = nlerp(pose[root].rotation, root_rotation, weight);
        pose[middle].rotation = nlerp(
            pose[middle].rotation,
            unit(rest * Quat::from_xyzw(axis.x * s, axis.y * s, axis.z * s, c)),
            weight,
        );
        return IkResult {
            error: tip_error(skeleton, pose, chain[2], target, scratch),
            reachable: error <= eps,
        };
    }
    let fallback = if dir.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    let targets = two_bone_positions(a, [l1, l2], dir, dist, hint, fallback, eps);
    apply_positions(skeleton, pose, chain, &targets, weight, limits, scratch);
    IkResult {
        error: tip_error(skeleton, pose, chain[2], target, scratch),
        reachable,
    }
}

/// The same triangle for live chains and retargeted limbs. Clip conversion
/// can have intervening twist nodes, so it applies these positions through
/// the complete hierarchy instead of assuming three consecutive joints.
pub(crate) fn two_bone_positions(
    a: Vec3,
    [l1, l2]: [f32; 2],
    dir: Vec3,
    dist: f32,
    hint: Vec3,
    fallback: Vec3,
    eps: f32,
) -> [Vec3; 3] {
    let d = dist.clamp((l1 - l2).abs() + eps, l1 + l2 - eps);
    let mut bend = hint - dir * hint.dot(dir);
    if bend.length_squared() < 1e-12 {
        bend = fallback - dir * fallback.dot(dir);
    }
    let bend = bend / bend.length();
    let x = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - x * x).max(0.0).sqrt();
    [a, a + dir * x + bend * h, a + dir * d]
}

/// FABRIK over `chain` (two or more nodes) towards `target`: at most
/// `iterations` backward-forward passes, stopping within `tolerance`. With
/// `limits` (aligned with `chain`), every pass turns the joints, clamping
/// each, and the next pass starts from the clamped chain.
#[allow(clippy::too_many_arguments)]
pub fn fabrik(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    iterations: u32,
    tolerance: f32,
    weight: f32,
    limits: &[Option<JointLimit>],
) -> IkResult {
    let mut scratch = AnimScratch::new();
    fabrik_with_scratch(
        skeleton,
        pose,
        chain,
        target,
        iterations,
        tolerance,
        weight,
        limits,
        &mut scratch,
    )
}

/// [`fabrik`] reusing `scratch` buffers with zero per-iteration allocations.
#[allow(clippy::too_many_arguments)]
pub fn fabrik_with_scratch(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    iterations: u32,
    tolerance: f32,
    weight: f32,
    limits: &[Option<JointLimit>],
    scratch: &mut AnimScratch,
) -> IkResult {
    if limits.iter().any(Option::is_some) {
        return fabrik_limited(
            skeleton, pose, chain, target, iterations, tolerance, weight, limits, scratch,
        );
    }
    scratch.chain_model(skeleton, pose, chain);
    let mut p = std::mem::take(&mut scratch.positions);
    p.clear();
    p.extend(chain.iter().map(|&n| scratch.model[n as usize].translation));
    let mut lengths = std::mem::take(&mut scratch.lengths);
    lengths.clear();
    lengths.extend(p.windows(2).map(|w| (w[1] - w[0]).length()));
    let total: f32 = lengths.iter().sum();
    let root = p[0];
    let reachable = (target - root).length() <= total;
    let last = p.len() - 1;
    if !reachable {
        let dir = target - root;
        let dir = if dir.length_squared() > 0.0 {
            dir / dir.length()
        } else {
            Vec3::Y
        };
        for i in 1..=last {
            p[i] = p[i - 1] + dir * lengths[i - 1];
        }
    } else {
        for _ in 0..iterations.max(1) {
            if (p[last] - target).length() <= tolerance {
                break;
            }
            fabrik_pass(&mut p, &lengths, root, target);
        }
    }
    apply_positions(skeleton, pose, chain, &p, weight, &[], scratch);
    scratch.positions = p;
    scratch.lengths = lengths;
    IkResult {
        error: tip_error(skeleton, pose, chain[last], target, scratch),
        reachable,
    }
}

/// One backward-forward FABRIK pass over positions `p` from `root`.
fn fabrik_pass(p: &mut [Vec3], lengths: &[f32], root: Vec3, target: Vec3) {
    let last = p.len() - 1;
    p[last] = target;
    for i in (0..last).rev() {
        let d = p[i] - p[i + 1];
        let len = d.length();
        if len > 1e-12 {
            p[i] = p[i + 1] + d * (lengths[i] / len);
        }
    }
    p[0] = root;
    for i in 1..=last {
        let d = p[i] - p[i - 1];
        let len = d.length();
        if len > 1e-12 {
            p[i] = p[i - 1] + d * (lengths[i - 1] / len);
        }
    }
}

/// FABRIK with joint limits: each pass's positions are turned into
/// clamped rotations at once, and the next pass starts from them.
#[allow(clippy::too_many_arguments)]
fn fabrik_limited(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    iterations: u32,
    tolerance: f32,
    weight: f32,
    limits: &[Option<JointLimit>],
    scratch: &mut AnimScratch,
) -> IkResult {
    let mut animated = std::mem::take(&mut scratch.animated);
    animated.clear();
    animated.extend(chain.iter().map(|&n| pose[n as usize].rotation));
    let mut p = std::mem::take(&mut scratch.positions);
    let mut lengths = std::mem::take(&mut scratch.lengths);

    scratch.chain_model(skeleton, pose, chain);
    p.clear();
    p.extend(chain.iter().map(|&n| scratch.model[n as usize].translation));
    lengths.clear();
    lengths.extend(p.windows(2).map(|w| (w[1] - w[0]).length()));

    let total: f32 = lengths.iter().sum();
    let root = p[0];
    let reachable = (target - root).length() <= total;
    let last = p.len() - 1;
    if !reachable {
        let dir = target - root;
        let dir = if dir.length_squared() > 0.0 {
            dir / dir.length()
        } else {
            Vec3::Y
        };
        for i in 1..=last {
            p[i] = p[i - 1] + dir * lengths[i - 1];
        }
        apply_positions(skeleton, pose, chain, &p, 1.0, limits, scratch);
    } else {
        for _ in 0..iterations.max(1) {
            if (p[last] - target).length() <= tolerance {
                break;
            }
            fabrik_pass(&mut p, &lengths, root, target);
            apply_positions(skeleton, pose, chain, &p, 1.0, limits, scratch);
            scratch.chain_model(skeleton, pose, chain);
            p.clear();
            p.extend(chain.iter().map(|&n| scratch.model[n as usize].translation));
        }
    }
    if weight < 1.0 {
        for (k, &n) in chain[..last].iter().enumerate() {
            let n = n as usize;
            pose[n].rotation = nlerp(animated[k], pose[n].rotation, weight);
        }
    }
    scratch.animated = animated;
    scratch.positions = p;
    scratch.lengths = lengths;
    IkResult {
        error: tip_error(skeleton, pose, chain[last], target, scratch),
        reachable,
    }
}

/// `v` normalised, or `None` when it has no direction.
fn direction(v: Vec3) -> Option<Vec3> {
    let len = v.length();
    (len > 1e-12 && len.is_finite()).then(|| v / len)
}

/// The rotation about `axis` (a unit vector) taking `a` onto `b`, both
/// perpendicular to it.
fn arc_about(axis: Vec3, a: Vec3, b: Vec3) -> Quat {
    match (direction(a), direction(b)) {
        (Some(a), Some(b)) if a.dot(b) < -0.999_999 => Quat::from_xyzw(axis.x, axis.y, axis.z, 0.0),
        (Some(a), Some(b)) => rotation_arc(a, b),
        _ => Quat::IDENTITY,
    }
}

/// The model rotation of a joint at model rotation `current` whose local
/// `forward` points along `aim` (unit) and whose local `up` leans towards
/// `up_hint` (none: the shortest turn, keeping the current roll).
fn aimed(current: Quat, forward: Vec3, up: Vec3, aim: Vec3, up_hint: Option<Vec3>) -> Quat {
    let keep_roll = || unit(rotation_arc(current * forward, aim) * current);
    let Some(hint) = up_hint else {
        return keep_roll();
    };
    let want = hint - aim * hint.dot(aim);
    if want.length_squared() < 1e-12 {
        return keep_roll();
    }
    let q1 = rotation_arc(forward, aim);
    let u1 = q1 * up;
    let q2 = arc_about(aim, u1 - aim * u1.dot(aim), want);
    unit(q2 * q1)
}

/// The look-at (aim) constraint: turns `chain` (top first, the aiming joint
/// last) so the last joint's `look.axis` points at `target` (model space)
/// and its `look.upAxis` leans towards `up` (a model-space direction; none
/// keeps the animated roll). The direction is first held within
/// `look.maxYaw` and `look.maxPitch` of the animated forward (yaw about
/// the animated up axis, pitch towards it); each joint above the last takes
/// an even share of the remaining turn and the last joint the rest, each
/// clamped by `limits` (aligned with `chain`, or empty); the result is
/// blended with the animated rotations by `look.weight`. Returns whether the
/// direction was clamped.
pub fn look_at(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    up: Option<Vec3>,
    look: &mut LookAt,
    limits: &[Option<JointLimit>],
) -> bool {
    let mut scratch = AnimScratch::new();
    look_at_with_scratch(
        skeleton,
        pose,
        chain,
        target,
        up,
        look,
        limits,
        &mut scratch,
    )
}

/// [`look_at`] reusing `scratch` buffers with zero heap allocations.
#[allow(clippy::too_many_arguments)]
pub fn look_at_with_scratch(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    chain: &[u32],
    target: Vec3,
    up: Option<Vec3>,
    look: &mut LookAt,
    limits: &[Option<JointLimit>],
    scratch: &mut AnimScratch,
) -> bool {
    let Some(&tip) = chain.last() else {
        return false;
    };
    let j = tip as usize;
    let Some(forward) = direction(look.axis) else {
        return false;
    };
    let up_axis =
        direction(look.up_axis - forward * look.up_axis.dot(forward)).unwrap_or_else(|| {
            let any = if forward.x.abs() < 0.9 {
                Vec3::X
            } else {
                Vec3::Y
            };
            (any - forward * any.dot(forward)).normalize()
        });
    let right = up_axis.cross(forward);
    let mut animated = std::mem::take(&mut scratch.animated);
    animated.clear();
    animated.extend(chain.iter().map(|&n| pose[n as usize].rotation));

    // The chain's joints and their ancestors, in node order: every model
    // transform the turns below read, composed as `model_space` does.
    let node_count = skeleton.nodes.len();
    if scratch.model.len() < node_count {
        scratch.model.resize(node_count, Trs::IDENTITY);
    }
    scratch.done.clear();
    scratch.done.resize(node_count, false);
    let mut path = std::mem::take(&mut scratch.chain);
    path.clear();
    for &n in chain {
        let mut c = n;
        while c != NONE && !scratch.done[c as usize] {
            scratch.done[c as usize] = true;
            path.push(c as usize);
            c = skeleton.nodes[c as usize].parent;
        }
    }
    path.sort_unstable();
    let compose = |model: &mut [Trs], pose: &[Trs], m: usize| {
        model[m] = match skeleton.nodes[m].parent {
            NONE => pose[m],
            p => model[p as usize].mul(&pose[m]),
        };
    };
    for &m in &path {
        compose(&mut scratch.model, pose, m);
    }
    let m = scratch.model[j];
    let d = target - m.translation;
    if direction(d).is_none() {
        scratch.animated = animated;
        scratch.chain = path;
        return false;
    }
    // The direction in the animated joint's frame, held within the angles.
    let dl = m.rotation.conjugate() * d;
    let (x, y, z) = (dl.dot(right), dl.dot(up_axis), dl.dot(forward));
    let mut yaw = atan2(x, z);
    if look.flip_hysteresis > 0.0
        && z < 0.0
        && yaw.abs() > std::f32::consts::PI - look.flip_hysteresis.min(std::f32::consts::PI)
        && look.yaw_side != 0.0
    {
        yaw = yaw.abs() * look.yaw_side;
    } else if x != 0.0 {
        look.yaw_side = x.signum();
    }
    let pitch = atan2(y, (x * x + z * z).sqrt());
    let max_yaw = look.max_yaw.max(0.0);
    let max_pitch = look.max_pitch.max(0.0);
    let (yc, pc) = (
        yaw.clamp(-max_yaw, max_yaw),
        pitch.clamp(-max_pitch, max_pitch),
    );
    let clamped = yc != yaw || pc != pitch;
    // Clamped, the joint aims along the held direction wherever its
    // parents carry it; otherwise at the target from where it ends up.
    let held = clamped.then(|| {
        let (sy, cy) = sin_cos(yc);
        let (sp, cp) = sin_cos(pc);
        m.rotation * ((right * sy + forward * cy) * cp + up_axis * sp)
    });
    let n = chain.len();
    for (i, &k) in chain.iter().enumerate() {
        let Some(aim) = held.or_else(|| direction(target - scratch.model[j].translation)) else {
            break;
        };
        let want = aimed(scratch.model[j].rotation, forward, up_axis, aim, up);
        let delta = unit(want * scratch.model[j].rotation.conjugate());
        let k = k as usize;
        let share = if i + 1 == n {
            delta
        } else {
            nlerp(Quat::IDENTITY, delta, 1.0 / (n - i) as f32)
        };
        let parent_rot = match skeleton.nodes[k].parent {
            NONE => Quat::IDENTITY,
            p => scratch.model[p as usize].rotation,
        };
        let mut local = unit(parent_rot.conjugate() * unit(share * scratch.model[k].rotation));
        if let Some(l) = limit_at(limits, i) {
            local = l.clamp(skeleton.nodes[k].rest.rotation, local);
        }
        pose[k].rotation = local;
        // Only nodes after k (node order is topological) can be below it.
        for &m in path.iter().filter(|&&m| m >= k) {
            compose(&mut scratch.model, pose, m);
        }
    }
    let weight = look.weight.clamp(0.0, 1.0);
    if weight < 1.0 {
        for (i, &k) in chain.iter().enumerate() {
            let k = k as usize;
            pose[k].rotation = nlerp(animated[i], pose[k].rotation, weight);
        }
    }
    scratch.animated = animated;
    scratch.chain = path;
    clamped
}
