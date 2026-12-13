//! What the world shows of each agent ([`Seen`]) and the goal the model is
//! asked for next ([`predict`]).

use super::*;

/// How far ahead of the simulation the model's next goal is placed.
pub(crate) const HORIZON: f32 = 1.2;
/// Below this speed over the ground, m/s, a Transform stands: the drawn
/// pose holds where it is.
pub(crate) const HOLD_SPEED: f32 = 0.05;
/// Maximum horizontal speed requested from the motion model for a non-driven
/// agent, m/s (higher Transform speeds are absorbed by playback [`Shown::warp`]).
const MAX_NON_DRIVEN_SPEED: f32 = 4.5;
/// Speed below which a non-driven agent leaves a walk/run gait for its held pose.
const STOP_SPEED: f32 = 0.15;
/// Hysteresis margin below [`RUN_SPEED`] before a non-driven run drops to walk.
const RUN_HYSTERESIS: f32 = 0.4;
/// The shortest model goal, s: [`MIN_TOKENS`] tokens less the frames at
/// their boundaries ([`token_counts`]).
pub(crate) const MIN_SEGMENT: f32 =
    (MIN_TOKENS * POSES_PER_TOKEN - 2 * BOUNDARY_FRAMES - 1) as f32 / RATE;

/// What an agent is doing, as [`Footing`] counts it: a walk or a run (by
/// the speed it asks for), a turn, a jump's takeoff, flight or landing,
/// or holding a pose. Without such a goal, by the Transform's `speed` over
/// the ground, as the drawn pose is: moved by the game, a walk or a run;
/// standing, holding a pose.
pub(crate) fn segment_of(agent: Option<&super::Agent>, drive: bool, speed: f32) -> &'static str {
    let moved = || match speed {
        s if s >= RUN_SPEED => "run",
        s if s >= HOLD_SPEED => "walk",
        _ => "hold",
    };
    let Some(c) = agent.and_then(|g| g.current) else {
        return moved();
    };
    match c.goal.kind {
        Kind::WalkTo if c.goal.speed >= RUN_SPEED => "run",
        Kind::WalkTo => "walk",
        Kind::Face | Kind::Place if drive => "turn",
        Kind::Jump => match c.jump.map(|j| j.stage) {
            Some(JumpStage::Air) => "air",
            Some(JumpStage::Landed) => "landing",
            _ => "takeoff",
        },
        _ => moved(),
    }
}

/// One og.MotionAgent as this frame reads it.
#[derive(Clone)]
pub(crate) struct Seen {
    pub(crate) entity: u64,
    pub(crate) settings: Settings,
    pub(crate) position: Vec3,
    pub(crate) rotation: glam::Quat,
    pub(crate) scale: f32,
    pub(crate) skeleton: u64,
    pub(crate) skin: u32,
    pub(crate) authored: bool,
    /// og.render.snap (or the probe's teleport) asked for in the last tick:
    /// a move it made is a cut ([`Shown::cut`]).
    pub(crate) snapped: bool,
}

pub(crate) fn seen(eng: &Engine) -> Vec<Seen> {
    let Ok(world) = eng.world_ref() else {
        return Vec::new();
    };
    let st = eng.state.borrow();
    let (Some(agent), Some(transform), Some(skeleton)) = (
        st.layouts.get(AGENT),
        st.layouts.get("og.Transform"),
        st.layouts.get("og.Skeleton"),
    ) else {
        return Vec::new();
    };
    let (Ok(tid), Ok(sid)) = (
        world.id_by_name("og.Transform"),
        world.id_by_name("og.Skeleton"),
    ) else {
        return Vec::new();
    };
    crate::bind::physics_ext::Reader::World(&world)
        .typed_rows::<record::MotionAgent>(Some(agent))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(bits, a)| {
            let e = og_ecs::Entity::from_bits(bits);
            let t: record::Transform = transform.read(&world.get_bytes(e, tid).ok()?).ok()?;
            let s: record::Skeleton = skeleton.read(&world.get_bytes(e, sid).ok()?).ok()?;
            let (position, rotation) = transform_of(&t);
            Some(Seen {
                entity: bits,
                settings: Settings::of(&a),
                position,
                rotation,
                scale: t.scale.x,
                skeleton: s.asset,
                skin: s.skin,
                authored: world.has::<og_anim::AnimationPlayer>(e).unwrap_or(false)
                    || world.has::<og_anim::AnimationGraph>(e).unwrap_or(false),
                snapped: false,
            })
        })
        .collect()
}

/// Whether library pose `pose` is one [`gait`] gives.
pub(crate) fn is_gait(pose: usize) -> bool {
    pose == gait(0.0) || pose == gait(RUN_SPEED)
}

/// The pose a moving character is in at `speed`.
pub(crate) fn gait(speed: f32) -> usize {
    if speed >= RUN_SPEED { 2 } else { 1 }
}

/// The library pose a driven agent is in, moving at `speed`: a place or
/// pose goal asks for its own pose even while the mover carries the
/// character there; only a walk is walked or run.
pub(crate) fn pose_of(agent: &super::Agent, speed: f32) -> usize {
    match agent.current {
        // A jump asks for the library's jump through the preparation and
        // the rise, so the model reaches it at the apex, then for the
        // jump's pose from the fall on.
        Some(c) if c.goal.kind == Kind::Jump => match c.jump {
            Some(j)
                if j.stage == JumpStage::Landed
                    || (j.stage == JumpStage::Air && j.velocity <= 0.0) =>
            {
                c.goal.pose as usize
            }
            _ => JUMP,
        },
        Some(c) if matches!(c.goal.kind, Kind::Place | Kind::Pose) => c.goal.pose as usize,
        // A walk is walked or run at the speed it asks for, through its
        // start and its braking: a run that brakes into a jump is a run.
        Some(c) if c.goal.kind == Kind::WalkTo && speed > 0.3 => gait(c.goal.speed),
        _ if speed > 0.3 => gait(speed),
        Some(c) if c.goal.kind == Kind::WalkTo => c.goal.pose as usize,
        _ => agent.hold as usize,
    }
}

/// The next model goal of an agent whose generated frames run `queued`
/// seconds past now: where and facing which way the simulation will have
/// it, the library pose it will be in, how many seconds after those
/// frames that is, and the velocity it will have there (a gait's goal is
/// reached in passing, [`Goal::travelling`]). A driven agent's mover is run past the queued frames,
/// then on to where its pose first changes, at most [`HORIZON`]:
/// the model reaches each pose of the course in
/// turn (a run, then the jump at its landing) when the simulation does,
/// instead of skipping a short goal for the one after it.
pub(crate) fn predict(
    goals: &Goals,
    a: &Seen,
    shown: &Shown,
    context: &[Pose; 4],
    queued: f32,
) -> (Vec3, f32, usize, f32, Vec3) {
    let h0 = facing::heading(a.rotation);
    match goals.agents.get(&a.entity) {
        Some(agent) if a.settings.drive => {
            let mut agent = agent.clone();
            let (mut p, mut h) = (a.position, h0);
            let step = 1.0 / RATE;
            for _ in 0..(queued * RATE) as usize {
                advance(&mut agent, &a.settings, &mut p, &mut h, step);
            }
            // The rest of the pose the last goal asked for (the walk or run
            // the model is in, or a held pose) merges into the next when
            // less than the shortest generation of it is left: asked for on
            // its own, the model spends that generation on it and falls
            // behind the simulation, and the goal after asks it to lunge. A
            // new pose keeps its goal however short, a change of gait (a
            // run between two walks) included, and a jump's rise keeps its
            // own: the model reaches the jump's pose at the apex.
            let last_asked = shown.issued.back().map(|i| i.pose);
            let carries_on = |pose: usize| pose != JUMP && last_asked == Some(pose);
            let mut last = None;
            let mut velocity = Vec3::ZERO;
            for k in 0..(HORIZON * RATE) as usize {
                let (p0, h0) = (p, h);
                advance(&mut agent, &a.settings, &mut p, &mut h, step);
                let v = Vec3::new(p.x - p0.x, 0.0, p.z - p0.z) / step;
                let pose = pose_of(&agent, (p - p0).length() / step);
                if let Some(prev) = last
                    && pose != prev
                    && (k as f32 * step >= MIN_SEGMENT || !carries_on(prev))
                {
                    return (p0, h0, prev, k as f32 * step, velocity);
                }
                last = Some(pose);
                velocity = v;
            }
            (p, h, last.unwrap_or(agent.hold as usize), HORIZON, velocity)
        }
        agent => {
            // Non-driven agents (NavAgent, Crowd, character controllers, game
            // scripts) do not follow the model's earlier targets, so the
            // Transform can lead or lag the model's context by metres. Place
            // the next HORIZON segment relative to the model's own context
            // hips and velocity (ramped under ACCELERATION) so the model
            // never lunges to catch up or snaps backwards on a stop; rerooting
            // places the drawn hips on the Transform regardless.
            let c0 = context[0].positions[0];
            let c3 = context[3].positions[0];
            let ctx_pos = Vec3::new(c3[0], a.position.y, c3[2]);
            let ctx_vel = (Vec3::new(c3[0] - c0[0], 0.0, c3[2] - c0[2]) * (RATE / 3.0))
                .clamp_length_max(MAX_NON_DRIVEN_SPEED);
            let v = Vec3::new(shown.velocity.x, 0.0, shown.velocity.z);
            let speed = v.length();
            let prev_pose = shown.issued.back().map(|i| i.pose);
            let moving = match prev_pose {
                Some(p) if is_gait(p) => speed >= STOP_SPEED,
                _ => speed > 0.3,
            };
            let pose = if moving {
                match prev_pose {
                    Some(p) if p == gait(RUN_SPEED) => {
                        if speed < RUN_SPEED - RUN_HYSTERESIS {
                            gait(0.0)
                        } else {
                            gait(RUN_SPEED)
                        }
                    }
                    _ => gait(speed),
                }
            } else {
                agent.map_or(0, |g| match g.current {
                    Some(c) if c.goal.kind == Kind::Pose => c.goal.pose as usize,
                    _ => g.hold as usize,
                })
            };
            let (v_target, heading) = if moving {
                let strafe_heading = agent
                    .and_then(|g| g.current)
                    .filter(|c| c.goal.kind == Kind::WalkTo)
                    .and_then(|c| c.goal.facing_heading);
                let heading = if strafe_heading.is_some() {
                    h0
                } else {
                    facing::heading_of(v.x, v.z)
                };
                let max_speed = if pose == gait(RUN_SPEED) {
                    MAX_NON_DRIVEN_SPEED
                } else {
                    RUN_SPEED
                };
                (v.clamp_length_max(max_speed), heading)
            } else {
                (Vec3::ZERO, h0)
            };
            let dv = v_target - ctx_vel;
            let t_acc = (dv.length() / crate::bind::motion::ACCELERATION).min(HORIZON);
            let delta = v_target * HORIZON - 0.5 * dv * t_acc;
            (ctx_pos + delta, heading, pose, HORIZON, v_target)
        }
    }
}

/// How far `v` leans from straight up, rad.
pub(crate) fn lean_of(v: Vec3) -> f32 {
    og_core::math::acos(v.normalize_or_zero().y.clamp(-1.0, 1.0))
}
