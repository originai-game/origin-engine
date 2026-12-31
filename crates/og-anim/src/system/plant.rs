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
/// How fast a shoe rises or sinks to other ground, m/s.
const CLIMB: f32 = 3.;
/// How far ahead a shoe in the air looks for ground to clear, seconds, and at
/// most, in the distance from its heel's pivot to its ball.
const AHEAD: f32 = 0.12;
const FAR: f32 = 1.5;
/// How far the shoe reaches past its two pivots, in the distance between them.
const EDGE: f32 = 0.4;
/// The deepest ground a foot steps down to, in steps.
const DEEP: f32 = 2.5;
/// A shoe slower than this has not left the ground, m/s.
const STILL: f32 = 0.3;
/// How fast a shoe tips to other ground, radians a second.
const TIP: f32 = 4.;
/// The time in which the hips settle to what a foot needs, seconds.
const SETTLE: f32 = 0.12;
/// The most the hips sink for a foot, in steps.
const SINK: f32 = 0.8;
/// How much of its need a foot behind the hips gets: it is about to leave.
const REAR: f32 = 0.4;
/// The share of the shoe's length its raised heel adds to the leg.
const HEEL: f32 = 0.7;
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
    // Where the shoe goes, m/s.
    let speed = match prev.sample {
        Some((node, was)) if node == foot => (points[1] - was[1]).with_y(0.) / w.step.max(1e-6),
        _ => Vec3::ZERO,
    };
    // One that rolls from heel to ball leaves neither low for a moment, yet
    // it stands until it goes.
    let down = down.or(match prev.lock {
        Lock::Held(..) if speed.length() < STILL => Some(1),
        _ => None,
    });
    let floor = frame.w_axis.y;
    let base = down.unwrap_or(1);
    let was = if prev.normal == Vec3::ZERO {
        Vec3::Y
    } else {
        prev.normal
    };
    // Where the last tick's shoe has the point it stands on now: a tipped
    // shoe's ball is higher or lower than its heel.
    let tipped = |i: usize| {
        let along = points[base] - points[i];
        rotation_arc(Vec3::Y, was) * along - along
    };
    let step = if fl.step_height > 0. {
        fl.step_height
    } else {
        STEP
    };
    let last = match prev.lock {
        Lock::Held(at, i) => (at - points[i]).with_y(at.y - floor) + tipped(i),
        Lock::Releasing(delta, _) => delta + tipped(1),
        _ => Vec3::ZERO,
    };
    // One further up or down than it looks for ground was put elsewhere.
    let last = if last.y.abs() > DEEP * step {
        Vec3::ZERO
    } else {
        last
    };
    let mut left = last.with_y(0.).clamp_length_max(SLACK);

    // The ground under the shoe, as far from the body's own as it steps.
    let ground = |at: Vec3| match &sh.environment {
        Some(q) => Ok::<_, Error>(
            q.raycast(
                ctx,
                at.with_y(floor + 2. * step),
                -Vec3::Y,
                (2. + DEEP) * step,
                w.entity,
            )?
            .filter(|h| h.normal.y > 0.5),
        ),
        None => Ok(None),
    };
    // The shoe reaches past the two points it rolls on: its toes are what
    // meets a step first, and its heel what leaves one last.
    let over = (points[1] - points[0]).with_y(0.);
    let toes = points[1] + over * EDGE;
    let ends = [points[base], points[0] - over * EDGE, toes];
    let under = [
        ground(ends[0] + left)?,
        ground(ends[1] + left)?,
        ground(ends[2] + left)?,
    ];
    let hit = under[0].or(under[1]).or(under[2]);
    let airborne = sh.environment.is_some() && hit.is_none();
    // The shoe tips with the ground about the point it stands on.
    let normal = {
        let to = hit.map_or(Vec3::Y, |h| h.normal);
        let turn = was.angle_between(to);
        was.lerp(to, (TIP * w.step / turn.max(1e-6)).min(1.))
            .normalize_or(Vec3::Y)
    };
    let tilt = if normal.y > 0.9999 {
        Quat::IDENTITY
    } else {
        rotation_arc(Vec3::Y, normal)
    };
    // How far each end's ground lifts the point it stands on.
    let lifts = [0, 1, 2].map(|i| {
        let along = ends[i] - points[base];
        under[i].map(|h| h.point.y - floor - (tilt * along - along).y)
    });
    let lifts = lifts.into_iter().flatten();
    let rise = if down.is_some() && matches!(prev.lock, Lock::Held(..)) {
        // A shoe that stands keeps its tread, whichever end carries it.
        lifts.min_by(|a, b| (a - last.y).abs().total_cmp(&(b - last.y).abs()))
    } else {
        // One that lands stands on the highest ground under it, and one in
        // the air is over the ground it comes to before it is there.
        let next = if down.is_none() && speed != Vec3::ZERO {
            let shoe = (points[1] - points[0]).length();
            let far = (speed * AHEAD).clamp_length_max(FAR * shoe);
            ground(toes + left + far)?.map(|h| h.point.y - floor)
        } else {
            None
        };
        lifts.chain(next).reduce(f32::max)
    }
    .unwrap_or(0.);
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

    let pivot = points[base];
    let ankle = frame.transform_point3(shoe.translation);
    let goal = pivot + delta + tilt * (ankle - pivot);
    // Out of reach, a foot on its ball or behind the hips raises its heel.
    let behind = (goal - frame.transform_point3(hip)).dot(points[1] - points[0]) < 0.;
    let ball = pivot + delta + tilt * (points[1] - pivot);
    let ball = (down != Some(0) || behind).then_some(ball);
    let inverse = frame.inverse();

    // Lower ground under one foot lowers the hips, never level ground. A foot
    // in the air asks for it once it swings past them to land.
    let length: f32 = [leg[1], leg[2]]
        .map(|n| w.asset.nodes[n as usize].rest.translation.length())
        .iter()
        .sum();
    let reach = (shoe.translation - hip).length().max(REACH * length);
    let below = (-delta.y).max(0.);
    let fall = inverse.transform_vector3(-Vec3::Y);
    let lands = down.is_some() || (goal - frame.transform_point3(hip)).dot(speed) > 0.;
    let need = if below > 0. && lands && !airborne {
        let (to, reach) = if let Some(ball) = ball.filter(|_| down.is_some()) {
            let shoe = inverse.transform_vector3(goal - ball).length();
            (ball, reach + HEEL * shoe)
        } else {
            (goal, reach)
        };
        let to = inverse.transform_point3(to) - hip;
        let drop = ik::support_drop(to, reach, fall.normalize_or_zero());
        let share = if behind { REAR } else { 1. };
        (share * drop / fall.length()).clamp(0., below.min(SINK * step))
    } else {
        0.
    };
    let sink = prev.sink + (need - prev.sink) * (1. - og_core::math::exp(-w.step / SETTLE));
    let sink = if sink < 1e-4 { 0. } else { sink };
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
            normal: if normal.y > 0.9999 {
                Vec3::ZERO
            } else {
                normal
            },
            sink,
            ..LockState::default()
        },
        target: Some(goal),
        moved: delta != Vec3::ZERO || tilt != Quat::IDENTITY,
        reach,
        ball,
        foot_rot: unit(turned * shoe.rotation),
        local_sole: (shoe.scale.abs().min_element() > 1e-8).then(|| local.map(|v| v / shoe.scale)),
        pelvis: w.asset.nodes[leg[0] as usize].parent,
        pelvis_drop: sink,
    })
}
