//! A long closed-loop bench of an `og-embodied/2` policy on its body, on
//! the CPU: the engine's own physics (og-physics' articulation at the
//! body's rate), policy, skills (`og-motor-skill/1`), stand and handoff
//! (`soma-handoff/1`), run as og.motion.embody runs them, through six
//! scenarios of `seconds` each (30 by default):
//!
//! | Scenario | Commands |
//! |---|---|
//! | `stand` | none: the stand (with `stand=`) or the policy at zero |
//! | `straight` | `speed` ahead |
//! | `left`, `right` | `speed` ahead turning at `yaw`, `-yaw` |
//! | `slow` | `speed` to 10 s, half of it to 20 s, then still (brake and handoff with a stand) |
//! | `jump` | `speed` to 10 s, then `skill` (at its `entry_phase` while walking, or from the stand after a brake), then `speed` again |
//!
//! A body with a stand stands for its first second and walks off from
//! there. Per scenario it prints whether the body stayed up (and when it
//! fell), the mean error of its speed and turn rate against the commands
//! over each whole second at least 2 s into a steady command, the drift
//! while still, the handoff (gate or deadline) and, for `jump`, whether it
//! landed: still up 3 s after the skill, its peak lift, and whether it
//! walked again at half the speed or more. `digest` is the final state's
//! bits: the same inputs give the same digest on every run.
//!
//!     cargo run --release -p og-anim --features motion --example embodied_bench -- \
//!         policy.safetensors speed=0.5 yaw=0.733 [skill=..] [stand=..] [handoff=..] \
//!         [seconds=30] [ease=0] [only=stand,jump] [json=out.json]
//!
//! The policy carries its body (metadata `body`). Speeds are m/s, rad/s.
//! `ease` (s) is an experiment: each drop in the forward command, the
//! slowdown's or the brake's, eases down linearly over it instead of at
//! once as og.motion.embody does.

// A host tool: threads and wall-clock cost.
#![allow(clippy::disallowed_methods)]

use og_anim::motion::ogm::handoff::{CHECK_HZ, Feel};
use og_anim::motion::ogm::skill::{
    Feedback, SOMA_ANKLE_CATCH_GAIN, SOMA_ANKLE_CATCH_S, SOMA_ANKLE_GAIN, SOMA_ANKLES, Skill,
    soma_ankle,
};
use og_anim::motion::ogm::{Gait, Handoff, Observation, Policy};
use og_core::glam::{Quat, Vec3};
use og_physics::articulation::{Articulation, ArticulationDesc};
use serde_json::{Value, json};
use std::sync::Arc;

/// As og.motion.embody: the brake's speed, the handoff's deadline in
/// checks, the actions the speed takes to come back.
const BRAKE_SPEED: f32 = 0.18;
const BRAKE_CHECKS: u32 = 240;
const RECOVER: u32 = 48;
/// The human's course around a jump (og-motion-train's soma_course.py):
/// stand before it, s, and after it.
const STAND_BEFORE: f32 = 2.0;
const STAND_AFTER: f32 = 2.0;

struct Files {
    policy: Policy,
    desc: ArticulationDesc,
    forward: Vec3,
    skill: Option<Skill>,
    stand: Option<Skill>,
    handoff: Option<Handoff>,
}

/// What a scenario asks at a time.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ask {
    Move(f32, f32),
    Still,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Walking,
    Braking(u32),
    /// On the stand since this step; caught from a brake.
    Standing(u64, bool),
    /// A skill since this step.
    Skill(u64),
}

struct Sim<'a> {
    f: &'a Files,
    body: Articulation,
    gait: Gait,
    steps: u64,
    sub: u64,
    check: u64,
    mode: Mode,
    /// Actions since a skill or a stand ended, for the speed's ramp.
    ramp: Option<u32>,
    /// `ease`: a drop in the forward command eases down over this many
    /// seconds (0: at once, as og.motion.embody does); the speed sent and
    /// the drop's target and rate, m/s per action.
    ease: f32,
    sent: f32,
    toward: f32,
    easing: f32,
    rest_up: Vec3,
    up: Vec3,
    q: Vec<f32>,
    qd: Vec<f32>,
}

impl<'a> Sim<'a> {
    fn new(f: &'a Files) -> Sim<'a> {
        let body = Articulation::new(&f.desc).expect("the body");
        let hz = (1.0 / body.timestep()).round() as u32;
        let sub = u64::from(
            f.policy
                .substeps(hz)
                .expect("control_hz divides the body's rate"),
        );
        let up = body.up();
        let rest_up = body.root().1.inverse() * up;
        let mode = if f.stand.is_some() {
            Mode::Standing(0, false)
        } else {
            Mode::Walking
        };
        Sim {
            f,
            body,
            gait: Gait::default(),
            steps: 0,
            sub,
            check: (u64::from(hz) / u64::from(CHECK_HZ)).max(1),
            mode,
            ramp: None,
            ease: 0.0,
            sent: 0.0,
            toward: 0.0,
            easing: 0.0,
            rest_up,
            up,
            q: Vec::new(),
            qd: Vec::new(),
        }
    }

    fn ts(&self) -> f32 {
        self.body.timestep()
    }

    fn time(&self) -> f64 {
        self.steps as f64 * f64::from(self.ts())
    }

    fn every(&self, k: &Skill) -> u64 {
        ((1.0 / self.ts()).round() as u64 / u64::from(k.control_hz)).max(1)
    }

    fn act(&mut self, forward: f32, yaw: f32) {
        let forward = if self.ease > 0.0 && forward < self.sent {
            if forward != self.toward {
                let actions = self.ease / (self.sub as f32 * self.ts());
                self.toward = forward;
                self.easing = (self.sent - forward) / actions.max(1.0);
            }
            (self.sent - self.easing).max(forward)
        } else {
            self.toward = forward;
            forward
        };
        self.sent = forward;
        let (at, rot) = self.body.root();
        let (lin, ang) = self.body.root_velocity();
        self.body.actuated(&mut self.q, &mut self.qd);
        let o = Observation {
            up: (rot.inverse() * self.up).into(),
            linear_velocity: (rot.inverse() * lin).into(),
            angular_velocity: ang.into(),
            root_height: at.dot(self.up),
            joints: &self.q,
            joint_velocities: &self.qd,
            forward_speed: forward,
            yaw_rate: yaw,
            jump: false,
            phase: self.gait.phase,
        };
        let targets = self.f.policy.act(&o);
        self.body.set_targets(&targets);
        self.tick_gait();
    }

    fn tick_gait(&mut self) {
        let p = &self.f.policy;
        self.gait.advance(p.frequency, 1.0 / p.control_hz as f32);
    }

    fn foot(&self, name: &str) -> Option<Vec3> {
        let i = self.f.desc.bodies.iter().position(|l| l.name == name)?;
        (!self.f.desc.bodies[i].geoms.is_empty()).then(|| self.body.geom_centre(i, 0))
    }

    fn aim(&mut self, k: &Skill, row: usize, gain: f32) {
        let mut targets = k.row(row).to_vec();
        if k.feedback == Some(Feedback::SomaAnkle)
            && let (Some(l), Some(r)) = (self.foot("LeftFoot"), self.foot("RightFoot"))
        {
            let (com, v) = self.body.com();
            let axes =
                SOMA_ANKLES.map(|a| self.body.hinge_axis(self.f.desc.actuators[a].hinge).into());
            soma_ankle(
                &mut targets,
                (com.into(), v.into(), ((l + r) * 0.5).into()),
                self.up.into(),
                &axes,
                gain,
            );
        }
        self.body.set_targets(&targets);
    }

    fn feel(&self) -> Option<Feel> {
        let to_z = og_core::math::quat_from_rotation_arc(self.up, Vec3::Z);
        let (com, v) = self.body.com();
        let (l, r) = (self.foot("LeftFoot")?, self.foot("RightFoot")?);
        let m = og_core::glam::Mat3::from_quat(to_z * self.body.root().1);
        let row = |i: usize| [m.x_axis[i], m.y_axis[i], m.z_axis[i]];
        Some(Feel {
            com: (to_z * com).into(),
            com_velocity: (to_z * v).into(),
            feet: [(to_z * r).into(), (to_z * l).into()],
            root: [row(0), row(1), row(2)],
            spin: self.body.root_velocity().1.into(),
        })
    }

    /// The step a skill asked now starts at, as og.motion.perform.
    fn entry(&self, k: &Skill) -> u64 {
        let p = &self.f.policy;
        let next = self.steps.div_ceil(self.sub) * self.sub;
        let Some(entry) = k.entry_phase.filter(|_| p.frequency > 0.0) else {
            return next;
        };
        let period = k.phase_period.filter(|x| *x > 0.0).unwrap_or(1.0);
        let cycles = self.gait.phase / std::f32::consts::TAU;
        let wait = ((entry - cycles).rem_euclid(period) * p.control_hz as f32 / p.frequency).ceil();
        next + wait as u64 * self.sub
    }

    /// The body's state now: root, rotation, upright (1 at rest).
    fn state(&self) -> (Vec3, Quat, f32) {
        let (at, rot) = self.body.root();
        (at, rot, (rot * self.rest_up).dot(self.up))
    }
}

/// The heading of `rot`'s forward about up, against `f0`.
fn heading(rot: Quat, forward: Vec3, up: Vec3, f0: Vec3) -> f32 {
    let f = rot * forward;
    let f = f - up * f.dot(up);
    f.dot(up.cross(f0)).atan2(f.dot(f0))
}

#[derive(Default)]
struct Log {
    fell: Option<f64>,
    handoffs: Vec<(f64, u32, bool)>,
    skill: Option<(f64, f64)>,
    peak: f32,
    /// Each whole second: time, root, unwrapped heading, the ask.
    seconds: Vec<(f64, Vec3, f32, Ask)>,
}

fn run(f: &Files, name: &str, seconds: f32, speed: f32, yaw: f32, ease: f32) -> Value {
    let mut s = Sim::new(f);
    s.ease = ease;
    let human = s.f.stand.is_some();
    let ts = s.ts();
    let total = (seconds / ts).round() as u64;
    let per_second = (1.0 / ts).round() as u64;
    let (start, rot0, _) = s.state();
    let level = |v: Vec3| (v - s.up * v.dot(s.up)).normalize_or_zero();
    let f0 = level(rot0 * f.forward);
    let rest_height = start.dot(s.up);
    let start_t = if human { 1.0 } else { 0.0 };
    // The scenario's ask at t; the jump's request time.
    let ask = |t: f32| -> Ask {
        if t < start_t {
            return Ask::Still;
        }
        match name {
            "stand" => Ask::Still,
            "straight" | "jump" => Ask::Move(speed, 0.0),
            "left" => Ask::Move(speed, yaw),
            "right" => Ask::Move(speed, -yaw),
            "slow" if t < 10.0 => Ask::Move(speed, 0.0),
            "slow" if t < 20.0 => Ask::Move(0.5 * speed, 0.0),
            _ => Ask::Still,
        }
    };
    let jump_at = (name == "jump").then_some(10.0f32);
    let mut jump_asked = false;
    // The human's jump: brake, stand, jump, stand, walk.
    let mut course: Option<u64> = None; // the step the stand caught it
    let mut log = Log::default();
    let (mut turned, mut last_h) = (0.0f32, 0.0f32);
    let mut skill_end: Option<u64> = None;
    let mut lift_base = rest_height;
    for _ in 0..total {
        let t = s.time() as f32;
        let mut want = ask(t);
        let skill = f.skill.as_ref();
        if let (Some(at), Some(k)) = (jump_at, skill)
            && t >= at
            && !jump_asked
        {
            jump_asked = true;
            if human {
                course = Some(u64::MAX);
            } else {
                s.mode = Mode::Skill(s.entry(k));
            }
        }
        // The human's jump course holds still until it has walked off again.
        let resumed = skill_end.is_some_and(|e| s.mode == Mode::Walking && s.steps > e);
        if course.is_some() && !resumed {
            want = Ask::Still;
        }
        let action = s.steps.is_multiple_of(s.sub);
        let (fwd, turn) = match want {
            Ask::Move(v, y) => (v, y),
            Ask::Still => (0.0, 0.0),
        };
        match s.mode {
            Mode::Skill(from) if s.steps >= from => {
                let k = skill.expect("a skill mode has a skill");
                let since = s.steps - from;
                let every = s.every(k);
                let row = (since / every) as usize;
                if since == 0 {
                    log.skill = Some((s.time(), 0.0));
                    lift_base = s.state().0.dot(s.up);
                }
                if row < k.len() {
                    if since.is_multiple_of(every) {
                        s.aim(k, row, SOMA_ANKLE_GAIN);
                    }
                    if action && !human {
                        s.tick_gait();
                    }
                } else {
                    skill_end = Some(s.steps);
                    if let Some(l) = &mut log.skill {
                        l.1 = s.time();
                    }
                    s.mode = if human {
                        Mode::Standing(s.steps, false)
                    } else {
                        Mode::Walking
                    };
                    s.ramp = Some(0);
                }
            }
            Mode::Skill(_) => {
                // Walking on to the skill's entry phase.
                if action {
                    s.act(fwd, turn);
                }
            }
            Mode::Standing(from, caught) => {
                let stand = f.stand.as_ref().expect("a stand mode has a stand");
                let t_in = (s.steps - from) as f32 * ts;
                // The jump course: the skill after STAND_BEFORE, walking after STAND_AFTER.
                let jump_now = course == Some(from) && t_in >= STAND_BEFORE && skill_end.is_none();
                let walk_now = match skill_end {
                    Some(e) => e == from && t_in >= STAND_AFTER,
                    None => matches!(want, Ask::Move(..)),
                };
                if jump_now {
                    // Its first row on the next step.
                    s.mode = Mode::Skill(s.steps + 1);
                } else if walk_now && matches!(ask(t), Ask::Move(..)) {
                    s.mode = Mode::Walking;
                    s.gait = Gait::default();
                    s.ramp = Some(0);
                    if skill_end.is_some() {
                        course = None;
                    }
                } else {
                    let every = s.every(stand);
                    let since = s.steps - from;
                    if since.is_multiple_of(every) {
                        let gain = if caught && t_in < SOMA_ANKLE_CATCH_S {
                            SOMA_ANKLE_CATCH_GAIN
                        } else {
                            SOMA_ANKLE_GAIN
                        };
                        s.aim(stand, (since / every) as usize % stand.len(), gain);
                    }
                }
            }
            Mode::Braking(checks) => {
                if let Ask::Move(..) = want {
                    s.mode = Mode::Walking;
                } else {
                    if action {
                        s.act(BRAKE_SPEED, 0.0);
                    }
                    if s.steps.is_multiple_of(s.check) {
                        let checks = checks + 1;
                        let ready = match &f.handoff {
                            None => true,
                            Some(h) => s.feel().is_some_and(|x| h.ready(&x, checks)),
                        };
                        s.mode = if ready || checks >= BRAKE_CHECKS {
                            log.handoffs.push((s.time(), checks, ready));
                            let stand = f.stand.as_ref().expect("braking needs a stand");
                            s.aim(stand, 0, SOMA_ANKLE_CATCH_GAIN);
                            s.ramp = None;
                            if course == Some(u64::MAX) {
                                course = Some(s.steps);
                            }
                            Mode::Standing(s.steps, true)
                        } else {
                            Mode::Braking(checks)
                        };
                    }
                }
            }
            Mode::Walking => {
                if want == Ask::Still && f.stand.is_some() {
                    s.mode = Mode::Braking(0);
                } else if action {
                    let r = s.ramp.map_or(1.0, |a| (a as f32 / RECOVER as f32).min(1.0));
                    s.act(fwd * r, turn);
                    if let Some(a) = &mut s.ramp {
                        *a += 1;
                        if *a >= RECOVER {
                            s.ramp = None;
                        }
                    }
                }
            }
        }
        continue_step(&mut s);
        let (at, rot, upright) = s.state();
        let height = at.dot(s.up);
        if log.skill.is_some() && skill_end.is_none_or(|e| s.steps < e + per_second) {
            log.peak = log.peak.max(height - lift_base);
        }
        let fallen = if human {
            height < 0.6 || upright < 0.55
        } else {
            upright < 0.5 || height < 0.4 * rest_height
        };
        if fallen {
            log.fell = Some(s.time());
            break;
        }
        if s.steps.is_multiple_of(per_second) {
            let h = heading(rot, f.forward, s.up, f0);
            turned += (h - last_h + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            last_h = h;
            log.seconds.push((s.time(), at, turned, want));
        }
    }
    report(
        &s,
        name,
        speed,
        &log,
        start,
        skill_end.map(|e| e as f64 * f64::from(ts)),
    )
}

fn continue_step(s: &mut Sim) {
    s.body.step();
    s.steps += 1;
}

fn report(
    s: &Sim,
    name: &str,
    speed: f32,
    log: &Log,
    start: Vec3,
    skill_end: Option<f64>,
) -> Value {
    let up = s.up;
    let flat = |v: Vec3| v - up * v.dot(up);
    // Whole seconds at least 2 s into a steady ask (and 2 s past a skill).
    let mut steady = Vec::new();
    // Still: 3 s or more into each still stretch.
    let mut still = Vec::new();
    let mut since_change = 0.0;
    let mut prev: Option<(f64, Vec3, f32, Ask)> = Some((0.0, start, 0.0, Ask::Still));
    let mut last_ask = None;
    for &(t, at, h, a) in &log.seconds {
        if last_ask != Some(a) {
            since_change = t - 1.0;
            last_ask = Some(a);
        }
        // Wholly before the skill, or 2 s past its end.
        let past_skill = match log.skill {
            None => true,
            Some((b, _)) => t <= b || skill_end.is_some_and(|e| t - 1.0 >= e + 2.0),
        };
        if a == Ask::Still && t - 1.0 - since_change >= 3.0 {
            still.push((t, at, h));
        }
        if let Some((pt, pat, ph, _)) = prev
            && t - 1.0 - since_change >= 2.0
            && past_skill
        {
            steady.push((
                a,
                flat(at - pat).length() / (t - pt) as f32,
                (h - ph) / (t - pt) as f32,
            ));
        }
        prev = Some((t, at, h, a));
    }
    let mean = |v: Vec<f32>| {
        if v.is_empty() {
            None
        } else {
            Some(v.iter().sum::<f32>() / v.len() as f32)
        }
    };
    let moving: Vec<_> = steady
        .iter()
        .filter_map(|(a, v, w)| match a {
            Ask::Move(f, y) => Some((*f, *y, *v, *w)),
            _ => None,
        })
        .collect();
    let speed_err = mean(moving.iter().map(|(f, _, v, _)| (v - f).abs()).collect());
    let speed_mean = mean(moving.iter().map(|m| m.2).collect());
    let turn_err = mean(moving.iter().map(|(_, y, _, w)| (w - y).abs()).collect());
    let turn_mean = mean(moving.iter().map(|m| m.3).collect());
    let drift = match (still.first(), still.last()) {
        (Some(a), Some(b)) if b.0 > a.0 => Some(json!({
            "from": a.0, "to": b.0,
            "m": flat(b.1 - a.1).length(),
            "deg": (b.2 - a.2).to_degrees(),
        })),
        _ => None,
    };
    let landing = log.skill.map(|(b, e)| {
        let up_after = skill_end.is_some_and(|e| log.fell.is_none_or(|f| f > e + 3.0));
        let walked = moving.iter().any(|m| m.2 >= 0.5 * m.0);
        json!({
            "start": b, "end": e, "peak_lift_m": log.peak,
            "up_3s_after": up_after, "walks_again": walked,
            "landed": up_after && walked,
        })
    });
    let (at, rot, _) = s.state();
    let digest = [at.x, at.y, at.z, rot.x, rot.y, rot.z, rot.w]
        .iter()
        .fold(0xcbf29ce484222325u64, |h, x| {
            (h ^ u64::from(x.to_bits())).wrapping_mul(0x100000001b3)
        });
    json!({
        "scenario": name,
        "speed": speed,
        "survived": log.fell.is_none(),
        "fell_s": log.fell,
        "speed_mean": speed_mean, "speed_err": speed_err,
        "turn_mean": turn_mean, "turn_err": turn_err,
        "turned_deg": log.seconds.last().map(|x| x.2.to_degrees()),
        "still_drift": drift,
        "handoffs": log.handoffs.iter().map(|(t, c, g)| json!({"time": t, "checks": c, "by": if *g {"gate"} else {"deadline"}})).collect::<Vec<_>>(),
        "jump": landing,
        "seconds": s.time(),
        "digest": format!("{digest:016x}"),
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!(
            "usage: embodied_bench policy.safetensors speed=V yaw=W [skill=..] [stand=..] [handoff=..] [seconds=30] [ease=0] [only=a,b] [json=out.json]"
        );
        std::process::exit(2);
    };
    let opt = |k: &str| {
        args.iter()
            .skip(1)
            .find_map(|a| a.strip_prefix(&format!("{k}=")).map(str::to_string))
    };
    let num = |k: &str, d: f32| {
        opt(k).map_or(d, |v| v.parse().unwrap_or_else(|e| panic!("{k}={v}: {e}")))
    };
    let read = |p: &str| std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let policy = Policy::parse(&read(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let body: Value =
        serde_json::from_str(policy.body.as_deref().expect("the policy carries its body"))
            .expect("the body is JSON");
    let forward = body.get("forward").map_or(Vec3::Z, |f| {
        Vec3::from(serde_json::from_value::<[f32; 3]>(f.clone()).expect("forward")).normalize()
    });
    let desc: ArticulationDesc = serde_json::from_value(body).expect("an ArticulationDesc");
    let skill =
        |k: &str| opt(k).map(|p| Skill::parse(&read(&p)).unwrap_or_else(|e| panic!("{p}: {e}")));
    let files = Arc::new(Files {
        skill: skill("skill"),
        stand: skill("stand"),
        handoff: opt("handoff")
            .map(|p| Handoff::parse(&read(&p)).unwrap_or_else(|e| panic!("{p}: {e}"))),
        policy,
        desc,
        forward,
    });
    let (speed, yaw, seconds) = (num("speed", 0.5), num("yaw", 0.5), num("seconds", 30.0));
    let ease = num("ease", 0.0);
    let all = ["stand", "straight", "left", "right", "slow", "jump"];
    let only = opt("only");
    let names: Vec<&str> = all
        .iter()
        .copied()
        .filter(|n| {
            only.as_deref()
                .is_none_or(|o| o.split(',').any(|x| x == *n))
        })
        .filter(|n| *n != "jump" || files.skill.is_some())
        .collect();
    let clock = std::time::Instant::now();
    let runs: Vec<Value> = std::thread::scope(|scope| {
        let handles: Vec<_> = names
            .iter()
            .map(|n| {
                let files = files.clone();
                scope.spawn(move || run(&files, n, seconds, speed, yaw, ease))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a scenario"))
            .collect()
    });
    let f2 = |v: &Value| v.as_f64().map_or("-".into(), |x| format!("{x:.3}"));
    println!(
        "{} ({} Hz), speed {speed} m/s, yaw {yaw} rad/s, {seconds} s each, {:.0} s wall",
        files.policy.family,
        files.policy.control_hz,
        clock.elapsed().as_secs_f64()
    );
    println!(
        "{:9} {:8} {:>7} {:>9} {:>9} {:>9} {:>9} {:>8}  other",
        "scenario", "survived", "fell_s", "speed", "speed_err", "turn", "turn_err", "turned"
    );
    for r in &runs {
        let mut other = Vec::new();
        if let Some(d) = r["still_drift"].as_object() {
            other.push(format!(
                "drift {:.3} m {:.1}° ({:.0}-{:.0} s)",
                d["m"].as_f64().unwrap_or(0.0),
                d["deg"].as_f64().unwrap_or(0.0),
                d["from"].as_f64().unwrap_or(0.0),
                d["to"].as_f64().unwrap_or(0.0)
            ));
        }
        for h in r["handoffs"].as_array().into_iter().flatten() {
            other.push(format!(
                "handoff {} at {:.2} s ({} checks)",
                h["by"].as_str().unwrap_or(""),
                h["time"].as_f64().unwrap_or(0.0),
                h["checks"]
            ));
        }
        if let Some(j) = r["jump"].as_object() {
            other.push(format!(
                "jump {:.2}-{:.2} s lift {:.3} m landed {}",
                j["start"].as_f64().unwrap_or(0.0),
                j["end"].as_f64().unwrap_or(0.0),
                j["peak_lift_m"].as_f64().unwrap_or(0.0),
                j["landed"]
            ));
        }
        other.push(format!("digest {}", r["digest"].as_str().unwrap_or("")));
        println!(
            "{:9} {:8} {:>7} {:>9} {:>9} {:>9} {:>9} {:>8}  {}",
            r["scenario"].as_str().unwrap_or(""),
            r["survived"],
            f2(&r["fell_s"]),
            f2(&r["speed_mean"]),
            f2(&r["speed_err"]),
            f2(&r["turn_mean"]),
            f2(&r["turn_err"]),
            r["turned_deg"]
                .as_f64()
                .map_or("-".into(), |x| format!("{x:.0}°")),
            other.join("; ")
        );
    }
    if let Some(out) = opt("json") {
        let v = json!({"policy": path, "family": files.policy.family, "speed": speed, "yaw": yaw, "ease": ease, "seconds": seconds, "runs": runs});
        std::fs::write(&out, serde_json::to_string_pretty(&v).expect("json"))
            .unwrap_or_else(|e| panic!("{out}: {e}"));
    }
}
