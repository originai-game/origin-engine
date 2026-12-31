//! Foot locks, joint limits, spring bones and IK evaluation.

use super::turn::Turn;
use super::*;

/// A gait's thresholds are ground speeds. Between them neither source
/// clip's lowest sample need coincide with the blended footfall.
pub(super) struct Gait {
    speed: f32,
    idle: bool,
    walk_weight: f32,
}

pub(super) fn gait_speed(w: &Work, asset: &GraphAsset) -> Option<Gait> {
    let graph = w.graph.as_ref()?;
    let base = w.state.graph.layers.first()?;
    let states = &asset.layers[0].states;
    let state = [base.state, base.prev]
        .into_iter()
        .find_map(|i| states.get(i as usize).filter(|s| s.gait))?;
    let Motion::Blend1D { param, children } = &asset.nodes[state.motion].motion else {
        return None;
    };
    let speed = graph.param(*param).max(0.);
    let first = usize::from(children.first()?.0 == 0.);
    let walk = children.get(first)?.0;
    let idle = if first == 1 {
        speed < walk
    } else {
        speed == 0.
    };
    let walk_weight = if idle {
        speed / walk
    } else if let Some(&(run, _)) = children.get(first + 1) {
        ((run - speed) / (run - walk)).clamp(0., 1.)
    } else {
        1.
    };
    Some(Gait {
        speed,
        idle,
        walk_weight,
    })
}

/// Whether the base layer strides, or stands in the pose its gait stands in:
/// a foot let go as the stop has faded out would jump to the clip's.
pub(super) fn walks(w: &Work, asset: &GraphAsset) -> bool {
    let states = &asset.layers[0].states;
    let standing = |motion: usize| {
        states.iter().filter(|s| s.gait).any(|s| {
            matches!(&asset.nodes[s.motion].motion, Motion::Blend1D { children, .. }
                if children.first() == Some(&(0., motion)))
        })
    };
    let now = w.state.graph.layers.first().map(|l| l.state as usize);
    gait_speed(w, asset).is_some()
        || now
            .and_then(|i| states.get(i))
            .is_some_and(|s| standing(s.motion))
}

/// How far a planted foot turns under its leg, from the clip's heading.
const SWIVEL: f32 = 0.8;
/// The share of its length a corrected leg reaches where the clip's is
/// shorter: past it a centimetre more turns the knee by tens of degrees.
const REACH: f32 = 0.985;
/// The steepest line from toe joint to ankle as a heel lifts, radians.
const TIPTOE: f32 = 1.4;
/// The sine of the tip's pitch below the toe joint at which a foot has pushed
/// off.
const TOE_OFF: f32 = 0.5;
/// A lifted heel's return, radians over the release.
const LOWER: f32 = 0.9;

/// How far the heel must lift for `ankle`, both measured from the toe joint,
/// to come within `reach` of `hip`, turning about the unit `axis`.
fn heel_lift(ankle: Vec3, hip: Vec3, reach: f32, axis: Vec3) -> f32 {
    let fixed = axis * axis.dot(ankle);
    let (a, b) = (hip.dot(ankle - fixed), hip.dot(axis.cross(ankle)));
    let want = 0.5 * (ankle.length_squared() + hip.length_squared() - reach * reach);
    let part = (want - hip.dot(fixed)) / (a * a + b * b).sqrt().max(1e-9);
    (og_core::math::atan2(b, a) - og_core::math::acos(part.clamp(-1., 1.))).max(0.)
}

/// Prepared Pass-1 state for one `og.FootLock`, before shared pelvis lowering
/// and Pass-2 leg IK solve.
pub(super) struct PreparedFootLock {
    /// What its state is kept by: [`LockState`].
    pub key: u64,
    pub fl: FootLock,
    pub foot: u32,
    pub leg: [u32; 3],
    pub state: LockState,
    pub target: Option<Vec3>,
    pub foot_rot: Quat,
    /// The toes, kept as they lie while the heel lifts off them.
    pub toe: Option<(u32, Quat)>,
    pub local_sole: Option<[Vec3; 2]>,
    pub pelvis: u32,
    pub pelvis_drop: f32,
}

// Use the parent frames captured before locking the animation system.
// Querying sockets again here would re-enter the pose solver.
pub(super) fn body_frame(
    ctx: &SystemContext<'_>,
    frames: &IdMap<u64, Mat4>,
    body: Entity,
) -> Option<Mat4> {
    if !ctx.is_alive(body) || ctx.get::<Transform>(body).is_err() {
        return None;
    }
    let m = og_ecs::transform::world_matrix(
        body,
        frames,
        |e| {
            ctx.get::<og_ecs::transform::Parent>(e)
                .ok()
                .filter(|p| p.entity != 0)
                .map(|p| Entity::from_bits(p.entity))
        },
        |e| ctx.get::<Transform>(e).ok(),
    );
    (m.determinant().abs() > 1e-10).then_some(m)
}

/// The foot joints, left and right, of a skeleton whose bones are named as a
/// humanoid's, each under a leg an og.FootLock can bend.
pub(super) fn humanoid_feet(asset: &SkeletonAsset, skin: u32) -> Option<[u32; 2]> {
    let map = HumanoidMap::detect(asset);
    if matches!(map.scheme.as_str(), "none" | "topology") {
        return None;
    }
    let foot = |bone| {
        map.node(bone).filter(|&n| {
            Str64::new(&asset.nodes[n as usize].name).is_ok()
                && (asset.skins.get(skin as usize)).is_some_and(|s| s.joints.contains(&n))
                && ik::chain(asset, n, 2).is_some()
        })
    };
    Some([foot("leftFoot")?, foot("rightFoot")?])
}

/// The lock of a controller's foot: as og.FootLock's defaults, let go as a
/// walker's stride asks.
pub(super) fn walking(skeleton: u64, bone: Str64, step_height: f32) -> FootLock {
    FootLock {
        skeleton,
        bone,
        step_height,
        max_plant_speed: 1.4,
        max_distance: 0.55,
        release: 0.2,
        ..FootLock::default()
    }
}

/// Pass 1 of two-pass `FootLock`: resolves plant/ground raycasts and computes
/// the needed pelvis drop without mutating the skeleton pose yet so all feet
/// on the same skeleton share a single maximum pelvis drop.
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare_foot_lock(
    ctx: &SystemContext<'_>,
    frames: &IdMap<u64, Mat4>,
    sh: &Shared,
    w: &Work,
    key: u64,
    mut fl: FootLock,
    prev: LockState,
    turn: Option<Turn>,
    relieved: bool,
    scratch: &mut AnimScratch,
) -> Result<PreparedFootLock> {
    let dt = w.step;
    let foot = resolve_bone(w, &fl.bone, fl.foot, "og.FootLock.foot")?;
    if !fl.bone.as_str().is_empty()
        && !w
            .asset
            .skins
            .get(w.skeleton.skin as usize)
            .is_some_and(|s| s.joints.contains(&foot))
    {
        return Err(invalid(format!(
            "og.FootLock.bone '{}' is not a joint of skin {}",
            fl.bone.as_str(),
            w.skeleton.skin
        )));
    }
    let Some(leg) = ik::chain(&w.asset, foot, 2) else {
        return Err(invalid(format!(
            "og.FootLock: joint {} has fewer than 2 bones above it",
            fl.foot
        )));
    };
    let (mut on, mut total) = ([0.0f32; 2], 0.0f32);
    let mut offsets = [Vec3::ZERO; 2];
    let mut surface = None;
    let mut toe_support = None;
    let mut estimated = false;
    for &(clip, t, weight) in &w.stance {
        if weight <= 0.0 {
            continue;
        }
        let Some(p) = sh.plants(w.skeleton.asset, clip, foot) else {
            continue;
        };
        let Some(c) = sh.clips.get(&clip.0) else {
            continue;
        };
        if surface.is_none() && fl.ankle_height == 0. && fl.weight > 0. && fl.ground_reach > 0. {
            toe_support = toe_support.or(p.toe_support);
            estimated |= p.estimated_tip;
            surface = sh
                .solved
                .get(&(w.skeleton.asset, clip.0))
                .and_then(|rig| rig.sole(foot));
        }
        total += weight;
        for (i, low) in p.contacts_at(c, t).into_iter().enumerate() {
            if low {
                on[i] += weight;
            }
            offsets[i] += p.offsets[i] * weight;
        }
    }
    let sample = prev.sample.filter(|(node, _)| *node == foot);
    let tracked = sample.is_some();
    let graph = w
        .graph
        .as_ref()
        .filter(|g| g.weight > 0. && tracked && !fl.always_ground && total > 0.)
        .and_then(|g| sh.graphs.get(&g.asset));
    let gait = graph.and_then(|asset| gait_speed(w, asset));
    // A turn already owns its airborne correction until the fade ends.
    let clearance_weight = if matches!(prev.lock, Lock::Turning(..) | Lock::TurnRelease(..)) {
        0.
    } else {
        gait.as_ref().map_or(0., |g| (2. * g.walk_weight).min(1.))
    };
    if estimated && clearance_weight == 0. {
        toe_support = None;
    }
    let strides = graph.is_some_and(|g| g.layers[0].states.iter().any(|s| s.gait));
    let frame = w.world_matrix();
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    let toe = surface.map_or_else(|| toe_support.map_or(foot, |p| p.0), |s| s.toe);
    scratch.chain_model(&w.asset, &w.pose.nodes, &[toe, foot]);
    // One held point leaves the clip free to sweep the rest of the shoe
    // around it. A plant keeps its heading and swings back to the clip's.
    let heading = {
        let along = scratch.model[foot as usize].rotation * (offsets[1] - offsets[0]);
        let along = frame.transform_vector3(along).with_y(0.);
        (strides && along.length_squared() > 1e-10).then(|| og_core::math::atan2(along.x, along.z))
    };
    let keep = match (turn, prev.lock) {
        (Some(Turn::Step(t)), Lock::Turning(_, _, phase, _)) => (1. - t) / (1. - phase),
        (Some(Turn::Step(t)), _) => 1. - t,
        (_, Lock::Held(..) | Lock::Turning(..)) => 1.,
        (_, Lock::Releasing(_, t) | Lock::TurnRelease(_, t)) => {
            1. - (dt / (fl.release - t)).min(1.)
        }
        (_, Lock::Stepping(_, _, phase, _)) => 1. - (dt / (fl.release * (1. - phase))).min(1.),
        (_, Lock::Free) => 0.,
    };
    let mut twisted = false;
    let mut shoe = heading.map(|now| {
        let kept = prev.shoe.map_or(0., |[last, ..]| {
            let lag = match prev.lock {
                Lock::Held(..) => og_core::math::wrap_angle(last - now),
                _ => last,
            };
            twisted = lag.abs() > SWIVEL;
            lag.clamp(-SWIVEL, SWIVEL) * keep
        });
        let swing = og_core::facing::from_heading(kept);
        let ankle = scratch.model[foot as usize].translation;
        for node in [foot, toe].into_iter().take(1 + usize::from(toe != foot)) {
            let m = &mut scratch.model[node as usize];
            m.translation = ankle + swing * (m.translation - ankle);
            m.rotation = swing * m.rotation;
        }
        [kept, 0., 0.]
    });
    let foot_model = scratch.model[foot as usize];
    let animated = frame.transform_point3(foot_model.translation);
    let mut sole = offsets.map(|v| {
        if total > 0. {
            foot_model.rotation * (v / total)
        } else {
            Vec3::ZERO
        }
    });
    if fl.ankle_height > 0. {
        let down = sole[0].normalize_or(-Vec3::Y);
        let depth = fl.ankle_height / frame.transform_vector3(down).length().max(1e-6);
        let adjust = down * depth - sole[0];
        sole = sole.map(|s| s + adjust);
    }
    let tip = toe_support.map(|(node, local)| {
        let toe = scratch.model[node as usize];
        toe.translation - foot_model.translation + toe.rotation * (toe.scale * local)
    });
    let fixed = sole.map(|v| animated + frame.transform_vector3(v));
    let mut points = fixed;
    let (old, mut previous) = match sample {
        Some((_, last)) => (prev.lock, last),
        None => (Lock::Free, points),
    };
    // Ground projection corrects vertical bob. Don't drop a planted pivot
    // for that bob, but still reject a fast lift and travelling low strides.
    let projected = fl.ground_reach > 0. && sh.environment.is_some();
    let travel = [0, 1].map(|i| {
        let delta = points[i] - previous[i];
        if projected {
            if delta.y < -fl.ground_reach || delta.y > dt * 0.6 {
                return f32::INFINITY;
            }
            delta.with_y(0.).length()
        } else {
            delta.length()
        }
    });
    let contact = on.map(|weight| total > 0. && weight >= total * 0.5);
    let support = |i: usize| {
        // A small hysteresis keeps braking noise from flipping the pivot
        // to the raised heel for one frame. Lift and contact still gate it.
        let margin = if matches!(old, Lock::Held(_, j) if j == i) {
            1.1
        } else {
            1.
        };
        tracked && contact[i] && travel[i] <= dt * fl.max_plant_speed * margin
    };
    let mut pivot = match old {
        Lock::Held(_, i) if support(i) || fl.always_ground => Some(i),
        _ if support(1) && (!support(0) || travel[1] < travel[0]) => Some(1),
        _ if support(0) || fl.always_ground => Some(0),
        _ => None,
    };
    let hip = scratch.model[leg[0] as usize].translation;
    let knee = scratch.model[leg[1] as usize].translation;
    let length = frame.transform_vector3(hip - knee).length()
        + frame
            .transform_vector3(knee - foot_model.translation)
            .length();
    // A shoe on its way back lands where it is, not at the clip's point, and
    // only once it is near enough for the leg to stand on.
    let left = match old {
        Lock::Releasing(delta, t) | Lock::TurnRelease(delta, t) if strides => {
            delta * (1. - t / fl.release)
        }
        _ => Vec3::ZERO,
    };
    let away = left.with_y(0.);
    let astray = away.length() > 0.15 * length || left.y > 0.02 * length;
    if astray {
        pivot = None;
    }
    let mut settled = false;
    let mut rolling = false;
    let mut swivel = Vec3::ZERO;
    let mut swing_clearance = 0.;
    let mut heel_edge = None;
    let mut stopping = matches!(turn, Some(Turn::Watch(_)));
    if let Some(Gait {
        speed,
        idle,
        walk_weight,
    }) = gait
    {
        // A hard stop can pass through every walk weight in a few ticks.
        // Let braking keep its footprint instead of starting another roll.
        let braking = prev.gait_speed - speed > dt * 0.1 * 9.81;
        stopping |= idle && (braking || speed == 0.);
        let walking = walk_weight >= 0.5 && speed > 0. && !braking;
        // Braking and setting off reweight the clips, which carries even a
        // resting shoe: only the clips' own contact tells then.
        let shifting =
            braking || ((idle || walk_weight == 1.) && speed - prev.gait_speed > dt * 0.1 * 9.81);
        let carried = |i: usize| strides && shifting && contact[i];
        // Lengths scale with the leg; velocities with pendulum speed.
        // Measure clearance in the animation's floor plane. The ray below
        // projects that plane onto the actual step, slope or moving body.
        let scale = (9.81 * length).sqrt();
        let landing = 0.01 * length;
        let release = 0.025 * length;
        let blended = w.stance.iter().filter(|s| s.2 > 0.).count() > 1;
        let approach = dt * (fl.max_plant_speed + 0.25 * speed + 0.1 * scale);
        // A dipped toe can put the clip minimum below the entire flat stance.
        // Follow the blended shoe while the walk outweighs idle and run.
        let radius = if estimated { 0.6 } else { 0.25 } * sole[0].length();
        let skin = surface.and_then(|s| s.roll(&scratch.model));
        let estimated = estimated && skin.is_none();
        let back = skin.map_or_else(
            || (sole[0] - sole[1]).normalize_or_zero() * radius,
            |p| p[0] - sole[0],
        );
        let heel_height = points[0].y + frame.transform_vector3(back).y - frame.w_axis.y;
        let heel_strike = matches!(old, Lock::Free)
            && walking
            && heel_height <= landing * 0.5
            && points[0].y >= frame.w_axis.y - release
            && points[0].y + 0.5 * landing < points[1].y
            && points[0].y <= previous[0].y
            && travel[0] <= approach;
        // A walk/run blend can land on the forefoot without a heel strike.
        // Test descent on the ball before changing to the bending toe probe.
        let ball_strike = matches!(old, Lock::Free)
            && walking
            && !estimated
            && points[1].y < points[0].y
            && points[1].y <= frame.w_axis.y + 0.5 * landing
            && points[1].y < previous[1].y
            && travel[1] <= approach;
        // A retargeted clip can already report support before either ankle
        // probe crosses the floor. Start that plant on the shoe as well.
        let planted = skin.is_some() && walking && matches!(old, Lock::Free) && pivot.is_some();
        if let Some(tip) = skin.map(|p| p[1]).or(tip.filter(|_| surface.is_none()))
            && projected
            && turn.is_none()
            && (walking || (!idle && !braking))
            && (prev.roll_offset.is_some() || heel_strike || ball_strike || planted)
        {
            rolling = true;
            // Only a measured tip can take over from the heel. Otherwise
            // keep the known ball of the foot as the forward pivot.
            if heel_strike {
                settled = (previous[0].y - frame.w_axis.y).abs() <= release;
                previous[0] += frame.transform_vector3(back);
            }
            sole = [sole[0] + back, if estimated { sole[1] } else { tip }];
            points = sole.map(|v| animated + frame.transform_vector3(v));
        }
        let height = points.map(|p| p.y - frame.w_axis.y);
        let low = usize::from(height[1] < height[0]);
        let lift = height[low] > release
            || points[low].y - previous[low].y > dt * (0.15 * scale + 0.1 * speed).min(0.6);
        if rolling {
            // A toe rising from below the floor is still in contact.
            let supported = if heel_strike {
                low == 0
            } else if ball_strike {
                low == 1 && height[1] <= landing
            } else {
                (matches!(old, Lock::Held(..)) && carried(low))
                    || (points[low] - previous[low]).with_y(0.).length() <= approach
            };
            // A compressed heel can rise quickly as the sole flattens.
            // Don't carry that exception into toe-off on a terminal toe.
            let grounded = if estimated {
                low == 0 && height[0] <= 0.
            } else {
                height[low] <= landing
            };
            // Rolling on over the edge of a steep tip would carry the ball of
            // the foot along the ground: by then the toes have pushed off.
            let steep = strides
                && low == 1
                && skin.is_some_and(|p| {
                    let joint = scratch.model[toe as usize].translation;
                    let cap = frame.transform_vector3(joint - foot_model.translation - p[1]);
                    cap.y > TOE_OFF * cap.length()
                });
            pivot = (planted || (supported && !steep && (!lift || grounded))).then_some(low);
            if skin.is_some() && prev.roll_offset.is_some() && release > landing {
                // A flat shoe turns on the contact patch, not its extreme
                // tip. Share sideways travel while both ends touch, without
                // weakening the longitudinal lock during toe-off.
                let span = previous[1 - low] - previous[low];
                let side = Vec3::Y.cross(span).normalize_or_zero();
                let delta = points[1 - low] - points[low] - span;
                let flat = ((release - span.y.abs()) / (release - landing)).clamp(0., 1.);
                swivel = -0.5 * flat * side.dot(delta) * side;
            }
        } else if astray {
            pivot = None;
        } else if let Lock::Held(_, i) = old
            && (!lift || (stopping && contact[i]))
            && (stopping
                || !strides
                || carried(low)
                || travel[low] <= dt * (fl.max_plant_speed + speed))
        {
            // Blending to idle can raise and sweep a planted shoe. Trust the
            // clips' weighted support until the leg actually runs out of
            // reach. Otherwise a shoe that outruns the body is a low swing.
            pivot = Some(if height[i] <= height[low] + release {
                i
            } else {
                low
            });
        } else if pivot.is_none() && !lift && !matches!(old, Lock::Releasing(..)) && blended {
            let strike = height[0] <= 0. && height[1] <= landing && points[0].y <= previous[0].y;
            let settling = idle && height[low] <= landing;
            if (strike || settling) && travel[low] <= approach {
                pivot = Some(low);
                // Braking first becomes observable after the blend has
                // moved the foot. Keep its last low footprint in that case.
                settled = settling && (previous[low].y - frame.w_axis.y).abs() < landing;
            }
        }
        if tip.is_some() && surface.is_none() && projected && turn.is_none() {
            // Blending a stride into idle can sweep a raised heel's toe
            // along the floor. Preserve an arc without pinning the swing.
            let lift = (fixed[0].y - frame.w_axis.y).clamp(0., 0.15 * length);
            swing_clearance = 0.35 * lift * clearance_weight;
            if estimated && !rolling {
                heel_edge = Some(sole[0] + back * clearance_weight);
            }
        }
    }
    // A body that turns past what the leg twists pivots on the ball.
    if twisted && pivot == Some(0) && points[1].y - frame.w_axis.y < 0.025 * length {
        pivot = Some(1);
    }
    let mut swing = None;
    let mut step_lift = None;
    let settling = stopping || gait.as_ref().is_some_and(|g| g.idle);
    match (turn, old) {
        (_, Lock::Stepping(at, i, phase, _)) if settling => {
            // Aim at the live idle pose: it can still move as the blend ends.
            // Scale swing time with pendulum time and lift with step length.
            let distance = (points[i] - at).with_y(0.).length();
            let t = phase + dt / (0.12 + (distance / 9.81).sqrt());
            pivot = Some(i);
            if t < 1. {
                swing = Some((at, i, t));
                step_lift = Some(0.2 * distance * 4. * t * (1. - t));
            }
        }
        (Some(Turn::Watch(_)), Lock::Held(_, i)) if contact[i] => pivot = Some(i),
        (Some(Turn::Hold(_)), Lock::Held(_, i)) => pivot = Some(i),
        (Some(Turn::Land(_)), Lock::Turning(_, i, ..)) => pivot = Some(i),
        (Some(Turn::Step(t)), Lock::Held(at, i) | Lock::Turning(at, i, ..)) => {
            pivot = Some(i);
            swing = Some((at, i, t));
        }
        _ => {}
    }
    // Roll onto the other point from the last corrected footprint. Taking
    // the new anchor from the raw clip here would reintroduce its drift.
    let ray_at = match (old, pivot) {
        _ if let Some((at, i, t)) = swing => at.lerp(points[i], og_core::math::smoothstep01(t)),
        // The blend uses ankle-fixed probes. Carry the correction across
        // the change of coordinates rather than pinning the ball to the tip.
        (Lock::Held(at, i), Some(j))
            if let Some(offset) = prev.roll_offset
                && !rolling =>
        {
            at + offset + (fixed[j] - fixed[i])
        }
        (Lock::Held(at, i), Some(j)) => at + (previous[j] - previous[i]) + swivel,
        (_, Some(j)) if settled => previous[j] + away,
        (_, Some(j)) => points[j] + away,
        (_, None) => points[0],
    };
    let cast = |at: Vec3| -> Result<Option<SurfaceHit>> {
        if fl.weight <= 0. || fl.ground_reach <= 0. {
            return Ok(None);
        }
        sh.environment
            .as_ref()
            .map(|q| {
                q.raycast(
                    ctx,
                    at + Vec3::Y * fl.ground_reach,
                    -Vec3::Y,
                    2.0 * fl.ground_reach,
                    w.entity,
                )
            })
            .transpose()
            .map(Option::flatten)
    };
    let mut ground = cast(ray_at)?;
    // A static floor (None) owns its anchor just as a moving body does.
    let changed = !matches!(old, Lock::Free) && ground.and_then(|h| h.body) != prev.body;
    let ray_at = if changed {
        points[pivot.unwrap_or(0)]
    } else {
        ray_at
    };
    if changed
        && pivot.is_some()
        && matches!(old, Lock::Held(..) | Lock::Turning(..) | Lock::Stepping(..))
    {
        ground = cast(ray_at)?;
    }
    if gait.is_some()
        && fl.max_distance > 0.
        && let Some(i) = pivot
        && matches!(old, Lock::Held(..))
        && !changed
        && ground.map_or(ray_at, |h| h.point).distance(points[i]) > fl.max_distance
    {
        pivot = None;
        ground = cast(points[0])?;
    }
    let ground = ground.filter(|h| {
        h.normal.y > 1e-4
            && (step_lift.is_some()
                || fl.max_distance <= 0.
                || h.point.distance(points[pivot.unwrap_or(0)]) <= fl.max_distance)
    });
    let at = ground.map_or(ray_at, |hit| hit.point);
    // Release the previous correction, not a fixed world position. The
    // animated swing and root displacement continue from the first tick.
    let mut lock = match (old, pivot) {
        _ if fl.weight <= 0.
            || (fl.ground_reach > 0. && sh.environment.is_some() && ground.is_none()) =>
        {
            Lock::Free
        }
        _ if let Some((from, i, t)) = swing
            && step_lift.is_some()
            && !changed =>
        {
            Lock::Stepping(from, i, t, Vec3::ZERO)
        }
        (_, Some(i)) if fl.max_distance > 0. && at.distance(points[i]) > fl.max_distance => {
            match old {
                Lock::Held(anchor, i) if strides && !changed && fl.release > 0. => {
                    Lock::Releasing(anchor - previous[i], 0.)
                }
                _ => Lock::Free,
            }
        }
        _ if let Some((from, i, t)) = swing
            && !changed =>
        {
            Lock::Turning(from, i, t, Vec3::ZERO)
        }
        (_, Some(i)) => Lock::Held(at, i),
        (_, None) if changed => Lock::Free,
        (Lock::Held(anchor, i), None) if fl.release > 0. => {
            Lock::Releasing(anchor - previous[i], 0.)
        }
        (Lock::Releasing(delta, t), None) if t + dt < fl.release => Lock::Releasing(delta, t + dt),
        _ => Lock::Free,
    };
    // A swing can lose its plan, its support body or its reachable landing.
    // In all three cases fade the airborne correction, not the takeoff pivot.
    match old {
        Lock::Stepping(_, _, _, delta)
            if fl.release > 0.
                && (!settling
                    || changed
                    || !matches!(lock, Lock::Stepping(..) | Lock::Held(..))) =>
        {
            lock = Lock::TurnRelease(delta, 0.);
        }
        Lock::Turning(_, _, _, delta)
            if fl.release > 0.
                && (changed
                    || !matches!(
                        (turn, lock),
                        (Some(Turn::Step(_)), Lock::Turning(..))
                            | (Some(Turn::Land(_)), Lock::Held(..))
                    )) =>
        {
            lock = Lock::TurnRelease(delta, 0.);
        }
        // The shoe is down again: what is left of the fade would only drag it.
        Lock::TurnRelease(..) if strides && matches!(lock, Lock::Held(..)) => {}
        Lock::TurnRelease(delta, t) if t + dt < fl.release => {
            lock = Lock::TurnRelease(delta, t + dt);
        }
        _ => {}
    }
    if strides && projected && dt > 0. && surface.is_some() && !matches!(lock, Lock::Held(..)) {
        // Where the shoe really goes, its fading correction included: the
        // faster it sweeps, the higher the whole of it clears the floor.
        let i = usize::from(matches!(old, Lock::Held(_, 1)));
        let last = match (old, prev.roll_offset) {
            (Lock::Held(..), Some(offset)) => previous[i] + offset,
            _ => previous[i],
        };
        let mut sweep = (fixed[i] - last) / dt;
        if let Lock::Releasing(delta, t) | Lock::TurnRelease(delta, t) = lock {
            sweep -= delta / fl.release;
            // A foot left far behind steps home instead of dragging there.
            let u = t / fl.release;
            let far = (delta.with_y(0.).length() - 0.15 * length).max(0.);
            swing_clearance = swing_clearance.max(0.35 * far * 4. * u * (1. - u));
        }
        let fast = (sweep.with_y(0.).length() - fl.max_plant_speed).max(0.);
        swing_clearance = swing_clearance
            .max(0.04 * length * og_core::math::smoothstep01(fast / (9.81 * length).sqrt()));
    }
    // Ground clearance is independent of locking. A low travelling foot
    // can clear an uphill surface without losing any of its stride.
    let tilt = ground.map_or(Quat::IDENTITY, |h| {
        let normal = frame
            .transpose()
            .transform_vector3(h.normal)
            .normalize_or(Vec3::Y);
        // Fade slope tilt from the same ankle probes on the release tick
        // and throughout swing, even when the last pivot was a bent toe.
        let clearance = fixed
            .into_iter()
            .map(|p| (p - h.point).dot(h.normal))
            .fold(f32::INFINITY, f32::min);
        let blend = if matches!(lock, Lock::Held(..)) {
            1.
        } else {
            (1. - clearance / 0.05).clamp(0., 1.)
        };
        nlerp(Quat::IDENTITY, rotation_arc(Vec3::Y, normal), blend)
    });
    let soles = sole.map(|s| frame.transform_vector3(tilt * s));
    let mut target = match lock {
        Lock::Free => None,
        Lock::Held(at, i) => Some(at - soles[i]),
        Lock::Stepping(_, i, _, _) => Some(at - soles[i] + Vec3::Y * step_lift.unwrap()),
        Lock::Turning(_, i, t, _) => {
            let arc = 4. * t * (1. - t);
            Some(at - soles[i] + Vec3::Y * (0.06 * length * arc * arc))
        }
        Lock::Releasing(delta, t) | Lock::TurnRelease(delta, t) => {
            Some(animated + delta * (1. - t / fl.release))
        }
    };
    if let Some(h) = ground {
        let mut goal = target.unwrap_or(animated);
        let depth = match surface {
            Some(s) => s.depth(
                &scratch.model,
                frame.transpose().transform_vector3(h.normal),
                tilt,
            ),
            None => {
                let tip = tip.map(|v| {
                    let at = frame.transform_vector3(tilt * v);
                    if estimated {
                        soles[1].lerp(at, clearance_weight)
                    } else {
                        at
                    }
                });
                soles
                    .into_iter()
                    .chain(tip)
                    .chain(heel_edge.map(|v| frame.transform_vector3(tilt * v)))
                    .map(|s| -s.dot(h.normal))
                    .fold(f32::NEG_INFINITY, f32::max)
            }
        };
        let mut penetration = depth + (h.point - goal).dot(h.normal);
        // A pivot on the lower tread can leave the other end of the shoe
        // inside the riser. Keep the pivot's horizontal anchor and body;
        // only raise the IK target. Fade in the rise over a shoe's travel.
        if fl.step_height > 0. && h.normal.y > 0.999 && total > 0. {
            // Native clips only mark the ankle and toe bones. On a pitched
            // shoe the heel behind the ankle or the cap beyond the last
            // joint can reach the tread first. Extend clearance, not locks.
            if surface.is_none()
                && !estimated
                && let Some(tip) = tip
            {
                let [heel, ball] = offsets.map(|p| foot_model.rotation * (p / total));
                let back = (heel - ball).normalize_or_zero() * heel.length() * 0.4;
                for edge in [heel + back, tip + (tip - ball) * 0.12] {
                    let point = goal + frame.transform_vector3(tilt * edge);
                    penetration = penetration.max((h.point - point).dot(h.normal));
                }
            }
            let span = soles[1] - soles[0];
            let along = span.with_y(0.).normalize_or_zero() * span.length();
            let mut lift = 0.0f32;
            for end in [-0.65, 1.85] {
                let edge = goal + along * end;
                for i in 0..=4 {
                    let ahead = i as f32 / 4.;
                    let probe = edge + along * (end.signum() * ahead);
                    let Some(step) = cast(probe.with_y(h.point.y))? else {
                        continue;
                    };
                    let rise = step.point.y - h.point.y;
                    if step.normal.y >= 0.999 && rise > 0.001 && rise <= fl.step_height {
                        lift = lift.max(rise * (1. - ahead * 0.8));
                        break;
                    }
                }
            }
            penetration += lift;
        }
        if matches!(lock, Lock::Held(..)) {
            // Preserve the anchor in the contact plane as the shoe rolls.
            goal += h.normal * penetration.clamp(0., fl.ground_reach);
        } else {
            if let Lock::Releasing(_, t) = lock {
                swing_clearance *= ((t + dt) / (0.5 * fl.release)).min(1.);
            }
            goal.y += ((penetration + swing_clearance) / h.normal.y).clamp(0., fl.ground_reach);
        }
        target = Some(goal);
    }
    let mut foot_rot = unit(tilt * foot_model.rotation);
    let mut flat_toe = None;
    let mut lifted = None;
    let pelvis = w.asset.nodes[leg[0] as usize].parent;
    // Keep checking reach in the graph's idle state: a foot resting on a
    // lower stair may still be out of reach after the last fade settles.
    let check_reach = matches!(lock, Lock::Held(..)) && strides;
    let can_drop = fl.pelvis_drop > 0. && pelvis != NONE;
    // Hips that sank for a foot rise again over its release, not at once.
    let sunk = match prev.shoe {
        Some([_, _, last]) if strides && can_drop => {
            (last - fl.pelvis_drop * dt / fl.release.max(dt)).max(0.)
        }
        _ => 0.,
    };
    let pelvis_drop = match target {
        Some(tgt) if can_drop || strides => {
            // A tangential correction also costs reach. Intersect the hip's
            // world-down line with the leg's reach sphere in model space.
            let mut reach = hip.distance(knee) + knee.distance(foot_model.translation);
            if strides {
                reach *= (hip.distance(foot_model.translation) / reach).clamp(REACH, 1.);
            }
            let inverse = frame.inverse();
            let down = inverse.transform_vector3(-Vec3::Y);
            let to = inverse.transform_point3(tgt) - hip;
            // The heel lifts by turning about the toe joint, which stays.
            let ball = tilt * (scratch.model[toe as usize].translation - foot_model.translation);
            let side = Vec3::Y.cross(ball).normalize_or_zero();
            let rolls = check_reach
                && shoe.is_some()
                && w.asset.nodes[toe as usize].parent == foot
                && side != Vec3::ZERO;
            let steep = og_core::math::atan2(-ball.y, ball.with_y(0.).length());
            let turned = |lift: f32| og_core::math::quat_from_axis_angle(side, lift);
            let lift_from = |hip: Vec3| {
                if rolls && to.distance(hip) > reach {
                    heel_lift(-ball, hip - to - ball, reach, side).min((TIPTOE - steep).max(0.))
                } else {
                    0.
                }
            };
            // A walker leaves the foot behind it heel first and keeps its
            // hips up: sinking them would bend the knee it lands on. They
            // give what the heel cannot, until the other foot bears it.
            let last = prev.shoe.map_or(0., |s| s[1]);
            let leaves = (last > 0. || gait.as_ref().is_some_and(|g| g.speed > 0.))
                && to.dot(ball.with_y(0.)) < 0.;
            let short = if leaves {
                to + ball - turned(lift_from(down * sunk)) * ball
            } else {
                to
            };
            let needed = if leaves && relieved {
                0.
            } else {
                ik::support_drop(short, reach, down.normalize_or_zero()) / down.length().max(1e-6)
            };
            let drop = if can_drop {
                (animated.y - tgt.y).max(needed).clamp(0.0, fl.pelvis_drop)
                    * fl.weight.clamp(0.0, 1.0)
            } else {
                0.
            };
            let drop = drop.max(sunk);
            let mut ankle = to + hip;
            if let Some([_, lift, _]) = &mut shoe {
                *lift = (last - LOWER * dt / fl.release.max(dt)).max(lift_from(down * drop));
                if *lift > 0. {
                    let turned = turned(*lift);
                    ankle += ball - turned * ball;
                    foot_rot = unit(turned * foot_rot);
                    flat_toe = Some((toe, unit(tilt * scratch.model[toe as usize].rotation)));
                }
            }
            let hip = hip + down * drop;
            // A clamped IK solution cannot keep the promised pivot.
            if check_reach && ankle.distance(hip) > reach + 1e-4 {
                lock = if stopping
                    && matches!(old, Lock::Held(..))
                    && !changed
                    && let Lock::Held(at, i) = lock
                {
                    Lock::Stepping(at, i, 0., Vec3::ZERO)
                } else if fl.release > 0. {
                    Lock::Releasing(tgt - animated, 0.)
                } else {
                    ankle = inverse.transform_point3(animated.with_y(tgt.y.max(animated.y)));
                    Lock::Free
                };
            }
            let out = ankle - hip;
            if strides && !matches!(lock, Lock::Held(..)) && out.length() > reach {
                ankle = hip + out * (reach / out.length());
            }
            lifted = Some(frame.transform_point3(ankle));
            drop
        }
        _ => sunk,
    };
    if let Some(s) = &mut shoe {
        s[2] = pelvis_drop;
    }
    if let Lock::Turning(_, _, _, delta) | Lock::Stepping(_, _, _, delta) = &mut lock {
        *delta = target.unwrap() - animated;
    }
    target = lifted.or(target);
    fl.planted = contact[0] || contact[1];
    fl.locked = matches!(lock, Lock::Held(..));
    let mut state = LockState {
        skeleton: fl.skeleton,
        lock,
        gait_speed: if matches!(lock, Lock::Free | Lock::Held(..)) && turn.is_none() {
            gait.map_or(0., |g| g.speed)
        } else {
            0.
        },
        roll_offset: match lock {
            Lock::Held(_, i) if rolling => Some(fixed[i] - points[i]),
            _ => None,
        },
        facing: match turn {
            Some(Turn::Watch(h) | Turn::Hold(h) | Turn::Land(h)) if fl.locked => Some(h),
            _ => None,
        },
        sample: Some((foot, points)),
        shoe: match lock {
            Lock::Free => shoe.filter(|s| s[2] > 0.).map(|s| [0., 0., s[2]]),
            Lock::Held(..) => shoe.map(|[turn, lift, sink]| [heading.unwrap() + turn, lift, sink]),
            _ => shoe,
        },
        body: None,
        down: false,
    };
    if let Some(body) = ground.and_then(|h| h.body)
        && let Some(m) = body_frame(ctx, frames, body)
    {
        state.body = Some(body);
        state.transform(m.inverse());
    }
    Ok(PreparedFootLock {
        key,
        fl,
        foot,
        leg: [leg[0], leg[1], leg[2]],
        state,
        target,
        foot_rot,
        toe: flat_toe,
        local_sole: (fl.weight > 0. && foot_model.scale.abs().min_element() > 1e-8)
            .then(|| sole.map(|s| (foot_model.rotation.conjugate() * s) / foot_model.scale)),
        pelvis,
        pelvis_drop,
    })
}

/// Applies the shared maximum pelvis drop once for a skeleton before Pass 2.
pub(super) fn apply_pelvis_drop(w: &mut Work, pelvis: u32, drop: f32, scratch: &mut AnimScratch) {
    if pelvis == NONE || drop <= 0.0 {
        return;
    }
    let frame = w.world_matrix();
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    let parent = w.asset.nodes[pelvis as usize].parent;
    let pm = if parent == NONE {
        Mat4::IDENTITY
    } else {
        scratch.ensure_matrices(&w.asset, &w.pose.nodes)[parent as usize]
    };
    w.pose.nodes[pelvis as usize].translation +=
        (frame * pm).inverse().transform_vector3(-Vec3::Y * drop);
    scratch.mark_dirty_subtree(&w.asset, pelvis);
}

/// Pass 2 of two-pass `FootLock`: solves 2-bone leg IK and aligns foot orientation
/// onto the ground surface normal by tilting model-up `Vec3::Y -> normal`.
pub(super) fn apply_foot_lock(
    w: &mut Work,
    prep: &PreparedFootLock,
    limits: &Limits,
    scratch: &mut AnimScratch,
) {
    let Some(target) = prep.target else {
        return;
    };
    let frame = w.world_matrix();
    let to = frame.inverse().transform_point3(target);
    let weight = prep.fl.weight.clamp(0.0, 1.0);
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    let lim = chain_limits(w, &prep.leg, limits);
    ik::two_bone_with_scratch(
        &w.asset,
        &mut w.pose.nodes,
        &prep.leg,
        to,
        None,
        weight,
        &lim,
        scratch,
    );
    let parent = w.asset.nodes[prep.foot as usize].parent as usize;
    scratch.chain_model(&w.asset, &w.pose.nodes, &[parent as u32]);
    let local = unit(scratch.model[parent].rotation.conjugate() * prep.foot_rot);
    w.pose.nodes[prep.foot as usize].rotation =
        nlerp(w.pose.nodes[prep.foot as usize].rotation, local, weight);
    if let Some((toe, rotation)) = prep.toe {
        let bone = &mut w.pose.nodes[toe as usize].rotation;
        *bone = nlerp(*bone, unit(prep.foot_rot.conjugate() * rotation), weight);
    }
    scratch.mark_dirty_subtree(&w.asset, prep.leg[0]);
}

/// One hang this tick: `w`'s Transform turned so its +Y runs from the grip
/// towards the anchor (by `lay`, from upright) with its front towards
/// `facing`, and moved so the grip joint, as this tick's clips pose it,
/// sits at `point` in true world space (respecting `w.parent_world`); by
/// `weight` from the Transform it had. Its limbs' targets go into `reaches`,
/// by chain entity.
pub(super) fn hold(
    w: &mut Work,
    hang: &mut Hang,
    reaches: &mut BTreeMap<u64, Vec3>,
    scratch: &mut AnimScratch,
) -> Result<()> {
    let grip = joint(w, hang.grip, "og.Hang.grip")?;
    if w.transform.is_none() {
        return Ok(());
    }
    // The grip as this tick's clips pose it, or as the pose held since the
    // last evaluation does (og.Skeleton.updateEvery).
    scratch.chain_model(&w.asset, w.shown(), &[grip]);
    let g = scratch.model[grip as usize].translation;
    let world = w.world_matrix();
    let parent_world = w.parent_world;
    let Some(t) = w.transform.as_mut() else {
        return Ok(());
    };
    let has_parent = parent_world != Mat4::IDENTITY;
    let parent_rot = if has_parent {
        let (_, r, _) = parent_world.to_scale_rotation_translation();
        if r.is_finite() && r.length_squared() > 1e-12 {
            unit(r)
        } else {
            Quat::IDENTITY
        }
    } else {
        Quat::IDENTITY
    };
    let cur_world_rot = if has_parent {
        unit(parent_rot * t.quaternion)
    } else {
        t.quaternion
    };
    let weight = hang.weight.clamp(0.0, 1.0);
    let rope = hang.anchor - hang.point;
    let along = rope.normalize_or_zero();
    let lay = hang.lay.clamp(0.0, 1.0);
    let up = (Vec3::Y * (1.0 - lay) + along * lay)
        .try_normalize()
        .unwrap_or(Vec3::Y);
    // The front: `facing`, else the entity's own world front, less its part along up.
    let own = cur_world_rot * Vec3::Z;
    let want = if hang.facing.length_squared() > 0.0 {
        hang.facing
    } else {
        own
    };
    let front = (want - up * want.dot(up))
        .try_normalize()
        .or_else(|| (own - up * own.dot(up)).try_normalize())
        .unwrap_or_else(|| up.any_orthonormal_vector());
    let side = up.cross(front);
    let turned = unit(Quat::from_mat3(&og_core::glam::Mat3::from_cols(
        side, up, front,
    )));
    let from = world.transform_point3(g);
    let world_rot = nlerp(cur_world_rot, turned, weight);
    let at = from + (hang.point - from) * weight;
    if has_parent {
        let local_rot = unit(parent_rot.conjugate() * world_rot);
        let at_parent = parent_world.inverse().transform_point3(at);
        t.quaternion = local_rot;
        t.position = at_parent - local_rot * (t.scale * g);
    } else {
        t.quaternion = world_rot;
        t.position = at - world_rot * (t.scale * g);
    }
    for (i, &chain) in hang.limbs.as_slice().iter().enumerate() {
        if chain == 0 {
            continue;
        }
        let reach = hang.reach.as_slice().get(i).copied().unwrap_or(0.0);
        reaches.insert(chain, hang.point + along * reach);
    }
    hang.held = weight > 0.0;
    Ok(())
}

/// Joint limits by skeleton entity, then node.
pub(super) type Limits = BTreeMap<u64, BTreeMap<u32, JointLimit>>;

/// The node of joint `joint` of `w`'s skin, or an error naming `field`.
pub(super) fn joint(w: &Work, joint: u32, field: &str) -> Result<u32> {
    let skin = w.skeleton.skin;
    w.asset
        .joint_node(skin, joint)
        .ok_or_else(|| invalid(format!("{field} {joint} is not a joint of skin {skin}")))
}

/// Resolves unified bone name `bone` (taking precedence when non-empty) or
/// falls back to skin joint index `index`.
pub(super) fn resolve_bone(w: &Work, bone: &Str64, index: u32, field: &str) -> Result<u32> {
    w.asset
        .resolve_bone(w.skeleton.skin, bone, index, false, field)
}

/// The limits of `nodes` on `w`'s skeleton, aligned with them (empty when
/// none is limited, so the solvers take their unlimited path).
fn chain_limits(w: &Work, nodes: &[u32], limits: &Limits) -> Vec<Option<JointLimit>> {
    let Some(limits) = limits.get(&w.entity.to_bits()) else {
        return Vec::new();
    };
    if !nodes.iter().any(|n| limits.contains_key(n)) {
        return Vec::new();
    }
    nodes.iter().map(|n| limits.get(n).copied()).collect()
}

/// A point of `space` in the skeleton's model space (world: the inverse
/// of the entity's Transform).
fn model_point(space: u32, frame: Mat4, p: Vec3) -> Vec3 {
    match space {
        IK_WORLD => frame.inverse().transform_point3(p),
        _ => p,
    }
}

/// A direction of `space` in the skeleton's model space.
fn model_direction(space: u32, frame: Mat4, v: Vec3) -> Vec3 {
    match space {
        IK_WORLD => frame.inverse().transform_vector3(v),
        _ => v,
    }
}

/// Where joint `n`'s tail is in its own frame: the next joint of `chain`
/// after it, else its first child, else its parent bone continued at the
/// same length (the rest pose's).
pub(super) fn tail_of(asset: &SkeletonAsset, pose: &[Trs], chain: &[u32], i: usize) -> Vec3 {
    let n = chain[i];
    let child = chain.get(i + 1).copied().or_else(|| {
        asset
            .nodes
            .iter()
            .position(|c| c.parent == n)
            .map(|c| c as u32)
    });
    match child {
        Some(c) => pose[c as usize].translation,
        None => {
            let rest = &asset.nodes[n as usize].rest;
            let s = rest.scale;
            let along = rest.rotation.conjugate() * rest.translation;
            if s.x != 0.0 && s.y != 0.0 && s.z != 0.0 {
                along / s
            } else {
                Vec3::ZERO
            }
        }
    }
}

/// A spring collider placed for one chain: in the spring's frame, a
/// segment (a point for a sphere) and the distance a tail keeps from it.
struct Placed {
    a: Vec3,
    b: Vec3,
    reach: f32,
    normal: Option<Vec3>,
}

/// Closest points, including parallel and zero-length collider segments.
fn closest_segments(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> (Vec3, Vec3) {
    let (u, v, r) = (b - a, d - c, a - c);
    let (uu, vv, uv, ur, vr) = (u.dot(u), v.dot(v), u.dot(v), u.dot(r), v.dot(r));
    if vv == 0.0 {
        return (og_core::math::closest_on_segment(c, a, b), c);
    }
    if uu == 0.0 {
        return (a, og_core::math::closest_on_segment(a, c, d));
    }
    let denom = uu * vv - uv * uv;
    let mut s = if denom > 0.0 {
        ((uv * vr - ur * vv) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = (uv * s + vr) / vv;
    if t < 0.0 {
        s = (-ur / uu).clamp(0.0, 1.0);
    }
    if t > 1.0 {
        s = ((uv - ur) / uu).clamp(0.0, 1.0);
    }
    (a + u * s, c + v * t.clamp(0.0, 1.0))
}

/// One spring chain this tick: each joint's tail, top first, stepped
/// towards where the pose (with the joints above already swung) puts it,
/// held at the bone's length, pushed out of the colliders it meets (and
/// held at the length again), and the joint turned to point at it.
#[allow(clippy::too_many_arguments)]
pub(super) fn spring(
    w: &mut Work,
    sb: &mut SpringBone,
    prev: Option<&SpringState>,
    colliders: &[(u32, SpringCollider)],
    limits: &Limits,
    environment: Option<&dyn AnimationEnvironment>,
    dt: f32,
    scratch: &mut AnimScratch,
) -> Result<SpringState> {
    let node = resolve_bone(w, &sb.bone, sb.joint, "og.SpringBone.joint")?;
    let bones = sb.bones.clamp(1, 16);
    let Some(chain) = ik::chain(&w.asset, node, bones - 1) else {
        return Err(invalid(format!(
            "og.SpringBone: joint {} has fewer than {} joints above it",
            sb.joint,
            bones - 1
        )));
    };
    let frame = match sb.space {
        SPRING_WORLD => w.world_matrix(),
        _ => Mat4::IDENTITY,
    };
    let to_model = frame.inverse();
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    let matrices = scratch.ensure_matrices(&w.asset, &w.pose.nodes);
    let root = (frame * matrices[chain[0] as usize]).transform_point3(Vec3::ZERO);
    let prev = prev.filter(|p| {
        p.tails.len() == chain.len()
            && (sb.teleport_distance <= 0.0 || p.root.distance(root) <= sb.teleport_distance)
    });
    let (k, c) = (sb.stiffness.max(0.0), sb.drag.max(0.0));
    let weight = sb.weight.clamp(0.0, 1.0);
    // The colliders of this skeleton the chain is kept out of, placed in
    // the spring's frame from the pose as it is when the chain starts.
    let scale = |m: Mat4| {
        m.x_axis
            .truncate()
            .length()
            .max(m.y_axis.truncate().length())
            .max(m.z_axis.truncate().length())
    };
    let radius = sb.radius.max(0.0);
    let placed: Vec<Placed> = colliders
        .iter()
        .filter(|(_, c)| c.skeleton == sb.skeleton && c.layers & sb.colliders != 0)
        .map(|&(node, c)| {
            let m = frame * matrices[node as usize];
            let a = m.transform_point3(c.offset);
            let b = if c.shape == SPRING_CAPSULE {
                m.transform_point3(c.tail)
            } else {
                a
            };
            Placed {
                a,
                b,
                reach: c.radius.max(0.0) * scale(m),
                normal: (c.shape == SPRING_PLANE).then(|| {
                    m.inverse()
                        .transpose()
                        .transform_vector3(c.tail)
                        .normalize_or_zero()
                }),
            }
        })
        .collect();
    let mut parent = match w.asset.nodes[chain[0] as usize].parent {
        NONE => Mat4::IDENTITY,
        p => matrices[p as usize],
    };
    let world_query = if sb.world_colliders != 0 {
        environment
    } else {
        None
    };
    let mut tails = Vec::with_capacity(chain.len());
    for (i, &n) in chain.iter().enumerate() {
        let tail = if i + 1 == chain.len() && sb.tail_offset != Vec3::ZERO {
            sb.tail_offset
        } else {
            tail_of(&w.asset, &w.pose.nodes, &chain, i)
        };
        let local = w.pose.nodes[n as usize];
        let m = parent * local.to_mat4();
        let head = frame.transform_point3(m.transform_point3(Vec3::ZERO));
        let target = frame.transform_point3(m.transform_point3(tail));
        let segment_radius = radius * scale(frame * m);
        let length = (target - head).length();
        let (mut x, mut v) = prev.map_or((target, Vec3::ZERO), |p| p.tails[i]);
        if length < 1e-6 {
            // No bone to swing.
            tails.push((target, Vec3::ZERO));
            parent = m;
            continue;
        }
        let x0 = x;
        if dt > 0.0 {
            let wind = environment.map_or(Vec3::ZERO, |p| {
                let at = if sb.space == SPRING_WORLD {
                    x
                } else {
                    w.world_matrix().transform_point3(x)
                };
                let wind = p.wind_at(at);
                if sb.space == SPRING_WORLD {
                    wind
                } else {
                    w.world_matrix().inverse().transform_vector3(wind)
                }
            });
            v = (v + ((target - x) * k + sb.gravity + wind * sb.wind) * dt)
                / (1.0 + dt * (c + sb.wind.max(0.0)) + dt * dt * k);
            if sb.max_speed > 0.0 {
                v = v.clamp_length_max(sb.max_speed);
            }
            x += v * dt;
        }
        // Held at the bone's length from the head.
        let hold = |x: Vec3| {
            let d = x - head;
            let l = d.length();
            if l > 1e-9 {
                head + d * (length / l)
            } else {
                target
            }
        };
        x = hold(x);
        // Out of every collider it meets, in order, still at the length.
        for _ in 0..4 {
            for p in &placed {
                let reach = p.reach + segment_radius;
                if let Some(normal) = p.normal {
                    let distance = (x - p.a).dot(normal);
                    if distance < reach {
                        x = hold(x + normal * (reach - distance));
                    }
                    continue;
                }
                // Closest points of the whole bone and collider segments.
                let (on_bone, near) = closest_segments(head, x, p.a, p.b);
                if on_bone.distance(near) < reach {
                    let fraction = ((on_bone - head).length() / length).max(1e-4);
                    let normal = (on_bone - near)
                        .normalize_or((target - head).cross(Vec3::X).normalize_or(Vec3::Z));
                    x = hold(x + normal * ((reach - on_bone.distance(near)) / fraction));
                }
            }
            if let Some(q) = &world_query {
                let world = if sb.space == SPRING_WORLD {
                    Mat4::IDENTITY
                } else {
                    w.world_matrix()
                };
                let a = world.transform_point3(head);
                let b = world.transform_point3(x);
                let reach = radius * scale(w.world_matrix() * m);
                let hit = q.cast_sphere(a, b, reach, sb.world_colliders, w.entity)?;
                if let Some(hit) = hit {
                    let penetration = (hit.point + hit.normal * reach - b).dot(hit.normal);
                    if penetration > 0.0 {
                        x = hold(
                            world
                                .inverse()
                                .transform_point3(b + hit.normal * penetration),
                        );
                    }
                }
            }
        }
        let from = local.rotation * (local.scale * tail);
        let to = parent
            .inverse()
            .transform_point3(to_model.transform_point3(x))
            - local.translation;
        let mut swung = unit(rotation_arc(from, to) * local.rotation);
        if let Some(limit) = limits.get(&sb.skeleton).and_then(|l| l.get(&n)) {
            swung = limit.clamp(w.asset.nodes[n as usize].rest.rotation, swung);
        }
        w.pose.nodes[n as usize].rotation = nlerp(local.rotation, swung, weight);
        parent *= w.pose.nodes[n as usize].to_mat4();
        // Constraints and blend weight can change the actual tail. Persist
        // that tail rather than integrating from an unreachable position.
        let actual = frame.transform_point3(parent.transform_point3(tail));
        sb.lag = sb.lag.max((actual - target).length());
        if dt > 0.0 {
            v = (actual - x0) / dt;
        }
        if sb.max_speed > 0.0 {
            v = v.clamp_length_max(sb.max_speed);
        }
        tails.push((actual, v));
    }
    scratch.mark_dirty_subtree(&w.asset, chain[0]);
    Ok(SpringState {
        skeleton: sb.skeleton,
        space: sb.space,
        root,
        tails,
    })
}

// Only authored IK uses the anatomical defaults. Contact corrections over
// captured motion continue to use the game's explicit limits alone.
fn ik_limits(w: &Work, nodes: &[u32], sh: &Shared) -> Vec<Option<JointLimit>> {
    let rig = sh.twist_rig(w.skeleton.asset, &w.asset);
    let overrides = sh.limits.get(&w.entity.to_bits());
    nodes
        .iter()
        .map(|n| {
            overrides
                .and_then(|m| m.get(n))
                .or_else(|| rig.limits.get(n))
                .copied()
        })
        .collect()
}

pub(super) fn aim(
    w: &mut Work,
    look: &mut LookAt,
    sh: &Shared,
    scratch: &mut AnimScratch,
) -> Result<()> {
    let node = resolve_bone(w, &look.bone, look.joint, "og.LookAt.joint")?;
    let bones = look.bones.clamp(1, 8);
    let Some(nodes) = ik::chain(&w.asset, node, bones - 1) else {
        return Err(invalid(format!(
            "og.LookAt: joint {} has fewer than {} joints above it",
            look.joint,
            bones - 1
        )));
    };
    let frame = w.world_matrix();
    let target = model_point(look.space, frame, look.target);
    let up = (look.up != Vec3::ZERO).then(|| model_direction(look.space, frame, look.up));
    let lim = ik_limits(w, &nodes, sh);
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    look.clamped = ik::look_at_with_scratch(
        &w.asset,
        &mut w.pose.nodes,
        &nodes,
        target,
        up,
        look,
        &lim,
        scratch,
    );
    scratch.mark_dirty_subtree(&w.asset, nodes[0]);
    Ok(())
}

pub(super) fn solve(
    w: &mut Work,
    chain: &mut IkChain,
    sh: &Shared,
    scratch: &mut AnimScratch,
) -> Result<()> {
    let tip = resolve_bone(w, &chain.bone, chain.tip, "og.IkChain.tip")?;
    let bones = if chain.solver == IK_TWO_BONE {
        2
    } else {
        chain.bones.max(1)
    };
    let Some(nodes) = ik::chain(&w.asset, tip, bones) else {
        return Err(invalid(format!(
            "og.IkChain: joint {} has fewer than {bones} bones above it",
            chain.tip
        )));
    };
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    let origin = if chain.space == IK_MODEL && !chain.origin_bone.as_str().is_empty() {
        let node = resolve_bone(w, &chain.origin_bone, 0, "og.IkChain.originBone")?;
        scratch.chain_model(&w.asset, &w.pose.nodes, &[node]);
        scratch.model[node as usize].translation
    } else {
        Vec3::ZERO
    };
    let mut basis = Quat::IDENTITY;
    if chain.space == IK_MODEL && !chain.axis_bone.as_str().is_empty() {
        let node = resolve_bone(w, &chain.axis_bone, 0, "og.IkChain.axisBone")?;
        scratch.chain_model(&w.asset, &w.pose.nodes, &[node]);
        let axis = scratch.model[node as usize].translation - origin;
        if axis.x * axis.x + axis.z * axis.z > 1e-12 {
            let yaw = og_core::math::atan2(-axis.z, axis.x);
            basis = og_core::math::quat_from_axis_angle(Vec3::Y, yaw);
        }
    }
    let frame = w.world_matrix();
    let to_model = |p: Vec3| basis * model_point(chain.space, frame, p) + origin;
    let target = to_model(chain.target);
    let weight = chain.weight.clamp(0.0, 1.0);
    let lim = ik_limits(w, &nodes, sh);
    let result = if chain.solver == IK_TWO_BONE {
        let pole = (chain.pole != Vec3::ZERO).then(|| to_model(chain.pole));
        ik::two_bone_with_scratch(
            &w.asset,
            &mut w.pose.nodes,
            &nodes,
            target,
            pole,
            weight,
            &lim,
            scratch,
        )
    } else {
        ik::fabrik_with_scratch(
            &w.asset,
            &mut w.pose.nodes,
            &nodes,
            target,
            chain.iterations,
            chain.tolerance,
            weight,
            &lim,
            scratch,
        )
    };
    scratch.mark_dirty_subtree(&w.asset, nodes[0]);
    let rot_w = chain.rotation_weight.clamp(0.0, 1.0) * weight;
    if rot_w > 0.0 && chain.target_rotation.length_squared() > 1e-8 {
        let target_rot = unit(chain.target_rotation);
        let model_rot = if chain.space == IK_WORLD {
            let (_, frame_rot, _) = frame.to_scale_rotation_translation();
            let fr = if frame_rot.is_finite() && frame_rot.length_squared() > 1e-12 {
                unit(frame_rot)
            } else {
                Quat::IDENTITY
            };
            unit(fr.conjugate() * target_rot)
        } else {
            basis * target_rot
        };
        let parent = w.asset.nodes[tip as usize].parent;
        let parent_rot = if parent == NONE {
            Quat::IDENTITY
        } else {
            scratch.chain_model(&w.asset, &w.pose.nodes, &[parent]);
            scratch.model[parent as usize].rotation
        };
        let local = unit(parent_rot.conjugate() * model_rot);
        let local = nlerp(w.pose.nodes[tip as usize].rotation, local, rot_w);
        w.pose.nodes[tip as usize].rotation =
            lim.last().copied().flatten().map_or(local, |limit| {
                limit.clamp(w.asset.nodes[tip as usize].rest.rotation, local)
            });
        scratch.mark_dirty_subtree(&w.asset, tip);
    }
    chain.error = result.error;
    chain.reached = result.reachable && result.error <= chain.tolerance;
    Ok(())
}
