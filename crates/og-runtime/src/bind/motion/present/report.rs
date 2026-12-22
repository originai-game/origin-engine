//! What og.motion reports of its presentation: an agent's state, the
//! backend, the capabilities and the dump.

use super::*;
use crate::host::wire::{
    MotionBackend, MotionCapabilities, MotionJumpAttempt, MotionJumpDecision,
    MotionPresentationState, MotionPresentationStatus, ToJson,
};

impl Presenter {
    pub(crate) fn presentation(&self, entity: u64) -> MotionPresentationStatus {
        let report = match self.bodies.get(&entity) {
            Some(embodied::Body::Mujoco(b)) => b.jump_report(),
            _ => Default::default(),
        };
        let decision = |d: og_anim::motion::ogm::live::JumpDecision| MotionJumpDecision {
            serial: d.serial,
            tick: d.tick as f64,
            height: d.target.height,
            distance: d.target.distance,
            reason: d.reason.unwrap_or_default().into(),
        };
        let progress = MotionPresentationStatus {
            jump: report.latest.map(decision),
            jump_attempt: report.attempt.map(|a| MotionJumpAttempt {
                request: decision(a.decision),
                row: a.row as u32,
                heading: a.heading,
                reference_height: a.capture.height,
                reference_distance: a.capture.distance,
                actual_height: a.actual.map(|x| x.0),
                actual_distance: a.actual.map(|x| x.1),
                takeoff_tick: a.takeoff.map(|t| t as f64),
                landing_tick: a.land.map(|t| t as f64),
                interrupted: a.interrupted,
            }),
            ..Default::default()
        };
        use MotionPresentationState::{Failed, Loading, Ready, Warming};
        if let Some(why) = self.family_failures.get(&entity) {
            return MotionPresentationStatus {
                state: Failed,
                reason: why.clone(),
                ..progress
            };
        }
        if let Some(k) = self.families.get(&entity) {
            let (state, reason) = match &k.failure {
                Some(why) => (Failed, why.clone()),
                None if self.generated.contains(&entity) => (Ready, String::new()),
                None => (Warming, "waiting for the family's first frame".into()),
            };
            return MotionPresentationStatus {
                state,
                reason,
                ..progress
            };
        }
        let (state, reason) = match &self.model {
            Model::Unloaded => (Loading, "the model is read at the next frame"),
            Model::Waiting(why) | Model::Loading(why) => (Loading, why.as_str()),
            Model::Failed(why) => (Failed, why.as_str()),
            Model::Ready(r) => {
                let failure = self.agents.get(&entity).and_then(|s| s.failure.as_ref());
                if let Some(why) = failure.or(r.failure.as_ref()) {
                    (Failed, why.as_str())
                } else if self.generated.contains(&entity) {
                    (Ready, "")
                } else {
                    (Warming, "waiting for generated frames and their palette")
                }
            }
        };
        MotionPresentationStatus {
            state,
            reason: reason.to_string(),
            ..progress
        }
    }
}

pub(crate) fn presentation(eng: &Engine, entity: u64) -> MotionPresentationStatus {
    eng.render.borrow().motion.presentation(entity)
}

/// og.motion.setBackend: `gpu` for the opt-in. A change drops the loaded
/// model, which loads again on the other backend, and every agent starts
/// again.
pub(crate) fn set_backend(eng: &Engine, gpu: bool) {
    let mut rs = eng.render.borrow_mut();
    let p = &mut rs.motion;
    if p.cpu == !gpu {
        return;
    }
    p.cpu = !gpu;
    p.unload();
    p.forget();
}

/// og.motion.capabilities.
pub(crate) fn capabilities(eng: &Engine) -> MotionCapabilities {
    let mut rs = eng.render.borrow_mut();
    let p = &mut rs.motion;
    p.wanted = true;
    let (backend, reason) = match &p.model {
        Model::Ready(r) => (r.backend(), String::new()),
        Model::Unloaded => (
            "none",
            "loading: the model is read at the next frame".into(),
        ),
        Model::Waiting(why) | Model::Loading(why) => ("none", why.clone()),
        Model::Failed(why) => ("none", why.clone()),
    };
    MotionCapabilities {
        backend: MotionBackend::parse(backend).expect("motion backend has an IDL variant"),
        reason,
        model_bytes: p.model_bytes as f64,
    }
}

/// The presenter's side of `dump_motion`.
pub(crate) fn dump(eng: &Engine) -> Value {
    let rs = eng.render.borrow();
    let p = &rs.motion;
    let (state, reason) = match &p.model {
        Model::Ready(r) => (r.backend(), String::new()),
        Model::Unloaded => ("unloaded", String::new()),
        Model::Waiting(w) | Model::Loading(w) => ("waiting", w.clone()),
        Model::Failed(f) => ("failed", f.clone()),
    };
    let ready = match &p.model {
        Model::Ready(r) => Some(r),
        _ => None,
    };
    let agents: Vec<Value> = p
        .agents
        .iter()
        .map(|(e, s)| {
            json!({
                "entity": *e as f64,
                "presentation": p.presentation(*e).to_json(),
                "ahead": ready.map_or(0, |r| s.ahead(&r.motion)),
                "modelGoals": ready.map_or(0, |r| r.motion.goals(s.character)),
                "framesShown": s.shown,
                "framesStarved": s.starved,
                "framesWarmup": s.warmup,
                "facing": s.facing,
                "footing": s.footing.json(),
                "plantedSlide": {
                    "frames": s.slide.1,
                    "meanMm": if s.slide.1 > 0 { 1000.0 * s.slide.0 / s.slide.1 as f32 } else { 0.0 },
                    "maxMm": 1000.0 * s.slide.2,
                },
                "rig": s.target.as_ref().map(|(_, m)| m.scheme.clone()),
                "rigMap": s.rig as f64,
                "bones": s.target.as_ref().map(|(asset, m)| m.bones(asset)),
                // The drawn body's lean from upright (hips to head).
                "leanDeg": s.drawn_lean.map(|l| l.to_degrees()),
                "sourceLeanDeg": s.lean.map(|l| l.to_degrees()),
                "feetAheadM": s.feet_ahead,
                // The drawn frame: the pose its model goal asked for, and
                // how far behind the frame clock it is (s).
                "drawnPose": s.next.and_then(|f| s.issued(&f)).map(|g| POSES[g.pose]),
                "lag": s.next.and_then(|f| s.issued(&f).map(|g| p.clock.unwrap_or(0.0) - (g.start + f64::from(f.index) / f64::from(RATE)))),
                "drawn": p.palettes.contains_key(e),
                // A jump's clip: its generated frames, the one drawn, its
                // own flight by its contacts.
                "jumpClip": s.clip.as_ref().map(|c| json!({
                    "frames": c.frames.len(),
                    "drawn": c.drawn,
                    "takeoff": c.flight.map(|f| f.takeoff),
                    "touchdown": c.flight.and_then(|f| f.touchdown),
                })),
                // The drawn frame's lower ankle over its standing height:
                // 0 on the ground, the generated flight's lift in the air.
                "footLiftM": ready.zip(s.prev).map(|(r, f)| {
                    f.pose.positions[LEFT_ANKLE][1].min(f.pose.positions[RIGHT_ANKLE][1]) - r.clearance
                }),
            })
        })
        .collect();
    // Embodied agents' bodies (og.motion.embody): their commands, mode,
    // skills started and where physics has them.
    let bodies: Vec<Value> = p
        .bodies
        .iter()
        .map(|(e, b)| {
            let mut v = b.report();
            v["entity"] = json!(*e as f64);
            v
        })
        .collect();
    json!({
        "bodies": bodies,
        "state": state,
        "reason": reason,
        "modelBytes": p.model_bytes as f64,
        "poses": POSES,
        "inFlight": ready.map_or(0, |r| r.in_flight()),
        "batches": p.batches,
        // [taken, due] ticks of the last batches: their schedule, the
        // same however late their results came back.
        "taken": p.taken,
        // How far the Presenter is behind the world now, the ticks the
        // world ran while it was behind and the most it was: a result
        // that came back after its tick (no tick waits for one).
        "late": { "behind": p.behind.len(), "ticks": p.late.0, "most": p.late.1 },
        "lastBatch": { "characters": p.last_batch.0, "ms": p.last_batch.1 },
        "frameBudgetMs": FRAME_BUDGET_MS,
        "startup": ready.map(|r| &r.startup),
        "gpuGflops": ready.map_or(0.0, |r| r.rate),
        "cpuTicks": ready.map(|r| r.cpu_ticks.json()),
        "generations": ready.map_or(0, |r| r.generations),
        "errors": p.errors,
        "agents": agents,
        // Skeleton family agents (og.motion.setFamily): og.motion.skeleton's
        // pose of each.
        "families": p.families.keys().map(|e| {
            let pose = family::pose_of(p, *e).map(|s| s.to_json());
            json!({ "entity": *e as f64, "pose": pose.ok() })
        }).collect::<Vec<_>>(),
    })
}
