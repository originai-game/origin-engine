//! An articulated body on its own: a tree of rigid links joined by hinges,
//! a free root, position servos on chosen hinges and a ground plane, stepped
//! as a reduced-coordinate multibody. It is how a physics policy's body
//! runs: [`ArticulationDesc`] follows MuJoCo's conventions (Y up, a body's
//! hinges applied in order about their anchors, `armature` per hinge, servos
//! `kp·(target − q) − kd·q̇` clamped to `force`), and the readouts are the
//! ones a MuJoCo free joint gives: the root origin's velocity in the world
//! and its angular velocity in its own frame.
//!
//! The ground is a plane through the origin facing against gravity. Only
//! it touches the links: links never collide with each other.

use crate::dim3::{pose, unv, v};
use og_core::glam::{Quat, Vec3};
use rapier3d::prelude as rp;
use serde::Deserialize;

/// A body to articulate, its initial state included.
#[derive(Clone, Debug, Deserialize)]
pub struct ArticulationDesc {
    /// The physics step, s: the rate the body was trained at.
    pub timestep: f32,
    /// m/s².
    pub gravity: [f32; 3],
    /// Parents before children; the first is the free root.
    pub bodies: Vec<LinkDesc>,
    /// In the order MuJoCo numbers them; a link's hinges apply in order.
    pub hinges: Vec<HingeDesc>,
    /// The servos, in the order a policy's actions come.
    pub actuators: Vec<ActuatorDesc>,
    /// The root's position, its rotation `w, x, y, z`, then each hinge's angle.
    pub qpos: Vec<f32>,
    /// The root's linear velocity (world), its angular velocity (its own
    /// frame), then each hinge's velocity.
    pub qvel: Vec<f32>,
}

/// One rigid link.
#[derive(Clone, Debug, Deserialize)]
pub struct LinkDesc {
    /// Its parent's index, -1 for the root.
    pub parent: i32,
    /// Its frame in its parent's frame, hinges at rest; `rot` is `x, y, z, w`.
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    /// kg.
    pub mass: f32,
    /// The principal moments of inertia, kg·m², about `com` in `inertia_rot`.
    pub inertia: [f32; 3],
    pub com: [f32; 3],
    pub inertia_rot: [f32; 4],
    pub geoms: Vec<GeomDesc>,
}

/// A collision shape of a link, in its frame.
#[derive(Clone, Debug, Deserialize)]
pub struct GeomDesc {
    pub kind: GeomKind,
    /// MuJoCo's sizes: a box's half extents; a capsule's radius and half
    /// length along its Z; a sphere's radius.
    pub size: [f32; 3],
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub friction: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GeomKind {
    Box,
    Capsule,
    Sphere,
}

/// A hinge between a link and its parent.
#[derive(Clone, Debug, Deserialize)]
pub struct HingeDesc {
    /// The link it moves.
    pub body: usize,
    /// In the link's frame.
    pub axis: [f32; 3],
    pub pos: [f32; 3],
    /// rad.
    pub range: Option<[f32; 2]>,
    /// The reflected rotor inertia, kg·m².
    pub armature: f32,
    /// N·m·s/rad.
    pub damping: f32,
}

/// A position servo on a hinge.
#[derive(Clone, Debug, Deserialize)]
pub struct ActuatorDesc {
    pub hinge: usize,
    /// N·m/rad.
    pub kp: f32,
    /// N·m·s/rad.
    pub kd: f32,
    /// The largest torque, N·m; 0 for none.
    pub force: f32,
}

/// An articulated body standing on its ground plane.
pub struct Articulation {
    world: rp::PhysicsWorld,
    /// Against gravity.
    up: Vec3,
    root: rp::RigidBodyHandle,
    /// Each hinge's joint.
    hinges: Vec<rp::MultibodyJointHandle>,
    /// Each link's rapier body.
    links: Vec<rp::RigidBodyHandle>,
    actuators: Vec<ActuatorDesc>,
}

fn quat(q: [f32; 4]) -> Quat {
    Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize()
}

const GROUND: rp::Group = rp::Group::GROUP_1;
const LINKS: rp::Group = rp::Group::GROUP_2;

impl Articulation {
    /// Builds the body in its initial state, stepping `desc.timestep` s at a time.
    pub fn new(desc: &ArticulationDesc) -> Result<Articulation, String> {
        let hinges_of = |b: usize| {
            desc.hinges
                .iter()
                .enumerate()
                .filter(move |(_, h)| h.body == b)
        };
        let n_hinges = desc.hinges.len();
        if desc.bodies.first().is_none_or(|b| b.parent >= 0) {
            return Err("the first body is the root, with parent -1".into());
        }
        if desc.qpos.len() != 7 + n_hinges || desc.qvel.len() != 6 + n_hinges {
            return Err(format!(
                "qpos has 7 + hinges ({}) numbers and qvel 6 + hinges",
                7 + n_hinges
            ));
        }
        if let Some(a) = desc.actuators.iter().find(|a| a.hinge >= n_hinges) {
            return Err(format!(
                "an actuator drives hinge {}, of {n_hinges}",
                a.hinge
            ));
        }
        let gravity = Vec3::from(desc.gravity);
        let up = -gravity.normalize_or_zero();
        if up == Vec3::ZERO || desc.timestep.is_nan() || desc.timestep <= 0.0 {
            return Err("gravity is zero or the timestep is not positive".into());
        }
        let mut world = rp::PhysicsWorld::new();
        world.gravity = v(gravity);
        world.integration_parameters.dt = desc.timestep;

        let ground = world.insert_body(rp::RigidBodyBuilder::fixed());
        world.insert_collider(
            rp::ColliderBuilder::new(rp::SharedShape::halfspace(v(up)))
                .friction(1.0)
                .friction_combine_rule(rp::CoefficientCombineRule::Max)
                .collision_groups(rp::InteractionGroups::new(
                    GROUND,
                    LINKS,
                    rp::InteractionTestMode::And,
                )),
            Some(ground),
        );

        // MuJoCo's free root: position, then rotation w, x, y, z.
        let q = &desc.qpos;
        let root_pose = pose(
            Vec3::new(q[0], q[1], q[2]),
            Quat::from_xyzw(q[4], q[5], q[6], q[3]),
        );
        // The last rapier body of each link: the one its children hang from.
        let mut ends: Vec<rp::RigidBodyHandle> = Vec::with_capacity(desc.bodies.len());
        let mut hinge_joints = vec![None; n_hinges];
        let mut root = None;
        for (b, link) in desc.bodies.iter().enumerate() {
            let mprops = rp::MassProperties::with_principal_inertia_frame(
                v(Vec3::from(link.com)),
                link.mass,
                v(Vec3::from(link.inertia)),
                pose(Vec3::ZERO, quat(link.inertia_rot)).rotation,
            );
            let body = |world: &mut rp::PhysicsWorld, mprops| {
                world.insert_body(
                    rp::RigidBodyBuilder::dynamic()
                        .pose(root_pose)
                        .can_sleep(false)
                        .additional_mass_properties(mprops),
                )
            };
            let handle = if link.parent < 0 {
                if b != 0 {
                    return Err(format!("body {b} is a second root"));
                }
                let h = body(&mut world, mprops);
                root = Some(h);
                h
            } else {
                let parent = link.parent as usize;
                let Some(&parent_end) = ends.get(parent) else {
                    return Err(format!(
                        "body {b}'s parent {parent} does not come before it"
                    ));
                };
                let at_rest = pose(Vec3::from(link.pos), quat(link.rot));
                let mine: Vec<(usize, &HingeDesc)> = hinges_of(b).collect();
                // A link with n hinges is n−1 weightless links then itself,
                // each turning about one hinge, as MuJoCo composes them.
                let mut prev = parent_end;
                let mut first = true;
                let last = mine.len().saturating_sub(1);
                let mut handle = None;
                if mine.is_empty() {
                    let h = body(&mut world, mprops);
                    let joint = rp::GenericJointBuilder::new(rp::JointAxesMask::LOCKED_FIXED_AXES)
                        .local_frame1(at_rest)
                        .contacts_enabled(false);
                    world
                        .insert_multibody_joint(prev, h, joint)
                        .ok_or_else(|| format!("body {b} closes a loop"))?;
                    handle = Some(h);
                }
                for (k, &(i, hinge)) in mine.iter().enumerate() {
                    let h = if k == last {
                        body(&mut world, mprops)
                    } else {
                        body(
                            &mut world,
                            rp::MassProperties::with_principal_inertia_frame(
                                v(Vec3::ZERO),
                                1e-6,
                                v(Vec3::splat(1e-9)),
                                rp::Rotation::IDENTITY,
                            ),
                        )
                    };
                    let axis = Vec3::from(hinge.axis).normalize();
                    let frame = pose(
                        Vec3::from(hinge.pos),
                        og_core::math::quat_from_rotation_arc(Vec3::X, axis),
                    );
                    let frame1 = if first { at_rest * frame } else { frame };
                    first = false;
                    let mut joint =
                        rp::GenericJointBuilder::new(rp::JointAxesMask::LOCKED_REVOLUTE_AXES)
                            .local_frame1(frame1)
                            .local_frame2(frame)
                            .contacts_enabled(false);
                    if let Some([lo, hi]) = hinge.range {
                        joint = joint.limits(rp::JointAxis::AngX, [lo, hi]);
                    }
                    let jh = world
                        .insert_multibody_joint(prev, h, joint)
                        .ok_or_else(|| format!("body {b} closes a loop"))?;
                    hinge_joints[i] = Some(jh);
                    prev = h;
                    handle = Some(h);
                }
                handle.expect("a link has a body")
            };
            for g in &link.geoms {
                let shape = match g.kind {
                    GeomKind::Box => rp::ColliderBuilder::cuboid(g.size[0], g.size[1], g.size[2]),
                    GeomKind::Capsule => rp::ColliderBuilder::capsule_z(g.size[1], g.size[0]),
                    GeomKind::Sphere => rp::ColliderBuilder::ball(g.size[0]),
                };
                world.insert_collider(
                    shape
                        .position(pose(Vec3::from(g.pos), quat(g.rot)))
                        .density(0.0)
                        .friction(g.friction)
                        .friction_combine_rule(rp::CoefficientCombineRule::Max)
                        .collision_groups(rp::InteractionGroups::new(
                            LINKS,
                            GROUND,
                            rp::InteractionTestMode::And,
                        )),
                    Some(handle),
                );
            }
            ends.push(handle);
        }
        let root = root.expect("checked above");
        let hinges: Vec<rp::MultibodyJointHandle> = hinge_joints
            .into_iter()
            .enumerate()
            .map(|(i, h)| h.ok_or_else(|| format!("hinge {i} names a body that is not there")))
            .collect::<Result<_, _>>()?;

        let mut a = Articulation {
            world,
            up,
            root,
            hinges,
            links: ends,
            actuators: desc.actuators.clone(),
        };
        a.set_state(desc, root_pose)?;
        Ok(a)
    }

    fn set_state(&mut self, desc: &ArticulationDesc, root_pose: rp::Pose) -> Result<(), String> {
        let w = &mut self.world;
        let &rp::MultibodyLinkId { multibody, .. } = w
            .multibody_joints
            .rigid_body_link(self.root)
            .ok_or("the root has no joints")?;
        let mb = w
            .multibody_joints
            .get_multibody_mut(multibody)
            .expect("its multibody");
        // The free root's coordinates: a translation, then a rotation.
        let turn = root_pose.rotation.to_scaled_axis();
        let at = root_pose.translation;
        mb.root_mut()
            .joint
            .apply_displacement(&[at.x, at.y, at.z, turn.x, turn.y, turn.z]);
        // MuJoCo's damping and armature, with no default damping of rapier's own.
        mb.damping_mut().fill(0.0);
        mb.armature_mut().fill(0.0);
        let root_vel = &desc.qvel[..6];
        for (i, &jh) in self.hinges.iter().enumerate() {
            let link = w.multibody_joints.get(jh).expect("a hinge").1;
            let mb = w
                .multibody_joints
                .get_multibody_mut(multibody)
                .expect("its multibody");
            let dof = mb.link(link).expect("its link").assembly_id();
            mb.damping_mut()[dof] = desc.hinges[i].damping;
            mb.armature_mut()[dof] = desc.hinges[i].armature;
            mb.link_mut(link)
                .expect("its link")
                .joint
                .apply_displacement(&[desc.qpos[7 + i]]);
            mb.generalized_velocity_mut()[dof] = desc.qvel[6 + i];
        }
        let mb = w
            .multibody_joints
            .get_multibody_mut(multibody)
            .expect("its multibody");
        // The free root's velocity: its origin's, and its angular velocity,
        // both in the world (MuJoCo gives the angular one in the body's frame).
        let r = root_pose.rotation;
        let turn =
            Quat::from_xyzw(r.x, r.y, r.z, r.w) * Vec3::new(root_vel[3], root_vel[4], root_vel[5]);
        let mut gv = mb.generalized_velocity_mut();
        for (i, x) in [
            root_vel[0],
            root_vel[1],
            root_vel[2],
            turn.x,
            turn.y,
            turn.z,
        ]
        .into_iter()
        .enumerate()
        {
            gv[i] = x;
        }
        mb.forward_kinematics(&w.bodies, false);
        mb.update_rigid_bodies(&mut w.bodies, true);
        Ok(())
    }

    /// Aims each actuator at its target angle, rad, in actuator order.
    pub fn set_targets(&mut self, targets: &[f32]) {
        assert_eq!(
            targets.len(),
            self.actuators.len(),
            "one target per actuator"
        );
        for (a, &t) in self.actuators.iter().zip(targets) {
            let (mb, link) = self
                .world
                .multibody_joints
                .get_mut(self.hinges[a.hinge])
                .expect("a hinge");
            let data = &mut mb.link_mut(link).expect("its link").joint.data;
            data.set_motor_model(rp::JointAxis::AngX, rp::MotorModel::ForceBased)
                .set_motor_position(rp::JointAxis::AngX, t, a.kp, a.kd);
            if a.force > 0.0 {
                data.set_motor_max_force(rp::JointAxis::AngX, a.force);
            }
        }
    }

    /// Up: against gravity, a unit vector.
    pub fn up(&self) -> Vec3 {
        self.up
    }

    /// The physics step, s.
    pub fn timestep(&self) -> f32 {
        self.world.integration_parameters.dt
    }

    /// Advances one step.
    pub fn step(&mut self) {
        self.world.step();
    }

    /// The root's frame: its origin and rotation.
    pub fn root(&self) -> (Vec3, Quat) {
        let p = self.world.bodies[self.root].position();
        let r = p.rotation;
        (unv(p.translation), Quat::from_xyzw(r.x, r.y, r.z, r.w))
    }

    /// The root origin's velocity in the world, m/s, and its angular
    /// velocity in its own frame, rad/s (a MuJoCo free joint's `qvel[0..6]`).
    pub fn root_velocity(&self) -> (Vec3, Vec3) {
        let rb = &self.world.bodies[self.root];
        let (origin, rot) = self.root();
        let w = unv(rb.angvel());
        let lin = unv(rb.linvel()) + w.cross(origin - unv(rb.center_of_mass()));
        (lin, rot.inverse() * w)
    }

    /// Each actuated hinge's angle, rad, and velocity, rad/s, in actuator order.
    pub fn actuated(&self, angles: &mut Vec<f32>, velocities: &mut Vec<f32>) {
        angles.clear();
        velocities.clear();
        for a in &self.actuators {
            let (mb, link) = self
                .world
                .multibody_joints
                .get(self.hinges[a.hinge])
                .expect("a hinge");
            let link = mb.link(link).expect("its link");
            angles.push(link.joint().coords()[3]);
            velocities.push(mb.joint_velocity(link)[0]);
        }
    }

    /// Each link's frame in the world, in [`ArticulationDesc::bodies`] order.
    pub fn links(&self) -> impl Iterator<Item = (Vec3, Quat)> + '_ {
        self.links.iter().map(|&h| {
            let p = self.world.bodies[h].position();
            let r = p.rotation;
            (unv(p.translation), Quat::from_xyzw(r.x, r.y, r.z, r.w))
        })
    }

    /// The actuators.
    pub fn actuators(&self) -> usize {
        self.actuators.len()
    }
}
