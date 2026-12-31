//! The lock of a walker's own feet. The clips are recordings whose feet
//! already stand still, so it only does what they cannot know: it keeps a
//! planted shoe where it landed while clips blend, and follows ground that is
//! not flat. On flat ground it never lowers the hips.

use super::constraints::PreparedFootLock;
use super::*;

/// The most a shoe is moved from where the clips put it, metres: past it the
/// shoe slides, because a leg bent to hold it looks worse.
const SLACK: f32 = 0.08;
/// The share of its length a corrected leg reaches where the clip's is
/// shorter: past it a centimetre more turns the knee by tens of degrees.
const REACH: f32 = 0.985;
/// How fast a shoe in the air rises or sinks to other ground, m/s.
const CLIMB: f32 = 1.6;
/// The step a character is held to when no controller says which it climbs,
/// metres.
const STEP: f32 = 0.25;

#[allow(clippy::too_many_arguments)]
pub(super) fn prepare(
    ctx: &SystemContext<'_>,
    sh: &Shared,
    w: &Work,
    key: u64,
    mut fl: FootLock,
    prev: LockState,
    foot: u32,
    leg: [u32; 3],
    scratch: &mut AnimScratch,
) -> Result<PreparedFootLock> {
    let (mut on, mut total, mut offsets) = ([0f32; 2], 0f32, [Vec3::ZERO; 2]);
    for &(clip, t, weight) in w.stance.iter().filter(|s| s.2 > 0.) {
        let (Some(p), Some(c)) = (
            sh.plants(w.skeleton.asset, clip, foot),
            sh.clips.get(&clip.0),
        ) else {
            continue;
        };
        total += weight;
        for (i, low) in p.contacts_at(c, t).into_iter().enumerate() {
            on[i] += if low { weight } else { 0. };
            offsets[i] += p.offsets[i] * weight;
        }
    }
    let frame = w.world_matrix();
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    scratch.chain_model(&w.asset, &w.pose.nodes, &[foot, leg[0]]);
    let shoe = scratch.model[foot as usize];
    let hip = scratch.model[leg[0] as usize].translation;
    let local = offsets.map(|v| v / total.max(1e-6));
    let points = local.map(|v| frame.transform_point3(shoe.translation + shoe.rotation * v));

    // The ball carries the shoe from the heel's landing to toe-off.
    let down = [1, 0]
        .into_iter()
        .find(|&i| total > 0. && on[i] >= 0.5 * total);
    let floor = frame.w_axis.y;
    let last = match prev.lock {
        Lock::Held(at, i) => (at - points[i]).with_y(at.y - floor),
        Lock::Releasing(delta, _) => delta,
        _ => Vec3::ZERO,
    };
    let mut left = last.with_y(0.).clamp_length_max(SLACK);

    // The ground under the shoe, as far from the body's own as it steps.
    let step = if fl.step_height > 0. {
        fl.step_height
    } else {
        STEP
    };
    let at = points[down.unwrap_or(1)] + left;
    let hit = match &sh.environment {
        Some(q) => q.raycast(
            ctx,
            at.with_y(floor + 1.5 * step),
            -Vec3::Y,
            3. * step,
            w.entity,
        )?,
        None => None,
    }
    .filter(|h| h.normal.y > 0.5);
    let airborne = sh.environment.is_some() && hit.is_none();
    let rise = hit.map_or(0., |h| h.point.y - floor);
    let climb = CLIMB * w.step;
    let rise = last.y + (rise - last.y).clamp(-climb, climb);

    let (lock, delta) = match (down, prev.lock) {
        (Some(i), _) if !airborne => (
            Lock::Held((points[i] + left).with_y(floor + rise), i),
            left.with_y(rise),
        ),
        (_, Lock::Held(..)) => {
            let delta = left.with_y(rise);
            (Lock::Releasing(delta, 0.), delta)
        }
        (_, Lock::Releasing(_, t)) if t + w.step < fl.release => {
            left *= 1. - w.step / (fl.release - t);
            let delta = left.with_y(rise);
            (Lock::Releasing(delta, t + w.step), delta)
        }
        _ if rise.abs() > 1e-4 => {
            let delta = Vec3::Y * rise;
            (Lock::Releasing(delta, fl.release), delta)
        }
        _ => (Lock::Free, Vec3::ZERO),
    };

    // The shoe tips with the ground about the point it stands on.
    let normal = hit.map_or(Vec3::Y, |h| h.normal);
    let tilt = if normal.y > 0.9999 {
        Quat::IDENTITY
    } else {
        rotation_arc(Vec3::Y, normal)
    };
    let pivot = points[down.unwrap_or(1)];
    let ankle = frame.transform_point3(shoe.translation);
    let goal = pivot + delta + tilt * (ankle - pivot);
    let inverse = frame.inverse();

    // Lower ground under one foot lowers the hips, never level ground.
    let length: f32 = [leg[1], leg[2]]
        .map(|n| w.asset.nodes[n as usize].rest.translation.length())
        .iter()
        .sum();
    let reach = (shoe.translation - hip).length().max(REACH * length);
    let to = inverse.transform_point3(goal) - hip;
    let below = (-delta.y).max(0.);
    let fall = inverse.transform_vector3(-Vec3::Y);
    let pelvis_drop = if below > 0. && to.length() > reach {
        let drop = ik::support_drop(to, reach, fall.normalize_or_zero());
        (drop / fall.length()).clamp(0., below)
    } else {
        0.
    };
    let hip = hip + fall * pelvis_drop;
    let to = (inverse.transform_point3(goal) - hip).clamp_length_max(reach);
    let moved = delta != Vec3::ZERO || tilt != Quat::IDENTITY;
    fl.planted = down.is_some() && !airborne;
    fl.locked = matches!(lock, Lock::Held(..));
    let turned = {
        let (_, turn, _) = frame.to_scale_rotation_translation();
        turn.conjugate() * tilt * turn
    };
    Ok(PreparedFootLock {
        key,
        fl,
        foot,
        leg,
        state: LockState {
            skeleton: fl.skeleton,
            lock,
            sample: Some((foot, points)),
            ..LockState::default()
        },
        target: moved.then(|| frame.transform_point3(hip + to)),
        foot_rot: unit(turned * shoe.rotation),
        local_sole: (shoe.scale.abs().min_element() > 1e-8).then(|| local.map(|v| v / shoe.scale)),
        pelvis: w.asset.nodes[leg[0] as usize].parent,
        pelvis_drop,
    })
}
