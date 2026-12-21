//! A tracking policy (mjlab's motion tracking, exported as ONNX) run on the
//! MJCF it was trained on, in MuJoCo itself, following a [`Reference`]:
//! what training's `track_rollout.py` does, step for step.
//!
//! The policy's metadata says everything: `physics_hz` (the scene's
//! timestep), `control_hz` (one action every `physics_hz / control_hz`
//! steps, and the reference's `fps`), `joint_names` (the scene's hinges, in
//! order, each driven by the actuator of the same index),
//! `default_joint_pos`, `action_scale`, `action_offset` (`reference`: the
//! targets are the reference's joint pose plus the scaled action, else the
//! default pose's), `observation_names` (the terms below, in order),
//! `anchor_body_name` (the free root's body; the reference's bodies run in
//! model order from it) and `termination_names`/`termination_thresholds`.
//!
//! On control tick `k` of a clip the policy sees the reference's frame
//! `k + 1`, the pose the step ends at, and its targets come from that frame:
//!
//! | term | |
//! |---|---|
//! | `command` | the frame's joint positions and velocities |
//! | `motion_anchor_pos_b` | the frame's anchor position, in the anchor's frame |
//! | `motion_anchor_ori_b` | the frame's anchor rotation in the anchor's frame, its first two columns by row |
//! | `base_lin_vel`, `base_ang_vel` | the `imu_lin_vel` and `imu_ang_vel` sensors |
//! | `joint_pos` | the hinges less the default pose |
//! | `joint_vel` | the hinges' velocities |
//! | `actions` | the last action (zero after a reset) |
//!
//! A clip starts on its first frame (the free root's angular velocity
//! turned into the root's frame, MuJoCo's convention) and ends when it runs
//! out or the body fails the limits it was trained under (`anchor_pos`: the
//! anchor's height off the frame's; `anchor_ori`: its tilt, as the up
//! components of the two rotations; `ee_body_pos`: a lower leg's height off
//! the frame's; `anchor_far`: the anchor's distance from the frame's).
//!
//! Deterministic as MuJoCo and [`Onnx`] are.

use og_mujoco::{Data, Joint, Model};

use super::onnx::Onnx;
use super::reference::Reference;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Term {
    Command,
    AnchorPos,
    AnchorOri,
    LinVel,
    AngVel,
    JointPos,
    JointVel,
    Actions,
}

/// Why a clip ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// It ran out of frames.
    Done,
    /// The body failed a limit.
    Fell,
}

/// One control tick's outcome: the reference frame reached, the anchor's
/// distance from the frame's, m, the hinges' mean error, rad, and whether
/// the clip ended.
#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub frame: usize,
    pub root_error: f64,
    pub joint_error: f64,
    pub end: Option<End>,
}

/// A tracking policy on its scene, following its reference.
#[derive(Clone, Debug)]
pub struct Tracker {
    terms: Vec<Term>,
    default: Vec<f64>,
    scale: Vec<f64>,
    residual: bool,
    /// anchor_pos, anchor_ori, ee_body_pos, anchor_far.
    limits: [f64; 4],
    /// Physics steps per action.
    pub substeps: usize,
    /// The anchor's body and the lower legs' (their parents not the anchor).
    anchor: usize,
    lower: Vec<usize>,
    lin_vel: usize,
    ang_vel: usize,
    joints: usize,
    /// The last action, and where the body is: its clip and frame.
    pub last: Vec<f64>,
    pub clip: usize,
    pub frame: usize,
}

impl Tracker {
    /// The policy checked against its scene and reference.
    pub fn new(model: &Model, policy: &Onnx, reference: &Reference) -> Result<Tracker, String> {
        let physics = policy.numbers("physics_hz")?[0];
        let control = policy.numbers("control_hz")?[0];
        if (model.timestep() * physics - 1.0).abs() > 1e-6 {
            return Err(format!(
                "the scene steps {} s and the policy was trained at {physics} Hz",
                model.timestep()
            ));
        }
        let substeps = (physics / control).round() as usize;
        if substeps == 0 || (substeps as f64 * control - physics).abs() > 1e-6 {
            return Err(format!(
                "{control} Hz control does not divide {physics} Hz physics"
            ));
        }
        if (reference.fps - control).abs() > 1e-6 {
            return Err(format!(
                "the reference runs at {} fps and the policy acts at {control} Hz",
                reference.fps
            ));
        }
        let names: Vec<&str> = policy.meta("joint_names")?.split(',').collect();
        let hinges: Vec<&str> = (1..model.njnt())
            .map(|j| model.joint_name(j).unwrap_or(""))
            .collect();
        if names != hinges
            || model.joint_kind(0) != Joint::Free
            || (1..model.njnt()).any(|j| model.joint_kind(j) != Joint::Hinge)
        {
            return Err(format!(
                "the policy's joints {names:?} are not the scene's free root then hinges {hinges:?}"
            ));
        }
        let joints = names.len();
        if model.nu() != joints || (0..joints).any(|i| model.actuator_joint(i) != i + 1) {
            return Err("the scene's actuators do not drive its hinges in order".into());
        }
        if reference.joints != joints {
            return Err(format!(
                "the reference has {} joints and the policy {joints}",
                reference.joints
            ));
        }
        let anchor_name = policy.meta("anchor_body_name")?;
        let anchor = model
            .body(anchor_name)
            .ok_or_else(|| format!("the scene has no body {anchor_name}"))?;
        if model.nbody() - anchor != reference.bodies {
            return Err(format!(
                "the reference has {} bodies and the scene {} from {anchor_name}",
                reference.bodies,
                model.nbody() - anchor
            ));
        }
        let parents = model.body_parent();
        let lower = (anchor..model.nbody())
            .filter(|&b| parents[b] as usize > anchor)
            .collect();
        let sensor = |name: &str| match model.sensor(name) {
            Some((adr, 3)) => Ok(adr),
            _ => Err(format!("the scene has no 3-wide sensor {name}")),
        };
        let (lin_vel, ang_vel) = (sensor("imu_lin_vel")?, sensor("imu_ang_vel")?);
        let terms = policy
            .meta("observation_names")?
            .split(',')
            .map(|t| match t {
                "command" => Ok(Term::Command),
                "motion_anchor_pos_b" => Ok(Term::AnchorPos),
                "motion_anchor_ori_b" => Ok(Term::AnchorOri),
                "base_lin_vel" => Ok(Term::LinVel),
                "base_ang_vel" => Ok(Term::AngVel),
                "joint_pos" => Ok(Term::JointPos),
                "joint_vel" => Ok(Term::JointVel),
                "actions" => Ok(Term::Actions),
                other => Err(format!("the observation term {other} is not made")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let width: usize = terms
            .iter()
            .map(|t| match t {
                Term::Command => 2 * joints,
                Term::AnchorPos | Term::LinVel | Term::AngVel => 3,
                Term::AnchorOri => 6,
                Term::JointPos | Term::JointVel | Term::Actions => joints,
            })
            .sum();
        if width != policy.inputs || policy.outputs != joints {
            return Err(format!(
                "the policy takes {} numbers and gives {}; its terms make {width} for {joints} joints",
                policy.inputs, policy.outputs
            ));
        }
        let per_joint = |key: &str| -> Result<Vec<f64>, String> {
            match policy.numbers(key)?.as_slice() {
                [one] => Ok(vec![*one; joints]),
                all if all.len() == joints => Ok(all.to_vec()),
                all => Err(format!(
                    "{key} has {} numbers for {joints} joints",
                    all.len()
                )),
            }
        };
        let names: Vec<&str> = policy.meta("termination_names")?.split(',').collect();
        let values = policy.numbers("termination_thresholds")?;
        let limit = |n: &str, otherwise: Option<f64>| {
            names
                .iter()
                .position(|x| *x == n)
                .and_then(|i| values.get(i).copied())
                .or(otherwise)
                .ok_or_else(|| format!("the policy has no termination threshold {n}"))
        };
        Ok(Tracker {
            terms,
            default: per_joint("default_joint_pos")?,
            scale: per_joint("action_scale")?,
            residual: policy.metadata.get("action_offset").map(String::as_str) == Some("reference"),
            limits: [
                limit("anchor_pos", None)?,
                limit("anchor_ori", None)?,
                limit("ee_body_pos", None)?,
                limit("anchor_far", Some(f64::INFINITY))?,
            ],
            substeps,
            anchor,
            lower,
            lin_vel,
            ang_vel,
            joints,
            last: vec![0.0; joints],
            clip: 0,
            frame: 0,
        })
    }

    /// The body on clip `clip`'s first frame, still.
    pub fn start(&mut self, data: &mut Data, reference: &Reference, clip: usize) {
        let t = reference.clip(clip).start;
        data.reset();
        let (p, q, v, w) = (
            reference.pos(t, 0),
            reference.quat(t, 0),
            reference.lin_vel(t, 0),
            reference.ang_vel(t, 0),
        );
        let qpos = data.qpos_mut();
        qpos[..3].copy_from_slice(&p);
        qpos[3..7].copy_from_slice(&q);
        for (x, j) in qpos[7..].iter_mut().zip(reference.joint_pos(t)) {
            *x = f64::from(*j);
        }
        // The world angular velocity in the root's frame: Rᵀ·w, summed as
        // training's NumPy does (fused, first row first).
        let r = og_mujoco::quat_to_mat(q);
        let qvel = data.qvel_mut();
        qvel[..3].copy_from_slice(&v);
        for i in 0..3 {
            qvel[3 + i] = r[6 + i].mul_add(w[2], r[3 + i].mul_add(w[1], r[i] * w[0]));
        }
        for (x, j) in qvel[6..].iter_mut().zip(reference.joint_vel(t)) {
            *x = f64::from(*j);
        }
        data.forward();
        self.last.iter_mut().for_each(|a| *a = 0.0);
        self.clip = clip;
        self.frame = t;
    }

    /// The observation toward frame `t`.
    pub fn observe(&self, data: &Data, reference: &Reference, t: usize) -> Vec<f32> {
        let r = &data.xmat()[self.anchor];
        // Rᵀ·v and Rᵀ·M, R row major.
        let rt = |v: [f64; 3], i: usize| r[i] * v[0] + r[3 + i] * v[1] + r[6 + i] * v[2];
        let mut out = Vec::with_capacity(4 * self.joints + 12);
        for term in &self.terms {
            match term {
                Term::Command => {
                    out.extend(reference.joint_pos(t).iter().map(|x| f64::from(*x)));
                    out.extend(reference.joint_vel(t).iter().map(|x| f64::from(*x)));
                }
                Term::AnchorPos => {
                    let (p, x) = (reference.pos(t, 0), data.xpos()[self.anchor]);
                    let d = [p[0] - x[0], p[1] - x[1], p[2] - x[2]];
                    out.extend((0..3).map(|i| rt(d, i)));
                }
                Term::AnchorOri => {
                    let m = og_mujoco::quat_to_mat(reference.quat(t, 0));
                    for i in 0..3 {
                        for j in 0..2 {
                            out.push(rt([m[j], m[3 + j], m[6 + j]], i));
                        }
                    }
                }
                Term::LinVel => out.extend(&data.sensordata()[self.lin_vel..self.lin_vel + 3]),
                Term::AngVel => out.extend(&data.sensordata()[self.ang_vel..self.ang_vel + 3]),
                Term::JointPos => out.extend(
                    data.qpos()[7..]
                        .iter()
                        .zip(&self.default)
                        .map(|(q, d)| q - d),
                ),
                Term::JointVel => out.extend(&data.qvel()[6..]),
                Term::Actions => out.extend(&self.last),
            }
        }
        out.into_iter().map(|x| x as f32).collect()
    }

    /// Acts `action` toward frame `t`: the targets, `substeps` physics
    /// steps, the state's derived quantities.
    pub fn apply(&mut self, data: &mut Data, reference: &Reference, t: usize, action: &[f64]) {
        self.last.copy_from_slice(action);
        let pose = reference.joint_pos(t);
        for (i, c) in data.ctrl_mut().iter_mut().enumerate() {
            let base = if self.residual {
                f64::from(pose[i])
            } else {
                self.default[i]
            };
            *c = base + self.scale[i] * self.last[i];
        }
        for _ in 0..self.substeps {
            data.step();
        }
        data.forward();
    }

    /// Whether the body failed its limits at frame `t`.
    pub fn failed(&self, data: &Data, reference: &Reference, t: usize) -> bool {
        let (p, x) = (reference.pos(t, 0), data.xpos()[self.anchor]);
        let off = [p[0] - x[0], p[1] - x[1], p[2] - x[2]];
        let target = og_mujoco::quat_to_mat(reference.quat(t, 0));
        let lower = self
            .lower
            .iter()
            .map(|&b| (reference.pos(t, b - self.anchor)[2] - data.xpos()[b][2]).abs())
            .fold(0.0, f64::max);
        let [pos, ori, ee, far] = self.limits;
        off[2].abs() > pos
            || (target[8] - data.xmat()[self.anchor][8]).abs() > ori
            || lower > ee
            || (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() > far
    }

    /// One control tick along the clip: the policy acts toward the next
    /// frame. At a clip's end (or a fall) the caller starts another.
    pub fn tick(&mut self, data: &mut Data, reference: &Reference, policy: &Onnx) -> Tick {
        let t = self.frame + 1;
        let obs = self.observe(data, reference, t);
        let action: Vec<f64> = policy
            .run(&obs)
            .expect("the policy was checked against its terms")
            .into_iter()
            .map(f64::from)
            .collect();
        self.apply(data, reference, t, &action);
        self.frame = t;
        let (p, x) = (reference.pos(t, 0), data.xpos()[self.anchor]);
        let d = [p[0] - x[0], p[1] - x[1], p[2] - x[2]];
        let root_error = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let joint_error = data.qpos()[7..]
            .iter()
            .zip(reference.joint_pos(t))
            .map(|(q, r)| (f64::from(*r) - q).abs())
            .sum::<f64>()
            / self.joints as f64;
        let end = if self.failed(data, reference, t) {
            Some(End::Fell)
        } else if t + 1 >= reference.clip(self.clip).end {
            Some(End::Done)
        } else {
            None
        };
        Tick {
            frame: t,
            root_error,
            joint_error,
            end,
        }
    }
}
