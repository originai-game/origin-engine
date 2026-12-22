//! Family agents drawn as MuJoCo bodies (og.motion.embody `body`): the MJCF
//! a policy was trained on, run by MuJoCo itself (og-mujoco) at the model's
//! own timestep. With an ONNX policy the body tracks its reference motion
//! ([`Tracker`]: each clip from its first frame, the next when one ends or
//! the body falls, looping); without one its servos hold the model's
//! default pose.
//!
//! MuJoCo's world stays its own: Z up, x forward, y left. It meets the
//! engine's once, where the body is drawn: the engine's (left, up,
//! forward) is MuJoCo's (y, z, x) ([`frame`]), then the body is put where
//! it was embodied (its root over the Transform, its forward along the
//! heading).
//!
//! **The pose.** A body named `bone<index>` drives the family skeleton's
//! joint of that index, and the free joint's body the skeleton's root: the
//! joint keeps the place and turn it had from its body at rest, so it goes
//! where the body goes, however many hinges turn the body. A joint without
//! a body keeps its rest under its parent. The body faces where MuJoCo's x
//! pointed in its root's frame at rest, whatever that frame's own axes.
//! The family presenter draws that pose on the og.Skeleton, skinned
//! (`family`).
//!
//! Deterministic as MuJoCo is: the same library steps the same bits from
//! the same state. Presentation only: nothing here writes the world.

use super::*;
use glam::Quat;
use og_anim::motion::ogm::live::{Input, Live, Source};
use og_anim::motion::ogm::{self, Onnx, Reference, Tracker, track::End, track::Tick};
use og_mujoco::{Data, Joint, Model};
use std::sync::Arc;

/// MuJoCo's frame onto the engine's: x forward to +Z, y left to +X, z up
/// to +Y.
fn frame() -> Quat {
    Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y))
}

/// A MuJoCo position in the engine's axes.
fn position(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[1] as f32, p[2] as f32, p[0] as f32)
}

/// A MuJoCo rotation (`w, x, y, z`) in the engine's axes.
fn rotation(q: [f64; 4], f: Quat) -> Quat {
    let q = Quat::from_xyzw(q[1] as f32, q[2] as f32, q[3] as f32, q[0] as f32);
    (f * q * f.inverse()).normalize()
}

/// The skeleton against the model: each joint's body and its place on it.
#[derive(Clone)]
struct Rig {
    /// Each joint's body, and its rest frame in that body's rest frame.
    drive: Vec<Option<(usize, Vec3, Quat)>>,
    local: Vec<Quat>,
    offsets: Vec<Vec3>,
    parents: Vec<i32>,
}

impl Rig {
    fn new(model: &Model, rest: &Data, skeleton: &ogm::Skeleton) -> Result<Rig, String> {
        let f = frame();
        let root = (0..model.njnt())
            .find(|&j| model.joint_kind(j) == Joint::Free)
            .map(|j| model.joint_body(j))
            .ok_or("the body has no free joint: its root moves freely")?;
        let n = skeleton.len();
        let mut body_of = vec![None; n];
        body_of[0] = Some(root);
        for b in 1..model.nbody() {
            if let Some(j) = model
                .body_name(b)
                .and_then(|s| s.strip_prefix("bone"))
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&j| j > 0 && j < n)
            {
                body_of[j] = Some(b);
            }
        }
        if body_of.iter().skip(1).all(Option::is_none) {
            return Err(format!(
                "no body is named bone<index> for a joint of the family's {n}-joint skeleton"
            ));
        }
        let (wp, wr) = skeleton.rest_world();
        let drive = body_of
            .iter()
            .enumerate()
            .map(|(j, b)| {
                b.map(|b| {
                    let (bp, br) = (position(rest.xpos()[b]), rotation(rest.xquat()[b], f));
                    let jp = Vec3::new(wp[j][0] as f32, wp[j][1] as f32, wp[j][2] as f32);
                    let jr = ogm::retarget::quat(&wr[j].map(|row| row.map(|x| x as f32)));
                    (b, br.inverse() * (jp - bp), (br.inverse() * jr).normalize())
                })
            })
            .collect();
        Ok(Rig {
            drive,
            local: skeleton.rest.iter().map(ogm::retarget::quat).collect(),
            offsets: skeleton.offsets.iter().map(|o| Vec3::from(*o)).collect(),
            parents: skeleton.parents.clone(),
        })
    }
}

#[derive(Clone)]
enum Playback {
    Clips(Arc<Reference>),
    Live(Box<Live>, f32),
}

/// A tracking policy following its reference on a body.
#[derive(Clone)]
struct Track {
    policy: Arc<Onnx>,
    reference: Playback,
    tracker: Tracker,
    /// Clips completed and fallen from; the last control tick.
    completed: u32,
    falls: u32,
    jump_serial: u32,
    last: Option<Tick>,
}

/// A family agent's MuJoCo body.
#[derive(Clone)]
pub(crate) struct MjBody {
    pub(super) serial: u32,
    /// The MJCF's asset id.
    pub(super) id: String,
    data: Data,
    /// The root's body, and the model's forward in its frame at rest: a
    /// root body's own axes need not face MuJoCo's x (a rig joint's frame).
    root: usize,
    forward: Vec3,
    /// The policy tracking its reference, with what it has done.
    track: Option<Box<Track>>,
    rig: Arc<Rig>,
    /// Time not yet stepped, s.
    owed: f64,
    /// MuJoCo's world (in the engine's axes) into the engine's: a turn and
    /// the point that lands on `anchor`.
    turn: Quat,
    origin: Vec3,
    anchor: Vec3,
}

impl MjBody {
    pub(super) fn new(
        model: Arc<Model>,
        skeleton: &ogm::Skeleton,
        serial: u32,
        id: String,
        (anchor, heading): (Vec3, f32),
        policy: Option<(Arc<Onnx>, Arc<Source>, Input)>,
    ) -> Result<MjBody, String> {
        let mut data = Data::new(model.clone());
        // The servos hold the default pose.
        for i in 0..model.nu() {
            data.ctrl_mut()[i] = model.qpos0()[model.joint_qpos(model.actuator_joint(i))];
        }
        let rig = Rig::new(&model, &data, skeleton)?;
        let root = rig.drive[0].expect("the root is driven").0;
        let forward = rotation(data.xquat()[root], frame()).inverse() * Vec3::Z;
        let track = match policy {
            None => None,
            Some((policy, source, input)) => {
                let mut tracker = source.tracker(&model, &policy)?;
                let reference = match &*source {
                    Source::Clips(r) => {
                        tracker.start(&mut data, r, 0);
                        Playback::Clips(r.clone())
                    }
                    Source::Live(db) => Playback::Live(
                        Box::new(Live::start(db.clone(), &mut data, &mut tracker, input)),
                        heading,
                    ),
                };
                Some(Box::new(Track {
                    policy,
                    reference,
                    tracker,
                    completed: 0,
                    falls: 0,
                    jump_serial: 0,
                    last: None,
                }))
            }
        };
        let at = position(data.xpos()[root]);
        let mut b = MjBody {
            serial,
            id,
            data,
            root,
            forward,
            track,
            rig: Arc::new(rig),
            owed: 0.0,
            turn: Quat::IDENTITY,
            origin: Vec3::new(at.x, 0.0, at.z),
            anchor,
        };
        // Its forward along the Transform's heading.
        b.turn = facing::from_heading(heading - b.own_heading());
        Ok(b)
    }

    fn to_engine(&self, p: Vec3) -> Vec3 {
        self.anchor + self.turn * (p - self.origin)
    }

    /// The root's heading in MuJoCo's world, engine axes.
    fn own_heading(&self) -> f32 {
        let f = rotation(self.data.xquat()[self.root], frame()) * self.forward;
        og_core::math::atan2(f.x, f.z)
    }

    /// The body's heading as drawn.
    pub(crate) fn heading(&self) -> f32 {
        let f = self.turn * (rotation(self.data.xquat()[self.root], frame()) * self.forward);
        og_core::math::atan2(f.x, f.z)
    }

    pub(super) fn jump_report(&self) -> ogm::live::JumpReport {
        if let Some(Playback::Live(live, _)) = self.track.as_ref().map(|t| &t.reference) {
            let mut report = live.jump_report();
            if let Some(a) = &mut report.attempt {
                let dir = self.turn * facing::from_heading(a.heading as f32) * Vec3::Z;
                a.heading = f64::from(og_core::math::atan2(dir.x, dir.z));
            }
            report
        } else {
            Default::default()
        }
    }

    /// `dt` s of physics: in control ticks of the policy's while it
    /// tracks, else in steps of the model's timestep.
    pub(super) fn tick(
        &mut self,
        dt: f32,
        command: impl FnOnce(f32) -> Input,
        jump_serial: u32,
        target: Option<ogm::live::JumpTarget>,
    ) {
        let heading = target
            .filter(|_| {
                self.track
                    .as_ref()
                    .is_some_and(|t| t.jump_serial != jump_serial)
            })
            .map(|_| self.own_heading());
        let ts = self.data.model().timestep();
        self.owed += f64::from(dt);
        let Some(t) = &mut self.track else {
            while self.owed >= ts {
                self.data.step();
                self.owed -= ts;
            }
            return;
        };
        let period = ts * t.tracker.substeps as f64;
        let input = match &t.reference {
            Playback::Live(_, initial) => command(*initial),
            Playback::Clips(_) => Input::default(),
        };
        // Within a step of rounding: 1/30 s is two 1/60 s ticks.
        while self.owed >= period - 0.5 * ts {
            let tick = match &mut t.reference {
                Playback::Clips(r) => t.tracker.tick(&mut self.data, r, &t.policy),
                Playback::Live(live, _) => {
                    let jump = jump_serial != t.jump_serial;
                    t.jump_serial = jump_serial;
                    if jump && let (Some(goal), Some(yaw)) = (target, heading) {
                        live.request_jump(&mut self.data, input, jump_serial, goal, f64::from(yaw));
                    }
                    live.tick(
                        &mut self.data,
                        &mut t.tracker,
                        &t.policy,
                        Input {
                            jump: jump && target.is_none(),
                            ..input
                        },
                    )
                }
            };
            self.owed -= period;
            if let Some(end) = tick.end {
                match end {
                    End::Done => t.completed += 1,
                    End::Fell => t.falls += 1,
                }
                if let Playback::Clips(r) = &t.reference {
                    let next = (t.tracker.clip + 1) % r.starts.len();
                    t.tracker.start(&mut self.data, r, next);
                }
            }
            t.last = Some(tick);
        }
    }

    /// The family skeleton's pose where MuJoCo has the body, in the
    /// engine's world: each joint's position and rotation.
    pub(crate) fn pose(&self) -> (Vec<Vec3>, Vec<Quat>) {
        let f = frame();
        let r = &self.rig;
        let n = r.parents.len();
        let (mut pos, mut rot) = (vec![Vec3::ZERO; n], vec![Quat::IDENTITY; n]);
        for j in 0..n {
            match (r.drive[j], usize::try_from(r.parents[j]).ok()) {
                (Some((b, at, turn)), _) => {
                    let (bp, br) = (
                        position(self.data.xpos()[b]),
                        rotation(self.data.xquat()[b], f),
                    );
                    pos[j] = self.to_engine(bp + br * at);
                    rot[j] = (self.turn * br * turn).normalize();
                }
                (None, Some(p)) => {
                    rot[j] = (rot[p] * r.local[j]).normalize();
                    pos[j] = pos[p] + rot[p] * r.offsets[j];
                }
                (None, None) => unreachable!("the root is driven"),
            }
        }
        (pos, rot)
    }

    /// What og.motion's dump reports of the body.
    pub(crate) fn report(&self) -> serde_json::Value {
        let at = self.to_engine(position(self.data.xpos()[self.root]));
        serde_json::json!({
            "body": self.id.split('|').next(),
            "physics": "mujoco",
            "time": self.data.time(),
            "timestep": self.data.model().timestep(),
            "root": [at.x, at.y, at.z],
            "heading": self.heading(),
            "resets": self.data.resets(),
            "tracking": self.track.as_ref().map(|t| serde_json::json!({
                "clip": match &t.reference {Playback::Clips(r)=>r.names[t.tracker.clip].as_str(),Playback::Live(..)=>"live"},
                "clipIndex": t.tracker.clip,
                "gait": match &t.reference {Playback::Clips(_)=>None,Playback::Live(live,_)=>Some(live.gait_report())},
                "frame": match &t.reference {Playback::Clips(_)=>t.tracker.frame, Playback::Live(..)=>t.last.map_or(0,|l|l.frame)},
                "completed": t.completed,
                "falls": t.falls,
                "rootError": t.last.map(|l| l.root_error),
                "jointError": t.last.map(|l| l.joint_error),
            })),
        })
    }

    /// Each body joined to its parent, as line segments in the engine's world.
    pub(super) fn segments(&self, out: &mut Vec<Vec3>) {
        let parents = self.data.model().body_parent();
        for (b, &p) in parents.iter().enumerate().skip(1) {
            let p = p as usize;
            if p > 0 {
                out.push(self.to_engine(position(self.data.xpos()[p])));
                out.push(self.to_engine(position(self.data.xpos()[b])));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trunk on a free joint and a leg on a hinge about y (left), named
    /// by the skeleton's joint 1; the skeleton's root lies below the trunk
    /// and its joint 2, a foot, hangs under joint 1 with no body.
    const XML: &str = r#"<mujoco><option timestep="0.005"/><worldbody>
      <geom type="plane" size="0 0 .1"/>
      <body name="trunk" pos="0.1 0 0.6"><freejoint/><geom type="box" size=".2 .1 .05" mass="5"/>
        <body name="bone1" pos="0.3 0.1 0"><joint name="hip" axis="0 1 0"/>
          <geom type="capsule" fromto="0 0 0 0 0 -.3" size=".03" mass=".5"/></body></body>
      </worldbody><actuator><position joint="hip" kp="50"/></actuator></mujoco>"#;

    fn skeleton() -> ogm::Skeleton {
        let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        ogm::Skeleton {
            names: vec!["Root".into(), "Leg".into(), "Foot".into()],
            parents: vec![-1, 0, 1],
            // Engine axes: the root under the trunk, the leg where body
            // "1" is (MuJoCo (0.4, 0.1, 0.6)), the foot 0.2 below it.
            offsets: vec![[0.0, 0.2, 0.1], [0.1, 0.4, 0.3], [0.0, -0.2, 0.0]],
            rest: vec![id; 3],
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-5
    }

    #[test]
    fn mujoco_bodies_drive_their_joints_in_the_engines_axes() {
        if let Err(why) = og_mujoco::open() {
            eprintln!("skipped: {why}");
            return;
        }
        let model = Arc::new(Model::from_xml(XML.as_bytes()).expect("the model"));
        let mut b = MjBody::new(
            model,
            &skeleton(),
            1,
            "body.xml".into(),
            (Vec3::ZERO, 0.0),
            None,
        )
        .expect("the body");
        // At rest, the trunk's ground point on the anchor: MuJoCo's (x, y, z)
        // is the engine's (z, x, y), less the trunk's (0, 0, 0.1).
        let (p, _) = b.pose();
        assert!(near(p[0], Vec3::new(0.0, 0.2, 0.0)), "{:?}", p[0]);
        assert!(near(p[1], Vec3::new(0.1, 0.6, 0.3)), "{:?}", p[1]);
        assert!(near(p[2], Vec3::new(0.1, 0.4, 0.3)), "{:?}", p[2]);
        assert!(b.heading().abs() < 1e-6);
        // The hinge turned 0.5 rad about MuJoCo's y (the engine's x)
        // swings the foot, which has no body, forward and up with the leg:
        // down (0, 0, -1) becomes (-sin, 0, -cos) in MuJoCo.
        b.data.qpos_mut()[7] = 0.5;
        b.data.forward();
        let (p, _) = b.pose();
        let swing = Vec3::new(0.0, -og_core::math::cos(0.5), -og_core::math::sin(0.5)) * 0.2;
        assert!(near(p[1], Vec3::new(0.1, 0.6, 0.3)), "{:?}", p[1]);
        assert!(near(p[2], p[1] + swing), "{:?} {:?}", p[2], p[1]);
        // Embodied facing +X (heading pi/2) its forward is drawn along +X.
        let model = b.data.model().clone();
        let b = MjBody::new(
            model,
            &skeleton(),
            1,
            "body.xml".into(),
            (Vec3::new(5.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2),
            None,
        )
        .expect("the body");
        let (p, _) = b.pose();
        assert!((b.heading() - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!(p[1].x > 5.25 && (p[1].z + 0.1).abs() < 1e-5, "{:?}", p[1]);
    }

    #[test]
    fn a_root_whose_frame_is_turned_still_faces_the_models_forward() {
        if let Err(why) = og_mujoco::open() {
            eprintln!("skipped: {why}");
            return;
        }
        // The root's frame turned a quarter about up, as a rig joint's
        // frame may be: its own x is MuJoCo's y, but the model faces x.
        let xml = XML.replace(r#"pos="0.1 0 0.6">"#, r#"pos="0.1 0 0.6" euler="0 0 90">"#);
        let model = Arc::new(Model::from_xml(xml.as_bytes()).expect("the model"));
        for heading in [0.0, std::f32::consts::FRAC_PI_2] {
            let b = MjBody::new(
                model.clone(),
                &skeleton(),
                1,
                "body.xml".into(),
                (Vec3::ZERO, heading),
                None,
            )
            .expect("the body");
            // MuJoCo's x is drawn along the heading.
            let at = b.data.xpos()[b.root];
            let ahead = [at[0] + 1.0, at[1], at[2]];
            let drawn = b.to_engine(position(ahead)) - b.to_engine(position(at));
            let want = Vec3::new(
                og_core::math::sin(heading),
                0.0,
                og_core::math::cos(heading),
            );
            assert!(near(drawn, want), "{drawn:?} for {heading}");
        }
    }
}
