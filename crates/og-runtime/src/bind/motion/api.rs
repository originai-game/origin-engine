//! The og.motion calls.

use super::*;

/// The entity's og.MotionAgent settings, refused for an entity without one.
/// Inside a system they are read as `world.get` reads them there: the
/// system declares og.MotionAgent among its reads.
pub(super) fn agent_of(eng: &Engine, e: Entity) -> Result<Settings, String> {
    let (alive, has) = match crate::engine::running(eng.id) {
        Some(f) => {
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            let id = ctx.id_by_name(AGENT).ok();
            let has = id.is_some_and(|id| ctx.components_of(e).is_ok_and(|c| c.contains(&id)));
            (ctx.is_alive(e), has)
        }
        None => {
            let w = eng.world_ref()?;
            let id = w.id_by_name(AGENT).ok();
            let has = id.is_some_and(|id| w.components_of(e).is_ok_and(|c| c.contains(&id)));
            (w.is_alive(e), has)
        }
    };
    if !alive {
        return Err(format!("entity {} is not alive", e.to_bits()));
    }
    if !has {
        return Err(format!("entity {} has no og.MotionAgent", e.to_bits()));
    }
    let agent: wire::record::MotionAgent =
        crate::host::api::component_read_typed(eng.id, e.to_bits() as f64, AGENT)?;
    Ok(Settings::of(&agent))
}

pub(super) fn pose_named(pose: &str) -> Result<u32, String> {
    let name = if pose.is_empty() { "idle" } else { pose };
    pose_index(name).map(|i| i as u32).ok_or_else(|| {
        format!(
            "'{name}' is not a pose of the motion library: {}",
            POSES.join(", ")
        )
    })
}

pub(super) fn finite(p: Vec3, what: &str) -> Result<Vec3, String> {
    if p.is_finite() {
        Ok(p)
    } else {
        Err(format!("{what} is not finite"))
    }
}

/// `key` of the desc `raw` when it is given (not absent or null): the
/// typed `value` read from it.
pub(super) fn given(raw: &wire::WireValue, key: &str, value: f32) -> Option<f32> {
    let present = match raw {
        wire::WireValue::Object(fields) => fields
            .get(key)
            .is_some_and(|v| !matches!(v, wire::WireValue::Null)),
        _ => false,
    };
    present.then_some(value)
}

/// Queues a goal made from the desc, read as `T` (and its open wire value, for
/// fields whose absence means something), and the agent's settings.
pub(super) fn queue<T: wire::FromWire + Default>(
    world: u32,
    entity: f64,
    desc: Option<&[u8]>,
    make: impl FnOnce(T, &wire::WireValue, &Settings) -> Result<Goal, String>,
) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        let s = agent_of(&eng, e)?;
        let raw = wire::decode::<wire::WireValue>(desc, "desc")?;
        let goal = make(wire::decode(desc, "desc")?, &raw, &s)?;
        if !goal.heading.is_finite() || !goal.duration.is_finite() || goal.duration < 0.0 {
            return Err(
                "the goal's heading or duration is not a finite, non-negative number".into(),
            );
        }
        lock(&shared(&eng))
            .agents
            .entry(e.to_bits())
            .or_default()
            .queue
            .push_back(goal);
        Ok(())
    })()
}

pub(super) fn need_drive(s: &Settings, what: &str) -> Result<(), String> {
    if s.drive {
        Ok(())
    } else {
        Err(format!(
            "og.motion.{what} moves the character, and its og.MotionAgent.drive is off: turn drive on, or move og.Transform yourself and queue og.motion.pose"
        ))
    }
}

pub fn og_motion_pose(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    queue(world, entity, desc, |d: PoseGoalDesc, _, _| {
        Ok(Goal {
            kind: Kind::Pose,
            pose: pose_named(&d.pose)?,
            target: Vec3::ZERO,
            heading: 0.0,
            duration: d.duration,
            speed: 0.0,
            arrival_heading: None,
            facing_heading: None,
            deceleration: 0.0,
            acceleration: 0.0,
            height: 0.0,
            prepare: 0.0,
        })
    })
}

pub fn og_motion_place(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    queue(world, entity, desc, |d: PlaceGoalDesc, _, s| {
        need_drive(s, "place")?;
        Ok(Goal {
            kind: Kind::Place,
            pose: pose_named(&d.pose)?,
            target: finite(d.position, "desc.position")?,
            heading: d.heading,
            duration: d.duration,
            speed: 0.0,
            arrival_heading: None,
            facing_heading: None,
            deceleration: 0.0,
            acceleration: 0.0,
            height: 0.0,
            prepare: 0.0,
        })
    })
}

pub fn og_motion_face(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    queue(world, entity, desc, |d: FaceGoalDesc, _, s| {
        need_drive(s, "face")?;
        Ok(Goal {
            kind: Kind::Face,
            pose: 0,
            target: Vec3::ZERO,
            heading: d.heading,
            duration: d.duration,
            speed: 0.0,
            arrival_heading: None,
            facing_heading: None,
            deceleration: 0.0,
            acceleration: 0.0,
            height: 0.0,
            prepare: 0.0,
        })
    })
}

pub fn og_motion_walk_to(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    queue(world, entity, desc, |d: WalkGoalDesc, raw, s| {
        need_drive(s, "walkTo")?;
        let speed = d.speed;
        if !(speed.is_finite() && speed > 0.0) {
            return Err(format!("desc.speed {speed} is not a positive speed"));
        }
        let arrival_heading = given(raw, "arrivalHeading", d.arrival_heading);
        let facing_heading = given(raw, "facingHeading", d.facing_heading);
        let (deceleration, acceleration) = (d.deceleration, d.acceleration);
        if arrival_heading.is_some_and(|h| !h.is_finite())
            || facing_heading.is_some_and(|h| !h.is_finite())
            || !deceleration.is_finite()
            || deceleration < 0.0
            || !acceleration.is_finite()
            || acceleration < 0.0
        {
            return Err(
                "arrivalHeading and facingHeading must be finite, deceleration and acceleration non-negative".into(),
            );
        }
        Ok(Goal {
            kind: Kind::WalkTo,
            pose: pose_named(&d.pose)?,
            target: finite(d.position, "desc.position")?,
            heading: 0.0,
            duration: 0.0,
            speed: speed.min(10.0),
            arrival_heading,
            facing_heading,
            deceleration: if deceleration == 0.0 {
                3.0
            } else {
                deceleration
            },
            acceleration: if acceleration == 0.0 {
                ACCELERATION
            } else {
                acceleration
            },
            height: 0.0,
            prepare: 0.0,
        })
    })
}

pub fn og_motion_jump(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    queue(world, entity, desc, |d: JumpGoalDesc, raw, s| {
        need_drive(s, "jump")?;
        let (height, distance, prepare, recover) = (d.height, d.distance, d.prepare, d.recover);
        let heading = given(raw, "heading", d.heading);
        if !(height.is_finite() && (0.0..=5.0).contains(&height))
            || !(distance.is_finite() && (0.0..=20.0).contains(&distance))
            || !(prepare.is_finite() && prepare >= 0.0)
            || !(recover.is_finite() && recover >= 0.0)
            || heading.is_some_and(|h| !h.is_finite())
        {
            return Err(
                "a jump's height (0 to 5 m), distance (0 to 20 m), prepare and recover (seconds, non-negative) and heading must be finite".into(),
            );
        }
        Ok(Goal {
            kind: Kind::Jump,
            pose: pose_named(&d.pose)?,
            target: Vec3::ZERO,
            heading: 0.0,
            duration: recover,
            speed: distance,
            arrival_heading: heading,
            facing_heading: None,
            deceleration: 0.0,
            acceleration: 0.0,
            height,
            prepare,
        })
    })
}

pub fn og_motion_clear(world: u32, entity: f64) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        if let Some(a) = lock(&shared(&eng)).agents.get_mut(&e.to_bits()) {
            clear(a);
        }
        Ok(())
    })()
}

/// og.motion.clear on one agent: its goals dropped, its speed stopped.
pub(crate) fn clear(a: &mut Agent) {
    a.queue.clear();
    a.speed = 0.0;
    if let Some(c) = a.current.take() {
        if !matches!(c.goal.kind, Kind::Face | Kind::Play) {
            a.hold = c.goal.pose;
        }
        a.serial = a.serial.wrapping_add(1);
    }
}

pub fn og_motion_status(
    world: u32,
    entity: f64,
) -> Result<crate::host::wire::MotionStatus, String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let goals = shared(&eng);
        let goals = lock(&goals);
        let a = goals.agents.get(&e.to_bits()).cloned().unwrap_or_default();
        let (goal, pose, target, heading, elapsed) = match a.current {
            None => (MotionGoalKind::None, "", Vec3::ZERO, 0.0, 0.0),
            Some(c) => {
                let g = c.goal;
                let (target, heading) = match g.kind {
                    Kind::Pose => (c.start, c.start_heading),
                    Kind::Face => (c.start, g.heading),
                    Kind::Place => (g.target, g.heading),
                    Kind::WalkTo => {
                        let d = g.target - c.start;
                        (g.target, facing::heading_of(d.x, d.z))
                    }
                    Kind::Jump => {
                        let (sx, cz) = sin_cos(g.heading);
                        (c.start + Vec3::new(sx, 0.0, cz) * g.speed, g.heading)
                    }
                    Kind::Play => {
                        let (sh, ch) = sin_cos(c.start_heading);
                        let d = Vec3::new(
                            ch * g.target.x + sh * g.target.z,
                            0.0,
                            -sh * g.target.x + ch * g.target.z,
                        );
                        (c.start + d, wrap(c.start_heading + g.heading))
                    }
                };
                (
                    MotionGoalKind::ALL[g.kind as usize],
                    match g.kind {
                        Kind::Face => "",
                        Kind::Play => a
                            .family
                            .as_ref()
                            .and_then(|f| f.clips.get(g.pose as usize))
                            .map_or("", String::as_str),
                        _ => POSES[g.pose as usize],
                    },
                    target,
                    heading,
                    c.elapsed,
                )
            }
        };
        Ok::<_, String>(MotionStatus {
            goal,
            pose: pose.into(),
            target,
            heading,
            elapsed,
            airborne: a
                .current
                .and_then(|c| c.jump)
                .is_some_and(|j| j.stage == JumpStage::Air),
            queued: a.queue.len() as u32,
            completed: a.completed,
            looking: a.performance.looking(),
            reacting: a.performance.reacting(),
        })
    })()
}

/// Hard determinism guard for `og.motion.presentation()`: calling it during any
/// simulation system tick returns `ErrorCode::DeterminismViolation`.
pub fn check_presentation_sim_guard(in_sim_tick: bool) -> og_core::Result<()> {
    if in_sim_tick {
        return Err(og_core::Error::with_code(
            og_core::ErrorCode::DeterminismViolation,
            "og.motion.presentation() reads asynchronous presentation/GPU state and cannot be called inside a simulation tick",
        ));
    }
    Ok(())
}

pub fn og_motion_presentation(
    world: u32,
    entity: f64,
) -> Result<wire::MotionPresentationStatus, String> {
    (|| {
        // Hard determinism firewall: presentation readiness depends on
        // asynchronous GPU timing and is never allowed inside a simulation tick.
        check_presentation_sim_guard(crate::engine::running(world).is_some())
            .map_err(|e| e.to_string())?;
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        Ok::<_, String>(present::presentation(&eng, e.to_bits()))
    })()
}

pub fn og_motion_capabilities(world: u32) -> MotionCapabilities {
    match engine(world) {
        Ok(eng) => present::capabilities(&eng),
        Err(e) => MotionCapabilities {
            backend: MotionBackend::None,
            reason: e,
            model_bytes: 0.0,
        },
    }
}

pub fn og_motion_set_backend(world: u32, backend: String) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let gpu = match backend.as_str() {
            "cpu" => false,
            "gpu" => true,
            other => return Err(format!("backend is {other:?}: cpu or gpu")),
        };
        present::set_backend(&eng, gpu);
        Ok::<_, String>(())
    })()
}

pub fn og_motion_poses() -> Vec<String> {
    POSES.iter().map(|pose| (*pose).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::check_presentation_sim_guard;
    use og_core::ErrorCode;

    #[test]
    fn presentation_rejected_with_determinism_violation_in_sim_tick() {
        assert!(check_presentation_sim_guard(false).is_ok());
        let err = check_presentation_sim_guard(true).unwrap_err();
        assert_eq!(err.code(), ErrorCode::DeterminismViolation);
        assert!(err.reason().contains("og.motion.presentation()"));
    }
}
