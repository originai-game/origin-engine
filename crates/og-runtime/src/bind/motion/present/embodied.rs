//! Family agents drawn as simulated bodies (og.motion.embody): each runs
//! its `og-embodied/2` policy on the body it was trained on, in
//! og-physics' articulation at the body's own rate, the policy acting
//! every [`Embodied::substeps`] steps and its targets held between. No
//! force but the servos', gravity and the ground's acts on the body.
//!
//! Once a tick, for each agent:
//!
//! 1. **The command.** The speed its goals move the Transform at this tick
//!    along its heading plus what closes the gap to the Transform's place,
//!    and a turn toward the Transform's heading (or, while the body is off
//!    its path, toward a point ahead of it), both within what the policy
//!    was trained on (its `max_forward_speed` and `max_yaw_rate`, else
//!    [`MAX_SPEED`] and [`MAX_TURN`] in its units): the goals
//!    lead, the body follows as the policy can, and may fall behind.
//! 2. **The physics.** The tick's time in steps of the body's timestep,
//!    the policy acting on what the body feels ([`Observation`]), the
//!    gait's phase advancing at its frequency.
//!    A skill (og.motion.perform) aims the servos at its rows instead, one
//!    every rate/its `control_hz` steps, with its feedback; after it the
//!    policy takes over again, or, for a skill with feedback while the
//!    goals ask no motion, its last row is held. Each skill asked starts
//!    once, at its `entry_phase`.
//!    With a stand (og.motion.embody) the body starts on it and stands
//!    while the goals ask no motion; when they move the policy walks off
//!    from phase 0, and when they stop it brakes ([`BRAKE_SPEED`]) until
//!    the handoff gate says the stand catches it (at once without one).
//! 3. **The pose.** The body starts on the Transform where it was embodied
//!    (its root over the Transform, its forward along the heading). Each
//!    link's turn from its rest is put on the family skeleton's joint at
//!    the same place (by name, else by rest position), joints without a
//!    link keep their rest under their parent, and the root is placed
//!    where physics has it: the family presenter draws that pose on the
//!    og.Skeleton, skinned, as it draws a model's (`family`). With
//!    `preview` the links and colliders are also drawn as lines.
//!
//! Deterministic: the physics and the policy are the same bits on every
//! host, stepped from the tick's inputs alone, so a capture and a
//! checkpoint reproduce. Presentation only: nothing here writes the world.

use super::family::FamilySeen;
use super::mujoco::MjBody;
use super::*;
use crate::bind::motion::embodied::{Embodied, embodied, handoff, mjcf, onnx, reference_of, skill};
use crate::bind::motion::family::skeleton_of;
use glam::Quat;
use og_anim::motion::ogm::embodied::GRAVITY;
use og_anim::motion::ogm::handoff::{CHECK_HZ, Feel};
use og_anim::motion::ogm::skill::{
    Feedback, SOMA_ANKLE_CATCH_GAIN, SOMA_ANKLE_CATCH_S, SOMA_ANKLE_GAIN, SOMA_ANKLES, Skill,
    soma_ankle,
};
use og_anim::motion::ogm::{self, Gait, Handoff, Observation};
use og_core::math::{atan2, wrap_angle as wrap};
use og_physics::articulation::{Articulation, ArticulationDesc, GeomKind};
use std::sync::Arc;

/// How fast the body closes the gap to the Transform's heading, 1/s.
const CATCH_RATE: f32 = 2.0;
/// The fastest forward speed asked of a policy that does not say its own
/// (`max_forward_speed`), in its units (√(g·h)).
const MAX_SPEED: f32 = 0.5;
/// The fastest turn asked of a policy that does not say its own
/// (`max_yaw_rate`), in its units (√(g/h)).
const MAX_TURN: f32 = 0.25;
/// How fast the body closes the gap to the Transform's place, 1/s.
const PLACE_RATE: f32 = 1.0;
/// How far ahead of the Transform the body steers for, in heights.
const LEAD: f32 = 2.0;
/// Actions over which the speed asked comes back after a skill, from 0.
const RECOVER: u32 = 48;
/// The speed a body brakes at before its stand takes over, m/s: the
/// handoff's training (soma_course.py).
const BRAKE_SPEED: f32 = 0.18;
/// Handoff checks (at [`CHECK_HZ`]) before the stand takes over anyway.
const BRAKE_CHECKS: u32 = 240;
/// The links' colour: not the family's skeleton lines.
const COLOUR: [f32; 4] = [1.0, 0.55, 0.15, 1.0];

/// Rest frames: each link's at its hinges' zero, the skeleton's joints'.
#[derive(Clone)]
struct Rest {
    /// Physics' frame onto the skeleton's (up +Y, forward +Z).
    frame: Quat,
    links: Vec<(Vec3, Quat)>,
    /// Each joint's link, the root's always the root link's.
    link_of: Vec<Option<usize>>,
    joints: Vec<(Vec3, Quat)>,
    local: Vec<Quat>,
    offsets: Vec<Vec3>,
    parents: Vec<i32>,
}

impl Rest {
    fn new(desc: &ArticulationDesc, forward: Vec3, skeleton: &ogm::Skeleton, up: Vec3) -> Rest {
        let mut links: Vec<(Vec3, Quat)> = Vec::with_capacity(desc.bodies.len());
        for b in &desc.bodies {
            let (p, r) = (Vec3::from(b.pos), Quat::from_array(b.rot).normalize());
            links.push(match usize::try_from(b.parent) {
                Ok(i) => (links[i].0 + links[i].1 * p, (links[i].1 * r).normalize()),
                Err(_) => (p, r),
            });
        }
        let level = |v: Vec3| (v - up * v.dot(up)).normalize_or_zero();
        let mut forward = level(links[0].1 * forward);
        if forward == Vec3::ZERO {
            forward = level(Vec3::Z);
        }
        let basis = glam::Mat3::from_cols(up.cross(forward), up, forward);
        let frame = Quat::from_mat3(&basis.transpose()).normalize();
        let (wp, wr) = skeleton.rest_world();
        let joints: Vec<(Vec3, Quat)> = wp
            .iter()
            .zip(&wr)
            .map(|(p, r)| {
                let p = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
                (p, ogm::retarget::quat(&r.map(|row| row.map(|x| x as f32))))
            })
            .collect();
        let key = |s: &str| {
            s.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        };
        let mut link_of = vec![None; skeleton.len()];
        for (i, b) in desc.bodies.iter().enumerate() {
            let by_name = skeleton.names.iter().position(|n| key(n) == key(&b.name));
            // Else the joint at the link's rest place, within a centimetre.
            let at = frame * links[i].0;
            let by_place = || {
                joints
                    .iter()
                    .enumerate()
                    .map(|(j, (p, _))| (j, p.distance(at)))
                    .filter(|(_, d)| *d < 0.01)
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .map(|(j, _)| j)
            };
            let j = if b.parent < 0 {
                Some(0)
            } else {
                by_name.or_else(by_place)
            };
            if let Some(j) = j
                && link_of[j].is_none()
            {
                link_of[j] = Some(i);
            }
        }
        // The body's rest where the skeleton's is: moved by the mean gap
        // between the links and the joints they drive (a body may be
        // described anywhere, such as its root at the origin), the root
        // (driven wherever it is) left out.
        let pairs: Vec<Vec3> = link_of
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(j, l)| l.map(|i| joints[j].0 - frame * links[i].0))
            .collect();
        let shift = frame.inverse() * (pairs.iter().sum::<Vec3>() / pairs.len().max(1) as f32);
        for l in &mut links {
            l.0 += shift;
        }
        Rest {
            frame,
            links,
            link_of,
            joints,
            local: skeleton.rest.iter().map(ogm::retarget::quat).collect(),
            offsets: skeleton.offsets.iter().map(|o| Vec3::from(*o)).collect(),
            parents: skeleton.parents.clone(),
        }
    }
}

/// A family agent's simulated body: an `og-embodied/2` policy's in
/// og-physics' articulation, or an MJCF's in MuJoCo ([`MjBody`]).
#[derive(Clone)]
pub(crate) enum Body {
    Articulated(Box<Articulated>),
    Mujoco(Box<MjBody>),
}

impl Body {
    /// The og.motion.setFamily serial and the asset it was started from.
    fn started(&self) -> (u32, &str) {
        match self {
            Body::Articulated(b) => (b.serial, &b.policy),
            Body::Mujoco(b) => (b.serial, &b.id),
        }
    }

    /// The family skeleton's pose where physics has the body, in the
    /// engine's world: each joint's position and rotation.
    pub(crate) fn pose(&self) -> (Vec<Vec3>, Vec<Quat>) {
        match self {
            Body::Articulated(b) => b.pose(),
            Body::Mujoco(b) => b.pose(),
        }
    }

    /// The body's heading as drawn.
    pub(crate) fn heading(&self) -> f32 {
        match self {
            Body::Articulated(b) => b.heading(),
            Body::Mujoco(b) => b.heading(),
        }
    }

    /// What og.motion's dump reports of the body.
    pub(crate) fn report(&self) -> serde_json::Value {
        match self {
            Body::Articulated(b) => b.report(),
            Body::Mujoco(b) => b.report(),
        }
    }
}

/// A family agent's body in og-physics' articulation (`og-embodied/2`).
#[derive(Clone)]
pub(crate) struct Articulated {
    serial: u32,
    policy: String,
    file: Arc<Embodied>,
    body: Articulation,
    gait: Gait,
    /// Physics steps since it started.
    steps: u64,
    /// The skill performed (og.motion.perform).
    skill: Option<Performing>,
    /// Time not yet stepped, s.
    owed: f32,
    /// The body's world into the engine's: a rotation and the point that
    /// lands on `anchor`.
    turn: Quat,
    origin: Vec3,
    anchor: Vec3,
    /// The Transform at the last tick: position and heading.
    was: (Vec3, f32),
    /// Each link's origin as drawn.
    pub(crate) links: Vec<Vec3>,
    /// The skeleton's rest, for the pose; its file's serial.
    rest: Rest,
    /// Policy actions since the last skill or stand ended, for the speed's
    /// recovery.
    since_skill: Option<u32>,
    /// The serial of the last skill asked (og.motion.perform), started once.
    performed: Option<u32>,
    /// The stand, its asset id and steps between its rows, and the gate
    /// handing over to it (og.motion.embody).
    stand: Option<(String, Arc<Skill>, u64)>,
    handoff: Option<(String, Arc<Handoff>)>,
    mode: Mode,
    /// The last command the policy acted on: forward m/s, yaw rad/s.
    command: (f32, f32),
    /// Each skill started: its asset id and the body's time then, s.
    started: Vec<(String, f64)>,
    /// Each handoff to the stand: the body's time, s, the checks it took
    /// and whether the gate passed it (else BRAKE_CHECKS ran out).
    handed: Vec<(f64, u32, bool)>,
}

/// Where a body with a stand is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// On its stand since this step; whether it took a braking walk over.
    Standing(u64, bool),
    Walking,
    /// The policy braking, this many handoff checks in.
    Braking(u32),
}

/// A skill performed: its file, the step it started at and the
/// steps between its rows.
#[derive(Clone)]
struct Performing {
    id: String,
    skill: Arc<Skill>,
    start: u64,
    every: u64,
    /// The speed has come back since it last ended.
    recovered: bool,
}

impl Articulated {
    fn new(
        file: Arc<Embodied>,
        skeleton: &ogm::Skeleton,
        serial: u32,
        policy: String,
        a: &FamilySeen,
    ) -> Result<Articulated, String> {
        let body = Articulation::new(&file.body)?;
        let up = body.up();
        let rest = Rest::new(&file.body, file.forward, skeleton, up);
        let (root, rot) = body.root();
        // The body's frame (x, up, forward on the ground) onto the engine's
        // (x, y, z), then turned to the Transform's heading.
        let level = |v: Vec3| (v - up * v.dot(up)).normalize_or_zero();
        let forward = level(rot * file.forward);
        let forward = if forward == Vec3::ZERO {
            level(Vec3::Z)
        } else {
            forward
        };
        let basis = glam::Mat3::from_cols(up.cross(forward), up, forward);
        let heading = facing::heading(a.rotation);
        let turn =
            (facing::from_heading(heading) * Quat::from_mat3(&basis.transpose())).normalize();
        Ok(Articulated {
            serial,
            policy,
            file,
            body,
            gait: Gait::default(),
            steps: 0,
            skill: None,
            owed: 0.0,
            turn,
            origin: root - up * root.dot(up),
            anchor: a.position,
            was: (a.position, heading),
            links: Vec::new(),
            rest,
            since_skill: None,
            performed: None,
            stand: None,
            handoff: None,
            mode: Mode::Standing(0, false),
            command: (0.0, 0.0),
            started: Vec::new(),
            handed: Vec::new(),
        })
    }

    fn to_engine(&self, p: Vec3) -> Vec3 {
        self.anchor + self.turn * (p - self.origin)
    }

    /// The family skeleton's pose where physics has the body, in the
    /// engine's world: each joint's position and rotation.
    pub(crate) fn pose(&self) -> (Vec<Vec3>, Vec<Quat>) {
        let r = &self.rest;
        let now: Vec<(Vec3, Quat)> = self.body.links().collect();
        let undo = r.frame.inverse();
        let delta = |i: usize| (r.frame * now[i].1 * r.links[i].1.inverse() * undo).normalize();
        let n = r.parents.len();
        let (mut pos, mut rot) = (vec![Vec3::ZERO; n], vec![Quat::IDENTITY; n]);
        for j in 0..n {
            let parent = usize::try_from(r.parents[j]).ok();
            rot[j] = match (r.link_of[j], parent) {
                (Some(i), _) => delta(i) * r.joints[j].1,
                (None, Some(p)) => rot[p] * r.local[j],
                (None, None) => delta(0) * r.joints[j].1,
            }
            .normalize();
            pos[j] = match parent {
                Some(p) => pos[p] + rot[p] * r.offsets[j],
                None => r.frame * now[0].0 + delta(0) * (r.joints[j].0 - r.frame * r.links[0].0),
            };
        }
        let place = self.turn * undo;
        let pos = pos
            .iter()
            .map(|p| self.anchor + place * (*p - r.frame * self.origin))
            .collect();
        let rot = rot.iter().map(|q| (place * *q).normalize()).collect();
        (pos, rot)
    }

    /// The body's heading as drawn.
    pub(crate) fn heading(&self) -> f32 {
        let (_, rot) = self.body.root();
        let f = self.turn * (rot * self.file.forward);
        atan2(f.x, f.z)
    }

    /// The step a skill asked now starts at: the next action, or with its
    /// `entry_phase` walking on to the first action whose gait phase, in
    /// cycles, reaches it plus a whole number of its `phase_period` (where
    /// it was trained to start).
    fn entry(&self, k: &Skill) -> u64 {
        let p = &self.file.policy;
        let sub = u64::from(self.file.substeps);
        let next = self.steps.div_ceil(sub) * sub;
        let Some(entry) = k.entry_phase.filter(|_| p.frequency > 0.0) else {
            return next;
        };
        let period = k.phase_period.filter(|x| *x > 0.0).unwrap_or(1.0);
        let cycles = self.gait.phase / std::f32::consts::TAU;
        let wait = ((entry - cycles).rem_euclid(period) * p.control_hz as f32 / p.frequency).ceil();
        next + wait as u64 * sub
    }

    /// One action: what the body feels, the policy's targets.
    fn act(&mut self, forward_speed: f32, yaw_rate: f32) {
        let (at, rot) = self.body.root();
        let (lin, ang) = self.body.root_velocity();
        let up = self.body.up();
        let (mut q, mut qd) = (Vec::new(), Vec::new());
        self.body.actuated(&mut q, &mut qd);
        let o = Observation {
            up: (rot.inverse() * up).into(),
            linear_velocity: (rot.inverse() * lin).into(),
            angular_velocity: ang.into(),
            root_height: at.dot(up),
            joints: &q,
            joint_velocities: &qd,
            forward_speed,
            yaw_rate,
            jump: false,
            phase: self.gait.phase,
        };
        self.command = (forward_speed, yaw_rate);
        let targets = self.file.policy.act(&o);
        self.body.set_targets(&targets);
        let p = &self.file.policy;
        self.gait.advance(p.frequency, 1.0 / p.control_hz as f32);
    }

    /// The foot named `name`'s first collider's centre, in physics' world.
    fn foot(&self, name: &str) -> Option<Vec3> {
        let i = self.file.body.bodies.iter().position(|l| l.name == name)?;
        (!self.file.body.bodies[i].geoms.is_empty()).then(|| self.body.geom_centre(i, 0))
    }

    /// What the handoff gate feels, in physics' world turned to +Z up.
    fn feel(&self) -> Option<Feel> {
        let to_z = og_core::math::quat_from_rotation_arc(self.body.up(), Vec3::Z);
        let (com, v) = self.body.com();
        let (l, r) = (self.foot("LeftFoot")?, self.foot("RightFoot")?);
        let m = glam::Mat3::from_quat(to_z * self.body.root().1);
        let row = |i: usize| [m.x_axis[i], m.y_axis[i], m.z_axis[i]];
        Some(Feel {
            com: (to_z * com).into(),
            com_velocity: (to_z * v).into(),
            // Right, then left: the gate's training order.
            feet: [(to_z * r).into(), (to_z * l).into()],
            root: [row(0), row(1), row(2)],
            spin: self.body.root_velocity().1.into(),
        })
    }

    /// Row `k` of `skill` (held past its end), with its feedback at
    /// `gain` ([`SOMA_ANKLE_GAIN`] but while a stand catches a brake).
    fn aim(&mut self, skill: &Skill, k: usize, gain: f32) {
        let mut targets = skill.row(k).to_vec();
        if skill.feedback == Some(Feedback::SomaAnkle) {
            let (com, v) = self.body.com();
            if let (Some(l), Some(r)) = (self.foot("LeftFoot"), self.foot("RightFoot")) {
                let axes = SOMA_ANKLES.map(|a| {
                    self.body
                        .hinge_axis(self.file.body.actuators[a].hinge)
                        .into()
                });
                soma_ankle(
                    &mut targets,
                    (com.into(), v.into(), ((l + r) * 0.5).into()),
                    self.body.up().into(),
                    &axes,
                    gain,
                );
            }
        }
        self.body.set_targets(&targets);
    }

    /// One policy action, its speed coming back after a skill or a stand.
    fn walk(&mut self, forward_speed: f32, yaw_rate: f32) {
        let ramp = self
            .since_skill
            .map_or(1.0, |a| (a as f32 / RECOVER as f32).min(1.0));
        self.act(forward_speed * ramp, yaw_rate);
        if let Some(a) = &mut self.since_skill {
            *a += 1;
            if *a >= RECOVER {
                self.since_skill = None;
                // A skill with feedback holds again when still.
                self.skill = self.skill.take().filter(|p| p.skill.feedback.is_some());
                if let Some(p) = &mut self.skill {
                    p.recovered = true;
                }
            }
        }
    }

    /// One tick of `dt` s toward the Transform at `position`, `heading`.
    fn tick(&mut self, position: Vec3, heading: f32, dt: f32) {
        let (was, _) = self.was;
        self.was = (position, heading);
        let step = (position - was) / dt;
        let ahead = facing::from_heading(heading) * Vec3::Z;
        let h = self.file.policy.height;
        let (speed_unit, turn_unit) = ((GRAVITY * h).sqrt(), (GRAVITY / h).sqrt());
        let p = &self.file.policy;
        let fastest = p.max_forward_speed.unwrap_or(MAX_SPEED * speed_unit);
        let turn_most = p.max_yaw_rate.unwrap_or(MAX_TURN * turn_unit);
        // The body follows the Transform: its speed, plus what closes the
        // gap to its place; its heading, or toward a point ahead of it
        // while the body is off its path. Only commands: no force.
        let own = self.heading();
        let mine = facing::from_heading(own) * Vec3::Z;
        let at = self.to_engine(self.body.root().0);
        let off = Vec3::new(position.x - at.x, 0.0, position.z - at.z);
        let moving = step.x * ahead.x + step.z * ahead.z;
        let forward_speed = (moving + PLACE_RATE * off.dot(mine)).clamp(-fastest / 3.0, fastest);
        let aim = off + ahead * (LEAD * h);
        let goal = if off.length() > 0.5 * h {
            atan2(aim.x, aim.z)
        } else {
            heading
        };
        let gap = wrap(goal - own);
        let yaw_rate = (CATCH_RATE * gap).clamp(-turn_most, turn_most);
        let ts = self.body.timestep();
        self.owed += dt;
        // At most a tick and a half of steps: a long tick is drawn short.
        let most = (1.5 * dt / ts).ceil() as u32;
        let mut n = 0;
        let still = moving.abs() < 0.05 * speed_unit && off.length() < 0.5 * h;
        // A stand is left only while the Transform moves or is far ahead.
        let rest = moving.abs() < 0.05 * speed_unit && off.length() < 2.0 * h;
        let sub = u64::from(self.file.substeps);
        let check = ((1.0 / ts).round() as u64 / u64::from(CHECK_HZ)).max(1);
        while self.owed >= ts * 0.999 && n < most {
            // The skill's row now, once it has started (`entry`).
            let since = self
                .skill
                .as_ref()
                .and_then(|p| self.steps.checked_sub(p.start));
            let performing = self.skill.as_ref().zip(since).is_some_and(|(p, since)| {
                let k = (since / p.every) as usize;
                k < p.skill.len() || (p.skill.feedback.is_some() && still)
            });
            let row = self.skill.as_ref().zip(since).and_then(|(p, since)| {
                (performing && since.is_multiple_of(p.every)).then_some((since / p.every) as usize)
            });
            // A skill just over: the speed comes back over RECOVER actions.
            if let Some(p) = &mut self.skill
                && since.is_some()
            {
                if performing {
                    p.recovered = false;
                    self.since_skill = None;
                } else if !p.recovered && self.since_skill.is_none() {
                    self.since_skill = Some(0);
                }
            }
            let action = self.steps.is_multiple_of(sub);
            if let Some(k) = row {
                let k_skill = self
                    .skill
                    .as_ref()
                    .expect("a row is a skill's")
                    .skill
                    .clone();
                if since == Some(0) {
                    let id = self
                        .skill
                        .as_ref()
                        .map(|p| p.id.clone())
                        .unwrap_or_default();
                    self.started.push((id, self.steps as f64 * f64::from(ts)));
                }
                self.aim(&k_skill, k, SOMA_ANKLE_GAIN);
            }
            if performing {
                // The gait keeps time through the skill.
                if action {
                    let p = &self.file.policy;
                    self.gait.advance(p.frequency, 1.0 / p.control_hz as f32);
                }
            } else if let Some((_, stand, every)) = self.stand.clone() {
                // Stand while still; the policy walks off it, and brakes
                // until the gate hands back (or BRAKE_CHECKS pass).
                self.mode = match self.mode {
                    Mode::Standing(..) if !rest => {
                        self.gait = Gait::default();
                        self.since_skill = Some(0);
                        Mode::Walking
                    }
                    Mode::Walking if still => Mode::Braking(0),
                    Mode::Braking(_) if !rest => Mode::Walking,
                    m => m,
                };
                match self.mode {
                    Mode::Standing(from, caught) => {
                        let t = self.steps - from;
                        if t.is_multiple_of(every) {
                            // Softer while it catches a brake.
                            let gain = if caught && (t as f32) * ts < SOMA_ANKLE_CATCH_S {
                                SOMA_ANKLE_CATCH_GAIN
                            } else {
                                SOMA_ANKLE_GAIN
                            };
                            self.aim(&stand, (t / every) as usize % stand.len(), gain);
                        }
                    }
                    Mode::Walking => {
                        if action {
                            self.walk(forward_speed, yaw_rate);
                        }
                    }
                    Mode::Braking(checks) => {
                        if action {
                            self.act(BRAKE_SPEED.min(fastest), 0.0);
                        }
                        if self.steps.is_multiple_of(check) {
                            let checks = checks + 1;
                            let ready = match &self.handoff {
                                None => true,
                                Some((_, h)) => self.feel().is_some_and(|f| h.ready(&f, checks)),
                            };
                            if ready || checks >= BRAKE_CHECKS {
                                let t = self.steps as f64 * f64::from(ts);
                                self.handed.push((t, checks, ready));
                            }
                            self.mode = if ready || checks >= BRAKE_CHECKS {
                                self.since_skill = None;
                                self.aim(&stand, 0, SOMA_ANKLE_CATCH_GAIN);
                                Mode::Standing(self.steps, true)
                            } else {
                                Mode::Braking(checks)
                            };
                        }
                    }
                }
            } else if action {
                self.walk(forward_speed, yaw_rate);
            }
            self.body.step();
            self.steps += 1;
            self.owed -= ts;
            n += 1;
        }
        self.owed = self.owed.min(ts);
    }

    /// What og.motion's dump reports of the body.
    pub(crate) fn report(&self) -> serde_json::Value {
        let (root, _) = self.body.root();
        let at = self.to_engine(root);
        let ts = f64::from(self.body.timestep());
        serde_json::json!({
            "policy": self.policy,
            "time": self.steps as f64 * ts,
            "mode": match self.mode {
                _ if self.stand.is_none() => "policy",
                Mode::Standing(..) => "standing",
                Mode::Walking => "walking",
                Mode::Braking(_) => "braking",
            },
            "forwardCommand": self.command.0,
            "yawCommand": self.command.1,
            "root": [at.x, at.y, at.z],
            "heading": self.heading(),
            "handoffs": self.handed.iter().map(|(t, checks, gate)| serde_json::json!({
                "time": t, "checks": checks, "by": if *gate { "gate" } else { "deadline" },
            })).collect::<Vec<_>>(),
            "skills": self.started.iter().map(|(id, t)| serde_json::json!({"skill": id, "time": t})).collect::<Vec<_>>(),
        })
    }

    /// The body as line segments in the engine's world: each link joined
    /// to its parent, and the capsules and boxes it collides with.
    fn segments(&mut self, out: &mut Vec<Vec3>) {
        let frames: Vec<(Vec3, Quat)> = self.body.links().collect();
        self.links = frames.iter().map(|(p, _)| self.to_engine(*p)).collect();
        for (i, link) in self.file.body.bodies.iter().enumerate() {
            if let Ok(parent) = usize::try_from(link.parent) {
                out.push(self.links[parent]);
                out.push(self.links[i]);
            }
            let (at, rot) = frames[i];
            for g in &link.geoms {
                let gr = rot * Quat::from_array(g.rot).normalize();
                let centre = at + rot * Vec3::from(g.pos);
                match g.kind {
                    GeomKind::Capsule => {
                        let half = gr * Vec3::new(0.0, 0.0, g.size[1]);
                        out.push(self.to_engine(centre - half));
                        out.push(self.to_engine(centre + half));
                    }
                    GeomKind::Box => {
                        let h = Vec3::from(g.size);
                        let corner = |i: u32| {
                            let s = |b: u32| if i & b != 0 { 1.0 } else { -1.0 };
                            self.to_engine(centre + gr * (h * Vec3::new(s(1), s(2), s(4))))
                        };
                        for i in 0..8u32 {
                            for b in [1, 2, 4] {
                                if i & b == 0 {
                                    out.push(corner(i));
                                    out.push(corner(i | b));
                                }
                            }
                        }
                    }
                    GeomKind::Sphere => {
                        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                            let r = gr * (axis * g.size[0]);
                            out.push(self.to_engine(centre - r));
                            out.push(self.to_engine(centre + r));
                        }
                    }
                }
            }
        }
    }
}

/// One tick of every embodied family agent: started where it is new (or
/// given another policy), stepped, drawn.
pub(crate) fn step(
    eng: &Engine,
    bodies: &mut BTreeMap<u64, Body>,
    lines: &mut Vec<og_render::Lines>,
    failures: &mut BTreeMap<u64, String>,
    (agents, goals): (&[FamilySeen], &Goals),
    dt: f32,
) {
    bodies.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    failures.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    let mut points = Vec::new();
    for a in agents {
        let Some(family) = goals.agents.get(&a.entity).and_then(|g| g.family.as_ref()) else {
            continue;
        };
        let heading = facing::heading(a.rotation);
        let command = |initial: f32| {
            let relative = f64::from(heading - initial);
            let (velocity, face) = if let [x, z, s, c, ..] = family.trajectory.as_slice() {
                (
                    glam::DVec2::new(f64::from(*z), f64::from(*x)) * 5.,
                    og_core::math::double::atan2(f64::from(*s), f64::from(*c)),
                )
            } else {
                let (p, h) =
                    super::family::ahead(a, goals.agents.get(&a.entity), (Vec3::ZERO, 0.))[0];
                let v = facing::from_heading(-heading) * (p - a.position) * 5.;
                (
                    glam::DVec2::new(f64::from(v.z), f64::from(v.x)),
                    f64::from(h - heading),
                )
            };
            og_anim::motion::ogm::live::Input {
                velocity: glam::DVec2::from_angle(relative).rotate(velocity),
                facing: relative + face,
                gait: family.gait,
                crouch: family.crouch,
                jump: false,
            }
        };
        // A MuJoCo body starts again when its body, policy or reference changes.
        let wanted = if family.body.is_empty() {
            family.policy.clone()
        } else {
            format!("{}|{}|{}", family.body, family.policy, family.reference)
        };
        if bodies
            .get(&a.entity)
            .is_none_or(|b| b.started() != (family.serial, wanted.as_str()))
        {
            bodies.remove(&a.entity);
            let started = skeleton_of(eng, family).and_then(|skeleton| {
                if family.body.is_empty() {
                    Articulated::new(
                        embodied(eng, &family.policy)?,
                        skeleton.skeleton(),
                        family.serial,
                        family.policy.clone(),
                        a,
                    )
                    .map(|b| Body::Articulated(Box::new(b)))
                } else {
                    let policy = if family.policy.is_empty() {
                        None
                    } else {
                        let reference = reference_of(eng, &family.reference)?;
                        let input =
                            if matches!(&*reference, og_anim::motion::ogm::live::Source::Live(_)) {
                                command(heading)
                            } else {
                                Default::default()
                            };
                        Some((onnx(eng, &family.policy)?, reference, input))
                    };
                    MjBody::new(
                        mjcf(eng, &family.body)?,
                        skeleton.skeleton(),
                        family.serial,
                        wanted.clone(),
                        (a.position, facing::heading(a.rotation)),
                        policy,
                    )
                    .map(|b| Body::Mujoco(Box::new(b)))
                }
            });
            match started {
                Ok(b) => {
                    bodies.insert(a.entity, b);
                    failures.remove(&a.entity);
                }
                Err(why) => {
                    failures.insert(a.entity, why);
                    continue;
                }
            }
        }
        let b = match bodies.get_mut(&a.entity).expect("started above") {
            Body::Articulated(b) => b,
            Body::Mujoco(b) => {
                if dt > 0.0 {
                    b.tick(dt, command, family.jump_serial, family.jump_target);
                }
                if a.skeleton.is_none() || family.preview {
                    b.segments(&mut points);
                }
                continue;
            }
        };
        // The stand and its gate, when given or changed.
        if b.stand.as_ref().map(|s| s.0.as_str()).unwrap_or("") != family.stand {
            b.stand = None;
            if !family.stand.is_empty() {
                match skill(eng, &family.stand) {
                    Ok(k) => {
                        let hz = (1.0 / b.body.timestep()).round() as u32;
                        b.stand = Some((
                            family.stand.clone(),
                            k.clone(),
                            u64::from(hz / k.control_hz),
                        ));
                    }
                    Err(why) => {
                        failures.insert(a.entity, why);
                    }
                }
            }
        }
        if b.handoff.as_ref().map(|s| s.0.as_str()).unwrap_or("") != family.handoff {
            b.handoff = None;
            if !family.handoff.is_empty() {
                match handoff(eng, &family.handoff) {
                    Ok(h) => b.handoff = Some((family.handoff.clone(), h)),
                    Err(why) => {
                        failures.insert(a.entity, why);
                    }
                }
            }
        }
        // A skill asked (og.motion.perform) starts on the next step, once.
        if b.performed != Some(family.skill_serial) {
            b.performed = Some(family.skill_serial);
            b.skill = None;
            if !family.skill.is_empty() {
                match skill(eng, &family.skill) {
                    Ok(k) => {
                        let hz = (1.0 / b.body.timestep()).round() as u32;
                        let start = b.entry(&k);
                        b.skill = Some(Performing {
                            id: family.skill.clone(),
                            every: u64::from(hz / k.control_hz),
                            skill: k,
                            start,
                            recovered: false,
                        });
                    }
                    Err(why) => {
                        failures.insert(a.entity, why);
                    }
                }
            }
        }
        if dt > 0.0 {
            b.tick(a.position, facing::heading(a.rotation), dt);
        }
        // Lines where there is no skin to draw on, or to preview.
        if a.skeleton.is_none() || family.preview {
            b.segments(&mut points);
        }
    }
    if cfg!(not(feature = "publish")) && !points.is_empty() {
        lines.push(og_render::debug::segments(points, COLOUR, 2.0));
    }
}
