//! An articulated body on its own: a tree of rigid links joined by hinges,
//! a free root, position servos on chosen hinges and a ground plane, stepped
//! as a reduced-coordinate multibody. It is how a physics policy's body
//! runs: [`ArticulationDesc`] follows MuJoCo's conventions (Y up, a body's
//! hinges applied in order about their anchors, `armature` per hinge, servos
//! `kp·(target − q) − kd·q̇` clamped to `force`), and the readouts are the
//! ones a MuJoCo free joint gives: the root origin's velocity in the world
//! and its angular velocity in its own frame.
//!
//! The ground is a plane through the origin facing against gravity and
//! touches every link. Links touch each other as MuJoCo filters them: by
//! their shapes' `contype`/`conaffinity`, never a link and its parent, never
//! an excluded pair.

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
    /// Pairs of links whose shapes never touch each other (MuJoCo's
    /// `<exclude>`), besides a link and its parent, which never do.
    #[serde(default)]
    pub exclude: Vec<[usize; 2]>,
}

/// One rigid link.
#[derive(Clone, Debug, Deserialize)]
pub struct LinkDesc {
    #[serde(default)]
    pub name: String,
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
    /// MuJoCo's contact bits: two links' shapes touch when either one's
    /// `contype` shares a bit with the other's `conaffinity`. The ground
    /// touches every shape.
    #[serde(default)]
    pub contype: u32,
    #[serde(default)]
    pub conaffinity: u32,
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
    /// The root's centre of mass in its frame: where its rapier body's
    /// frame is (rapier's free root turns about its body's origin but
    /// treats that origin as the centre of mass).
    root_com: Vec3,
    multibody: rp::MultibodyIndex,
    hinges: Vec<Hinge>,
    /// Each link's rapier body.
    links: Vec<rp::RigidBodyHandle>,
    /// Each link's shapes' centres in its rapier body's frame.
    geoms: Vec<Vec<Vec3>>,
    actuators: Vec<ActuatorDesc>,
    /// Each actuator's target, rad; empty before [`Articulation::set_targets`].
    targets: Vec<f32>,
    contacts: SelfContacts,
}

/// Which of the links' shapes touch each other. A link shape's collider
/// carries its index in `user_data`; the ground's is `GROUND_SHAPE`.
#[derive(Clone, Debug, Default)]
struct SelfContacts {
    shapes: usize,
    /// Each shape's link.
    links: Vec<usize>,
    /// `shapes × shapes`.
    touch: Vec<bool>,
}

const GROUND_SHAPE: u128 = u128::MAX;

impl rp::PhysicsHooks for SelfContacts {
    fn filter_contact_pair(&self, c: &rp::PairFilterContext) -> Option<rp::SolverFlags> {
        let (a, b) = (
            c.colliders[c.collider1].user_data,
            c.colliders[c.collider2].user_data,
        );
        let touch = a == GROUND_SHAPE
            || b == GROUND_SHAPE
            || self.touch[a as usize * self.shapes + b as usize];
        touch.then_some(rp::SolverFlags::COMPUTE_RIGID_IMPULSES)
    }
}

/// A hinge, and where its servo's torque acts.
#[derive(Clone, Copy, Debug)]
struct Hinge {
    /// Its link in the multibody and its generalized coordinate.
    link: usize,
    dof: usize,
    /// The rapier body it turns, the one it turns against, and its axis
    /// in the first's frame.
    body: rp::RigidBodyHandle,
    parent: rp::RigidBodyHandle,
    axis: Vec3,
    /// Its own damping, N·m·s/rad.
    damping: f32,
    /// rad.
    range: Option<[f32; 2]>,
}

/// Which pairs of the links' shapes touch, numbered in link then shape order.
fn self_contacts(desc: &ArticulationDesc) -> Result<SelfContacts, String> {
    let n = desc.bodies.len();
    let mut apart = vec![false; n * n];
    for (b, link) in desc.bodies.iter().enumerate() {
        apart[b * n + b] = true;
        if let Ok(p) = usize::try_from(link.parent) {
            apart[b * n + p] = true;
            apart[p * n + b] = true;
        }
    }
    for &[a, b] in &desc.exclude {
        if a >= n || b >= n {
            return Err(format!("an excluded pair names link {}, of {n}", a.max(b)));
        }
        apart[a * n + b] = true;
        apart[b * n + a] = true;
    }
    let shapes: Vec<(usize, &GeomDesc)> = desc
        .bodies
        .iter()
        .enumerate()
        .flat_map(|(b, link)| link.geoms.iter().map(move |g| (b, g)))
        .collect();
    let apart = &apart;
    let touch = shapes
        .iter()
        .flat_map(|&(a, ga)| {
            shapes.iter().map(move |&(b, gb)| {
                !apart[a * n + b]
                    && (ga.contype & gb.conaffinity) | (gb.contype & ga.conaffinity) != 0
            })
        })
        .collect();
    Ok(SelfContacts {
        shapes: shapes.len(),
        links: shapes.iter().map(|&(b, _)| b).collect(),
        touch,
    })
}

fn quat(q: [f32; 4]) -> Quat {
    Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize()
}

const GROUND: rp::Group = rp::Group::GROUP_1;

/// A link's collision group: its own bit after the ground's (shared past
/// 31 links, where the contact hook alone tells them apart), so that the
/// broad phase never pairs shapes that cannot touch.
fn link_group(link: usize) -> rp::Group {
    rp::Group::from_bits_retain(1 << (1 + link % 31))
}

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
        // One implicit step per physics step, as MuJoCo takes: each of
        // rapier's substeps rebuilds the multibody's dense mass matrix, the
        // step's main cost.
        world.integration_parameters.num_solver_iterations = 1;
        // Contacts critically damped, as MuJoCo's (`solref` damping ratio
        // 1), and stiff enough to hold links apart as its contacts do.
        let contacts_softness = rp::SpringCoefficients::new(60.0, 1.0);
        world.integration_parameters.contact_softness = contacts_softness;
        world.integration_parameters.static_contact_softness = contacts_softness;

        let ground = world.insert_body(rp::RigidBodyBuilder::fixed());
        world.insert_collider(
            rp::ColliderBuilder::new(rp::SharedShape::halfspace(v(up)))
                .user_data(GROUND_SHAPE)
                .friction(1.0)
                .friction_combine_rule(rp::CoefficientCombineRule::Max)
                .collision_groups(rp::InteractionGroups::new(
                    GROUND,
                    !GROUND,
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
        // The root's rapier body has its frame at the root's centre of mass.
        let root_com = Vec3::from(desc.bodies[0].com);
        let from_com = pose(-root_com, Quat::IDENTITY);
        let root_pose = root_pose * pose(root_com, Quat::IDENTITY);
        let contacts = self_contacts(desc)?;
        // The last rapier body of each link: the one its children hang from.
        let mut ends: Vec<rp::RigidBodyHandle> = Vec::with_capacity(desc.bodies.len());
        let mut hinge_joints = vec![None; n_hinges];
        let mut shapes = 0;
        let mut geoms = Vec::with_capacity(desc.bodies.len());
        let mut root = None;
        for (b, link) in desc.bodies.iter().enumerate() {
            let (com, origin) = if b == 0 {
                (Vec3::ZERO, from_com)
            } else {
                (Vec3::from(link.com), rp::Pose::IDENTITY)
            };
            let mprops = rp::MassProperties::with_principal_inertia_frame(
                v(com),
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
                let at_rest = if parent == 0 {
                    from_com
                } else {
                    rp::Pose::IDENTITY
                } * pose(Vec3::from(link.pos), quat(link.rot));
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
                    let joint =
                        rp::GenericJointBuilder::new(rp::JointAxesMask::LOCKED_REVOLUTE_AXES)
                            .local_frame1(frame1)
                            .local_frame2(frame)
                            .contacts_enabled(false);
                    let jh = world
                        .insert_multibody_joint(prev, h, joint)
                        .ok_or_else(|| format!("body {b} closes a loop"))?;
                    hinge_joints[i] = Some((jh, h, prev, axis));
                    prev = h;
                    handle = Some(h);
                }
                handle.expect("a link has a body")
            };
            for g in &link.geoms {
                let shape_id = shapes;
                shapes += 1;
                let mut filter = GROUND;
                for other in 0..contacts.shapes {
                    if contacts.touch[shape_id * contacts.shapes + other] {
                        filter |= link_group(contacts.links[other]);
                    }
                }
                let touches = filter != GROUND;
                let shape = match g.kind {
                    GeomKind::Box => rp::ColliderBuilder::cuboid(g.size[0], g.size[1], g.size[2]),
                    GeomKind::Capsule => rp::ColliderBuilder::capsule_z(g.size[1], g.size[0]),
                    GeomKind::Sphere => rp::ColliderBuilder::ball(g.size[0]),
                };
                world.insert_collider(
                    shape
                        .position(origin * pose(Vec3::from(g.pos), quat(g.rot)))
                        .density(0.0)
                        .friction(g.friction)
                        .friction_combine_rule(rp::CoefficientCombineRule::Max)
                        .user_data(shape_id as u128)
                        .active_hooks(if touches {
                            rp::ActiveHooks::FILTER_CONTACT_PAIRS
                        } else {
                            rp::ActiveHooks::empty()
                        })
                        .collision_groups(rp::InteractionGroups::new(
                            link_group(b),
                            filter,
                            rp::InteractionTestMode::And,
                        )),
                    Some(handle),
                );
            }
            geoms.push(
                link.geoms
                    .iter()
                    .map(|g| unv((origin * pose(Vec3::from(g.pos), Quat::IDENTITY)).translation))
                    .collect(),
            );
            ends.push(handle);
        }
        let root = root.expect("checked above");
        let &rp::MultibodyLinkId { multibody, .. } = world
            .multibody_joints
            .rigid_body_link(root)
            .ok_or("the root has no joints")?;
        let hinges: Vec<Hinge> = hinge_joints
            .into_iter()
            .enumerate()
            .map(|(i, h)| {
                let (joint, body, parent, axis) =
                    h.ok_or_else(|| format!("hinge {i} names a body that is not there"))?;
                let (mb, link) = world.multibody_joints.get(joint).expect("a hinge");
                Ok(Hinge {
                    link,
                    dof: mb.link(link).expect("its link").assembly_id(),
                    body,
                    parent,
                    axis,
                    damping: desc.hinges[i].damping,
                    range: desc.hinges[i].range,
                })
            })
            .collect::<Result<_, String>>()?;
        if contacts.touch.contains(&true) {
            world
                .multibody_joints
                .get_multibody_mut(multibody)
                .expect("its multibody")
                .set_self_contacts_enabled(true);
        }

        let mut a = Articulation {
            world,
            up,
            root,
            root_com,
            multibody,
            hinges,
            links: ends,
            geoms,
            actuators: desc.actuators.clone(),
            targets: Vec::new(),
            contacts,
        };
        a.set_state(desc, root_pose)?;
        Ok(a)
    }

    fn set_state(&mut self, desc: &ArticulationDesc, root_pose: rp::Pose) -> Result<(), String> {
        let w = &mut self.world;
        // The links' mass properties now rather than at the first step.
        let colliders = &w.colliders;
        for (_, rb) in w.bodies.iter_mut() {
            rb.recompute_mass_properties_from_colliders(colliders);
        }
        let mb = w
            .multibody_joints
            .get_multibody_mut(self.multibody)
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
        for (i, h) in self.hinges.iter().enumerate() {
            mb.damping_mut()[h.dof] = h.damping;
            mb.armature_mut()[h.dof] = desc.hinges[i].armature;
            mb.link_mut(h.link)
                .expect("its link")
                .joint
                .apply_displacement(&[desc.qpos[7 + i]]);
            mb.generalized_velocity_mut()[h.dof] = desc.qvel[6 + i];
        }
        // The free root's velocity: its centre of mass's, and its angular
        // velocity, both in the world (MuJoCo gives its origin's, and the
        // angular one in the body's frame).
        let root_vel = &desc.qvel[..6];
        let r = root_pose.rotation;
        let rot = Quat::from_xyzw(r.x, r.y, r.z, r.w);
        let turn = rot * Vec3::new(root_vel[3], root_vel[4], root_vel[5]);
        let lin =
            Vec3::new(root_vel[0], root_vel[1], root_vel[2]) + turn.cross(rot * self.root_com);
        let mut gv = mb.generalized_velocity_mut();
        for (i, x) in lin
            .to_array()
            .into_iter()
            .chain(turn.to_array())
            .enumerate()
        {
            gv[i] = x;
        }
        mb.forward_kinematics(&w.bodies, false);
        mb.update_rigid_bodies(&mut w.bodies, true);
        // Each link's velocity, which rapier otherwise derives only once stepping.
        let gv = mb.generalized_velocity().into_owned();
        for (i, link) in mb.links().enumerate() {
            let vel = mb.body_jacobian(i) * &gv;
            let rb = &mut w.bodies[link.rigid_body_handle()];
            rb.set_linvel(rp::Vector::new(vel[0], vel[1], vel[2]), false);
            rb.set_angvel(rp::Vector::new(vel[3], vel[4], vel[5]), false);
        }
        Ok(())
    }

    /// Aims each actuator at its target angle, rad, in actuator order.
    pub fn set_targets(&mut self, targets: &[f32]) {
        assert_eq!(
            targets.len(),
            self.actuators.len(),
            "one target per actuator"
        );
        self.targets.clear();
        self.targets.extend_from_slice(targets);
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
        self.limit();
        self.drive();
        self.world.step_with_events(&self.contacts, &());
    }

    /// Turns each hinge's limit on only while the hinge is past it: rapier
    /// pushes back only then, as MuJoCo does, but builds every limit's
    /// constraint whether or not it can push.
    fn limit(&mut self) {
        let mb = self
            .world
            .multibody_joints
            .get_multibody_mut(self.multibody)
            .expect("its multibody");
        for h in &self.hinges {
            let Some([lo, hi]) = h.range else { continue };
            let joint = &mut mb.link_mut(h.link).expect("its link").joint;
            let q = joint.coords()[3];
            if q < lo || q > hi {
                joint.data.set_limits(rp::JointAxis::AngX, [lo, hi]);
            } else {
                joint.data.limit_axes.remove(rp::JointAxesMask::ANG_X);
            }
        }
    }

    /// Each servo's torque for this step, as MuJoCo's implicit-in-velocity
    /// integrator applies it: `kp·(target − q) − kd·q̇` clamped to `force`,
    /// its `kd` part made implicit (rapier's joint damping) unless clamped.
    fn drive(&mut self) {
        if self.targets.is_empty() {
            return;
        }
        let w = &mut self.world;
        let mb = w
            .multibody_joints
            .get_multibody_mut(self.multibody)
            .expect("its multibody");
        for h in &self.hinges {
            w.bodies[h.body].reset_torques(false);
            w.bodies[h.parent].reset_torques(false);
        }
        for (a, &target) in self.actuators.iter().zip(&self.targets) {
            let h = &self.hinges[a.hinge];
            let q = mb.link(h.link).expect("its link").joint().coords()[3];
            let qd = mb.generalized_velocity()[h.dof];
            let spring = a.kp * (target - q);
            let force = spring - a.kd * qd;
            let (torque, damping) = if a.force > 0.0 && force.abs() > a.force {
                (force.clamp(-a.force, a.force), h.damping)
            } else {
                (spring, h.damping + a.kd)
            };
            mb.damping_mut()[h.dof] = damping;
            let r = w.bodies[h.body].position().rotation;
            let axis = Quat::from_xyzw(r.x, r.y, r.z, r.w) * h.axis * torque;
            w.bodies[h.body].add_torque(v(axis), false);
            w.bodies[h.parent].add_torque(v(-axis), false);
        }
    }

    /// The root's frame: its origin and rotation.
    pub fn root(&self) -> (Vec3, Quat) {
        self.frame(self.root)
    }

    /// A link's frame, the root's at its origin rather than its centre of mass.
    fn frame(&self, h: rp::RigidBodyHandle) -> (Vec3, Quat) {
        let p = self.world.bodies[h].position();
        let r = p.rotation;
        let rot = Quat::from_xyzw(r.x, r.y, r.z, r.w);
        let at = unv(p.translation);
        if h == self.root {
            (at - rot * self.root_com, rot)
        } else {
            (at, rot)
        }
    }

    /// The root origin's velocity in the world, m/s, and its angular
    /// velocity in its own frame, rad/s (a MuJoCo free joint's `qvel[0..6]`).
    pub fn root_velocity(&self) -> (Vec3, Vec3) {
        let mb = self
            .world
            .multibody_joints
            .get_multibody(self.multibody)
            .expect("its multibody");
        let gv = mb.generalized_velocity();
        let (_, rot) = self.root();
        let com = Vec3::new(gv[0], gv[1], gv[2]);
        let w = Vec3::new(gv[3], gv[4], gv[5]);
        (com - w.cross(rot * self.root_com), rot.inverse() * w)
    }

    /// Each actuated hinge's angle, rad, and velocity, rad/s, in actuator order.
    pub fn actuated(&self, angles: &mut Vec<f32>, velocities: &mut Vec<f32>) {
        angles.clear();
        velocities.clear();
        let mb = self
            .world
            .multibody_joints
            .get_multibody(self.multibody)
            .expect("its multibody");
        let gv = mb.generalized_velocity();
        for a in &self.actuators {
            let h = &self.hinges[a.hinge];
            angles.push(mb.link(h.link).expect("its link").joint().coords()[3]);
            velocities.push(gv[h.dof]);
        }
    }

    /// Each link's frame in the world, in [`ArticulationDesc::bodies`] order.
    pub fn links(&self) -> impl Iterator<Item = (Vec3, Quat)> + '_ {
        self.links.iter().map(|&h| self.frame(h))
    }

    /// The actuators.
    pub fn actuators(&self) -> usize {
        self.actuators.len()
    }

    /// The whole body's centre of mass in the world, m, and its velocity, m/s.
    pub fn com(&self) -> (Vec3, Vec3) {
        let mb = self
            .world
            .multibody_joints
            .get_multibody(self.multibody)
            .expect("its multibody");
        let gv = mb.generalized_velocity();
        let (mut mass, mut at, mut vel) = (0.0, Vec3::ZERO, Vec3::ZERO);
        for (i, link) in mb.links().enumerate() {
            let rb = &self.world.bodies[link.rigid_body_handle()];
            let m = rb.mass();
            // The link's centre of mass moves as its body Jacobian says.
            let v = mb.body_jacobian(i).fixed_rows::<3>(0) * gv;
            mass += m;
            at += m * unv(rb.position().transform_point(rb.local_center_of_mass()));
            vel += m * Vec3::new(v[0], v[1], v[2]);
        }
        (at / mass, vel / mass)
    }

    /// A hinge's axis in the world now, a unit vector, in
    /// [`ArticulationDesc::hinges`] order.
    pub fn hinge_axis(&self, hinge: usize) -> Vec3 {
        let h = &self.hinges[hinge];
        let r = self.world.bodies[h.body].position().rotation;
        (Quat::from_xyzw(r.x, r.y, r.z, r.w) * h.axis).normalize()
    }

    /// A link's shape's centre in the world now, `link` in
    /// [`ArticulationDesc::bodies`] order and `geom` in its `geoms` order.
    pub fn geom_centre(&self, link: usize, geom: usize) -> Vec3 {
        let p = self.world.bodies[self.links[link]].position();
        unv(p.transform_point(v(self.geoms[link][geom])))
    }
}

impl Clone for Articulation {
    /// The same body in the same state, stepping on alike (rapier's world
    /// is not `Clone`; its serialized form is exact, as a save's is).
    fn clone(&self) -> Self {
        let bytes = bincode::serialize(&self.world).expect("a rapier world serializes");
        Articulation {
            world: bincode::deserialize(&bytes).expect("a rapier world deserializes"),
            up: self.up,
            root: self.root,
            root_com: self.root_com,
            multibody: self.multibody,
            hinges: self.hinges.clone(),
            links: self.links.clone(),
            geoms: self.geoms.clone(),
            actuators: self.actuators.clone(),
            targets: self.targets.clone(),
            contacts: self.contacts.clone(),
        }
    }
}
