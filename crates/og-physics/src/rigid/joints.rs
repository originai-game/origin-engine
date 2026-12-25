//! og.Joint: built, synced, broken and read back around the rigid-body step.

use super::*;

/// A joint handle, either an impulse joint or a reduced-coordinate multibody articulation.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum TrackedHandle {
    Impulse(rp::ImpulseJointHandle),
    Multibody(rp::MultibodyJointHandle),
}

/// A joint as the last tick built it.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct TrackedJoint {
    handle: TrackedHandle,
    joint: Joint,
    first: rp::RigidBodyHandle,
    second: rp::RigidBodyHandle,
}

impl TrackedJoint {
    pub(crate) fn kind(&self) -> u32 {
        self.joint.kind
    }

    pub(crate) fn other_entity(&self) -> u64 {
        self.joint.other
    }
}

/// Moves the joints anchored to the world (no `other`) by `s.d`: the
/// ground body's frame of each, and the og.Joint it was built from (whose
/// `otherAnchor` the shift moves the same way).
pub(crate) fn shift_joints(sim: &mut Sim, s: &og_ecs::Shift) {
    let Some(ground) = sim.ground else {
        return;
    };
    for (_, t) in sim.joints.iter_mut() {
        if t.second != ground {
            continue;
        }
        t.joint.other_anchor = s.moved(t.joint.other_anchor);
        match t.handle {
            TrackedHandle::Impulse(h) => {
                if let Some(j) = sim.world.impulse_joints.get_mut(h, false) {
                    let a = j.data.local_anchor1();
                    j.data.set_local_anchor1(v(s.moved(unv(a))));
                }
            }
            TrackedHandle::Multibody(h) => {
                if let Some((mb, link_id)) = sim.world.multibody_joints.get_mut(h)
                    && let Some(link) = mb.link_mut(link_id)
                {
                    let a = link.joint.data.local_anchor1();
                    link.joint.data.set_local_anchor1(v(s.moved(unv(a))));
                }
            }
        }
    }
}

/// The world anchor joints without `other` attach to: a fixed body at the
/// origin, made the first time one needs it.
pub(crate) fn ground(sim: &mut Sim) -> rp::RigidBodyHandle {
    if let Some(h) = sim.ground {
        return h;
    }
    let h = sim
        .world
        .bodies
        .insert(rp::RigidBodyBuilder::fixed().user_data(0).can_sleep(false));
    sim.ground = Some(h);
    h
}

/// The joint's structural part (what rebuilds it): only topology, kind,
/// anchors and axis. Motors, limits, collide, spring/rope parameters and
/// break thresholds are patched in place without losing the hinge's zero
/// angle or solver warm starts.
fn structure(j: &Joint) -> Joint {
    Joint {
        limits: false,
        min: 0.0,
        max: 0.0,
        motor: 0,
        motor_target: 0.0,
        motor_stiffness: 0.0,
        motor_damping: 0.0,
        motor_max_force: 0.0,
        motor_model: 0,
        rest_length: 0.0,
        stiffness: 0.0,
        damping: 0.0,
        length: 0.0,
        collide: false,
        value: 0.0,
        break_force: 0.0,
        break_torque: 0.0,
        follow: 0,
        ratio: 0.0,
        ..*j
    }
}

/// The joint's physical solver parameters (changes here wake the joined
/// bodies; changes only to `break_force`, `break_torque` or `value` do not).
fn physical(j: &Joint) -> Joint {
    Joint {
        value: 0.0,
        break_force: 0.0,
        break_torque: 0.0,
        ..*j
    }
}

fn check_finite(j: &Joint) -> Result<()> {
    let ok = j.anchor.is_finite()
        && j.other_anchor.is_finite()
        && j.axis.is_finite()
        && j.min.is_finite()
        && j.max.is_finite()
        && j.motor_target.is_finite()
        && j.motor_stiffness.is_finite()
        && j.motor_damping.is_finite()
        && j.motor_max_force.is_finite()
        && j.rest_length.is_finite()
        && j.stiffness.is_finite()
        && j.damping.is_finite()
        && j.length.is_finite()
        && j.break_force.is_finite()
        && j.break_torque.is_finite()
        && j.ratio.is_finite();
    if !ok {
        return Err(Error::new(
            ErrorKind::Invalid,
            "og.Joint numeric fields must be finite",
        ));
    }
    Ok(())
}

fn motor_model(code: u32) -> rp::MotorModel {
    match code {
        MOTOR_MODEL_FORCE => rp::MotorModel::ForceBased,
        _ => rp::MotorModel::AccelerationBased,
    }
}

fn patch_limits(data: &mut rp::GenericJoint, axis: rp::JointAxis, limits: Option<[f32; 2]>) {
    if let Some(limits) = limits {
        data.set_limits(axis, limits);
    } else {
        data.limit_axes.remove(rp::JointAxesMask::from(axis));
        data.limits[axis as usize].impulse = 0.0;
    }
}

/// `motor`: the position it pulls to, the speed, the stiffness and the damping.
fn patch_motor(
    data: &mut rp::GenericJoint,
    axis: rp::JointAxis,
    motor: Option<[f32; 4]>,
    max_force: f32,
    model: u32,
) {
    let Some([position, velocity, stiffness, damping]) = motor else {
        data.motor_axes.remove(rp::JointAxesMask::from(axis));
        data.motors[axis as usize].stiffness = 0.0;
        data.motors[axis as usize].damping = 0.0;
        data.motors[axis as usize].max_force = 0.0;
        data.motors[axis as usize].impulse = 0.0;
        return;
    };
    let (stiffness, damping) = (stiffness.max(0.0), damping.max(0.0));
    data.set_motor(axis, position, velocity, stiffness, damping);
    data.set_motor_model(axis, motor_model(model));
    data.set_motor_max_force(axis, if max_force > 0.0 { max_force } else { f32::MAX });
}

/// The joint's own limits, checked.
fn own_limits(j: &Joint) -> Result<Option<[f32; 2]>> {
    if j.limits && j.min > j.max {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("og.Joint.min {} is above max {}", j.min, j.max),
        ));
    }
    Ok(j.limits.then_some([j.min, j.max]))
}

fn patch_own_motor(data: &mut rp::GenericJoint, axis: rp::JointAxis, j: &Joint) {
    let motor = match j.motor {
        MOTOR_VELOCITY => {
            let position = data.motors[axis as usize].target_pos;
            Some([position, j.motor_target, 0.0, j.motor_stiffness])
        }
        MOTOR_POSITION => Some([j.motor_target, 0.0, j.motor_stiffness, j.motor_damping]),
        _ => None,
    };
    patch_motor(data, axis, motor, j.motor_max_force, j.motor_model);
}

/// What `a` says of each free axis of the generic joint `j`.
fn patch_axes(data: &mut rp::GenericJoint, j: &Joint, a: &JointAxes) -> Result<()> {
    let invalid = |why: String| Error::new(ErrorKind::Invalid, format!("og.JointAxes{why}"));
    for axis in super::super::generic_free_axes(j.lock_axes) {
        let (turns, k) = super::super::axis_of(axis);
        let of = |slide: Vec3, turn: Vec3| if turns { turn[k] } else { slide[k] };
        let bit = if turns {
            LOCK_ROTATION_X
        } else {
            LOCK_TRANSLATION_X
        } << k;
        let limits = [of(a.min, a.angular_min), of(a.max, a.angular_max)];
        let motor = [
            of(a.target, a.angular_target),
            of(a.velocity, a.angular_velocity),
            of(a.stiffness, a.angular_stiffness),
            of(a.damping, a.angular_damping),
        ];
        let max_force = of(a.max_force, a.max_torque);
        let numbers = limits.iter().chain(&motor).chain([&max_force]);
        if !numbers.copied().all(f32::is_finite) {
            return Err(invalid(" numeric fields must be finite".into()));
        }
        let limited = a.limits & bit != 0;
        if limited && limits[0] > limits[1] {
            let name = if turns { "angularMin" } else { "min" };
            return Err(invalid(format!(
                ".{name}.{} {} is above its max {}",
                ["x", "y", "z"][k],
                limits[0],
                limits[1]
            )));
        }
        patch_limits(data, axis, limited.then_some(limits));
        let drives = motor[2] > 0.0 || motor[3] > 0.0;
        let motor = drives.then_some(motor);
        patch_motor(data, axis, motor, max_force, j.motor_model);
    }
    Ok(())
}

fn patch_joint(data: &mut rp::GenericJoint, j: &Joint, axes: Option<&JointAxes>) -> Result<()> {
    check_finite(j)?;
    data.set_contacts_enabled(j.collide);
    match j.kind {
        JOINT_REVOLUTE | JOINT_PRISMATIC => {
            let axis = if j.kind == JOINT_REVOLUTE {
                rp::JointAxis::AngX
            } else {
                rp::JointAxis::LinX
            };
            patch_limits(data, axis, own_limits(j)?);
            patch_own_motor(data, axis, j);
        }
        JOINT_GENERIC => match axes {
            Some(axes) => patch_axes(data, j, axes)?,
            None => {
                let limits = own_limits(j)?;
                for axis in super::super::generic_free_axes(j.lock_axes) {
                    patch_limits(data, axis, limits);
                    patch_own_motor(data, axis, j);
                }
            }
        },
        JOINT_BALL => {
            if let Some([min, max]) = own_limits(j)? {
                super::super::set_ball_limits(data, min, max);
            } else {
                data.limit_axes.remove(rp::JointAxesMask::ANG_AXES);
                for a in super::super::DIM..data.limits.len() {
                    data.limits[a].impulse = 0.0;
                }
            }
            for &axis in super::super::ball_motor_axes() {
                patch_own_motor(data, axis, j);
            }
        }
        JOINT_SPRING => {
            data.set_motor_position(
                rp::JointAxis::LinX,
                j.rest_length.max(0.0),
                j.stiffness.max(0.0),
                j.damping.max(0.0),
            );
            data.set_motor_model(rp::JointAxis::LinX, rp::MotorModel::ForceBased);
        }
        JOINT_ROPE => {
            data.set_limits(rp::JointAxis::LinX, [0.0, j.length.max(0.0)]);
        }
        _ => {}
    }
    Ok(())
}

/// The rapier joint for `j`, whose rapier body 1 is the other body (at
/// `other`) and body 2 this one (at `this`), so a motor turns this body
/// relative to the other and a positive angle is this body's turn about
/// `axis`. The other body's frame is placed where this one's is now, so a
/// joint holds the pose it was made in (a hinge's angle is 0 there); a
/// fixed joint also keeps the bodies' current offset (it welds them as they
/// are; `otherAnchor` is not used).
fn joint_data(
    j: &Joint,
    axes: Option<&JointAxes>,
    other: &rp::Pose,
    this: &rp::Pose,
) -> Result<rp::GenericJoint> {
    check_finite(j)?;
    let mine = v(j.anchor);
    let theirs = v(j.other_anchor);
    let mut data: rp::GenericJoint = match j.kind {
        JOINT_SPRING => rp::SpringJointBuilder::new(
            j.rest_length.max(0.0),
            j.stiffness.max(0.0),
            j.damping.max(0.0),
        )
        .local_anchor1(theirs)
        .local_anchor2(mine)
        .build()
        .into(),
        JOINT_ROPE => rp::RopeJointBuilder::new(j.length.max(0.0))
            .local_anchor1(theirs)
            .local_anchor2(mine)
            .build()
            .into(),
        JOINT_FIXED | JOINT_REVOLUTE | JOINT_PRISMATIC | JOINT_BALL | JOINT_GENERIC => {
            let locked = match j.kind {
                JOINT_FIXED => rp::JointAxesMask::LOCKED_FIXED_AXES,
                JOINT_PRISMATIC => rp::JointAxesMask::LOCKED_PRISMATIC_AXES,
                JOINT_BALL => super::super::ball_axes(),
                JOINT_GENERIC => super::super::generic_lock_axes(j.lock_axes),
                _ => rp::JointAxesMask::LOCKED_REVOLUTE_AXES,
            };
            let frame2 = rp::Pose::from_parts(mine, joint_frame(j.axis));
            let placed = other.inverse() * *this * frame2;
            let frame1 = if j.kind == JOINT_FIXED {
                placed
            } else {
                rp::Pose::from_parts(theirs, placed.rotation)
            };
            rp::GenericJointBuilder::new(locked)
                .local_frame1(frame1)
                .local_frame2(frame2)
                .build()
        }
        other => {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "og.Joint.kind {other} is not a joint (0 fixed, 1 hinge, 2 slider, 3 spring, 4 rope, 5 ball, 6 generic)"
                ),
            ));
        }
    };
    patch_joint(&mut data, j, axes)?;
    // Rapier has no such multibody joint: it panics on one.
    let turns = |a: &rp::JointAxis| rp::JointAxesMask::ANG_AXES.contains((*a).into());
    let turning = || {
        super::super::generic_free_axes(j.lock_axes)
            .into_iter()
            .filter(turns)
    };
    if j.multibody && j.kind == JOINT_GENERIC && turning().count() == 2 {
        return Err(Error::new(
            ErrorKind::Invalid,
            "a `multibody` generic og.Joint turns about one axis or all three, not two: lock or free one more in `lockAxes`, or leave `multibody` off",
        ));
    }
    Ok(data)
}

/// The rapier joint behind `handle`.
fn data_of(sim: &Sim, handle: TrackedHandle) -> Option<&rp::GenericJoint> {
    match handle {
        TrackedHandle::Impulse(h) => sim.world.impulse_joints.get(h).map(|j| &j.data),
        TrackedHandle::Multibody(h) => {
            let (tree, id) = sim.world.multibody_joints.get(h)?;
            tree.link(id).map(|l| &l.joint.data)
        }
    }
}

/// Brings the joints in line with the scene: gone ones leave, new or
/// structurally changed ones are built, motor, limit, collide, spring, rope
/// and break-threshold changes update in place. `handles` maps a body's
/// entity to its rapier body.
fn remove_tracked(sim: &mut Sim, handle: TrackedHandle) {
    match handle {
        TrackedHandle::Impulse(h) => {
            sim.world.impulse_joints.remove(h, true);
        }
        TrackedHandle::Multibody(h) => {
            sim.world.multibody_joints.remove(h, true);
        }
    }
}

pub(crate) fn sync_joints(
    scene: &Scene,
    sim: &mut Sim,
    handles: &super::super::sim::Handles<'_>,
) -> Result<()> {
    let live: BTreeSet<u64> = og_core::sort::set(scene.joints.iter().map(|(e, _)| e.to_bits()));
    let gone: Vec<u64> = sim
        .joints
        .keys()
        .filter(|e| !live.contains(e))
        .copied()
        .collect();
    for e in gone {
        if let Some(t) = sim.joints.remove(&e) {
            remove_tracked(sim, t.handle);
        }
    }
    for (e, j) in &scene.joints {
        let key = e.to_bits();
        if j.broken {
            // Broken: it holds nothing until game code mends it.
            if let Some(t) = sim.joints.remove(&key) {
                remove_tracked(sim, t.handle);
            }
            continue;
        }
        let first_entity = if j.body == 0 { key } else { j.body };
        let first = handles.get(&first_entity).copied();
        let second = if j.other == 0 {
            Some(ground(sim))
        } else {
            handles.get(&j.other).copied()
        };
        let (Some(first), Some(second)) = (first, second) else {
            if let Some(t) = sim.joints.remove(&key) {
                remove_tracked(sim, t.handle);
            }
            continue;
        };
        if first == second {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("og.Joint of entity {e} joins a body to itself"),
            ));
        }
        let axes = scene.joint_axes.get(&key);
        if axes.is_some() && j.kind != JOINT_GENERIC {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "og.JointAxes of entity {e} is for a `generic` og.Joint; the other kinds have their own limits and motor"
                ),
            ));
        }
        match sim.joints.get(&key) {
            Some(t)
                if t.first == first
                    && t.second == second
                    && structure(&t.joint) == structure(j)
                    && data_of(sim, t.handle).is_some() =>
            {
                let handle = t.handle;
                // Rapier's own joint tells whether og.JointAxes changed, came or went.
                let mut moved = false;
                if j.kind == JOINT_GENERIC
                    && let Some(has) = data_of(sim, handle)
                {
                    let mut wants = *has;
                    patch_joint(&mut wants, j, axes)
                        .map_err(|err| err.context(format!("entity {e}")))?;
                    moved = wants != *has;
                }
                if t.joint != *j || moved {
                    let wake = moved || physical(&t.joint) != physical(j);
                    if wake {
                        match handle {
                            TrackedHandle::Impulse(h) => {
                                if let Some(joint) = sim.world.impulse_joints.get_mut(h, true) {
                                    patch_joint(&mut joint.data, j, axes)
                                        .map_err(|err| err.context(format!("entity {e}")))?;
                                }
                            }
                            TrackedHandle::Multibody(h) => {
                                // Rapier wakes only what an impulse joint holds.
                                for body in [first, second] {
                                    if sim.world.bodies[body].is_dynamic() {
                                        sim.world.bodies[body].wake_up(true);
                                    }
                                }
                                if let Some((mb, link_id)) = sim.world.multibody_joints.get_mut(h)
                                    && let Some(link) = mb.link_mut(link_id)
                                {
                                    patch_joint(&mut link.joint.data, j, axes)
                                        .map_err(|err| err.context(format!("entity {e}")))?;
                                }
                            }
                        }
                    } else {
                        check_finite(j).map_err(|err| err.context(format!("entity {e}")))?;
                    }
                    sim.joints.get_mut(&key).expect("tracked").joint = *j;
                }
            }
            _ => {
                if let Some(t) = sim.joints.remove(&key) {
                    remove_tracked(sim, t.handle);
                }
                let (this, other) = (
                    *sim.world.bodies[first].position(),
                    *sim.world.bodies[second].position(),
                );
                let data = joint_data(j, axes, &other, &this)
                    .map_err(|err| err.context(format!("entity {e}")))?;
                // Rapier's body 1 is the other body, body 2 this one.
                let handle = if j.multibody {
                    match sim.world.multibody_joints.insert(second, first, data, true) {
                        Some(h) => TrackedHandle::Multibody(h),
                        None => TrackedHandle::Impulse(
                            sim.world.impulse_joints.insert(second, first, data, true),
                        ),
                    }
                } else {
                    TrackedHandle::Impulse(
                        sim.world.impulse_joints.insert(second, first, data, true),
                    )
                };
                sim.joints.insert(
                    key,
                    TrackedJoint {
                        handle,
                        joint: *j,
                        first,
                        second,
                    },
                );
            }
        }
    }
    couple(sim)
}

/// The free axis of a hinge or a slider.
fn free_axis(j: &Joint) -> Option<usize> {
    match j.kind {
        JOINT_REVOLUTE => Some(rp::JointAxis::AngX as usize),
        JOINT_PRISMATIC => Some(rp::JointAxis::LinX as usize),
        _ => None,
    }
}

/// The coupling of joint `e` to the one it follows, its offset left 0; none
/// where it follows none, or one that is not there or broke.
fn coupling(sim: &Sim, e: u64, t: &TrackedJoint) -> Result<Option<rp::MultibodyDofCoupling>> {
    let Some(led) = sim.joints.get(&t.joint.follow) else {
        return Ok(None);
    };
    let refuse = |why: String| {
        Error::new(
            ErrorKind::Invalid,
            format!("og.Joint.follow of entity {}: {why}", Entity::from_bits(e)),
        )
    };
    let end = |t: &TrackedJoint, which: &str| {
        let axis = free_axis(&t.joint)
            .ok_or_else(|| refuse(format!("{which} is not a hinge or a slider")))?;
        let link = match t.handle {
            TrackedHandle::Multibody(_) => sim.world.multibody_joints.rigid_body_link(t.first),
            TrackedHandle::Impulse(_) if !t.joint.multibody => {
                return Err(refuse(format!("{which} is not `multibody`")));
            }
            TrackedHandle::Impulse(_) => None,
        };
        let link = link.ok_or_else(|| {
            refuse(format!(
                "{which} has a `body` that already hangs from another multibody joint, or closes a loop of them"
            ))
        })?;
        Ok((link.multibody, link.id, axis))
    };
    let (tree1, link1, axis1) = end(led, "the joint it follows")?;
    let (tree2, link2, axis2) = end(t, "it")?;
    if tree1 != tree2 {
        return Err(refuse(
            "the two hang from bodies that no multibody joints join".into(),
        ));
    }
    Ok(Some(rp::MultibodyDofCoupling {
        link1,
        dof1: 0,
        axis1,
        link2,
        dof2: 0,
        axis2,
        coeff: t.joint.ratio,
        offset: 0.0,
    }))
}

/// Couples each joint to the one it follows. A coupling holds the offset the
/// two had when it was made, so one that still says the same stays. A hinge
/// in a train turns without the damping rapier gives a multibody's hinges,
/// which gears would multiply.
fn couple(sim: &mut Sim) -> Result<()> {
    let mut wanted = BTreeMap::new();
    for (&e, t) in sim.joints.iter().filter(|(_, t)| t.joint.follow != 0) {
        if let Some(c) = coupling(sim, e, t)? {
            wanted.insert(e, c);
        }
    }
    let geared: BTreeSet<u64> = (wanted.keys())
        .flat_map(|e| [*e, sim.joints[e].joint.follow])
        .collect();
    let mut changed = Vec::new();
    for (&e, t) in &sim.joints {
        let TrackedHandle::Multibody(h) = t.handle else {
            continue;
        };
        let Some((tree, id)) = sim.world.multibody_joints.get(h) else {
            continue;
        };
        let Some(link) = tree.link(id) else {
            continue;
        };
        let want = wanted.get(&e).copied();
        let has = tree.couplings().iter().find(|c| c.link2 == id);
        let recouple = has.map(|c| (c.link1, c.coeff)) != want.map(|c| (c.link1, c.coeff));
        let redamp = t.joint.kind == JOINT_REVOLUTE
            && (tree.damping()[link.assembly_id()] == 0.0) != geared.contains(&e);
        if recouple || redamp {
            changed.push((e, h, t.first, recouple, want));
        }
    }
    for (e, h, body, recouple, want) in changed {
        unlooped(sim, &wanted, e)?;
        let Some((tree, id)) = sim.world.multibody_joints.get_mut(h) else {
            continue;
        };
        if recouple {
            tree.retain_dof_couplings(|c| c.link2 != id);
            if let Some(mut c) = want {
                let at = |link, axis| tree.link(link).map_or(0.0, |l| l.joint().coords()[axis]);
                c.offset = at(c.link2, c.axis2) - c.coeff * at(c.link1, c.axis1);
                tree.add_dof_coupling(c);
            }
        }
        if let Some(link) = tree.link(id) {
            let (joint, dof) = (*link.joint(), link.assembly_id());
            let mut damping = tree.damping_mut().rows_mut(dof, joint.ndofs());
            damping.fill(0.0);
            if !geared.contains(&e) {
                joint.default_damping(&mut damping);
            }
        }
        // What the other joint held up may now fall.
        sim.world.bodies[body].wake_up(true);
    }
    Ok(())
}

/// Refuses a train that leads from joint `e` back to it: none of it leads,
/// and only ratios that multiply to 1 would let it turn at all.
fn unlooped(sim: &Sim, wanted: &BTreeMap<u64, rp::MultibodyDofCoupling>, e: u64) -> Result<()> {
    let mut way = vec![e];
    let mut at = e;
    while wanted.contains_key(&at) {
        at = sim.joints[&at].joint.follow;
        let round = at == e;
        if !round && way.contains(&at) {
            break;
        }
        way.push(at);
        if round {
            let names: Vec<String> = (way.iter())
                .map(|&e| Entity::from_bits(e).to_string())
                .collect();
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "og.Joint.follow goes round in a loop: entity {}; one of them has to lead, with `follow` 0",
                    names.join(" follows ")
                ),
            ));
        }
    }
    Ok(())
}

/// After a step: removes, in entity order, the joints whose solver load
/// passed their breakForce or breakTorque, each with its event and its
/// component as it is now, broken. `dt` is the solver's own substep (the
/// step's dt over its solver iterations, rapier's internal substeps): the
/// impulse rapier writes back on the joint's locked axes, limits and
/// motors is the last one's, so a load held through the step counts (a
/// weight, gravity, a body resting or pressing on it, a pull along other
/// joints) and a shock the step's first solver substep absorbs does not
/// (an impulse, and applyForce, which reaches the body as one).
pub(crate) fn break_joints(sim: &mut Sim, dt: f32, out: &mut StepOut) {
    if dt <= 0.0 {
        return;
    }
    let mut gone = Vec::new();
    for (&e, t) in &sim.joints {
        let j = &t.joint;
        if j.break_force <= 0.0 && j.break_torque <= 0.0 {
            continue;
        }
        let TrackedHandle::Impulse(h) = t.handle else {
            continue;
        };
        let Some(joint) = sim.world.impulse_joints.get(h) else {
            continue;
        };
        let (linear, angular) = super::super::joint_load(joint, &sim.world.bodies);
        let (force, torque) = (linear / dt, angular / dt);
        if (j.break_force > 0.0 && force > j.break_force)
            || (j.break_torque > 0.0 && torque > j.break_torque)
        {
            gone.push((e, force, torque));
        }
    }
    for (e, force, torque) in gone {
        let Some(t) = sim.joints.remove(&e) else {
            continue;
        };
        remove_tracked(sim, t.handle);
        let j = Joint {
            broken: true,
            ..t.joint
        };
        out.broken.push(crate::JointBroken {
            joint: e,
            body: if j.body == 0 { e } else { j.body },
            other: j.other,
            force,
            torque,
        });
        out.joints.push((Entity::from_bits(e), j));
    }
}

/// Each joint's value after the step: the hinge angle, the slide, or the
/// anchors' distance; and where each og.JointAxes stands.
pub(crate) fn joint_values(scene: &Scene, sim: &Sim, out: &mut StepOut) {
    for (&e, t) in &sim.joints {
        let Some(data) = data_of(sim, t.handle) else {
            continue;
        };
        let (b1, b2) = (&sim.world.bodies[t.second], &sim.world.bodies[t.first]);
        let f1 = *b1.position() * data.local_frame1;
        let f2 = *b2.position() * data.local_frame2;
        let value = match t.joint.kind {
            JOINT_REVOLUTE => super::super::hinge_angle(&f1, &f2),
            JOINT_PRISMATIC => {
                let rel = f1.inverse() * f2;
                unv(rel.translation).x
            }
            _ => (unv(f2.translation) - unv(f1.translation)).length(),
        };
        if value != t.joint.value {
            out.joints
                .push((Entity::from_bits(e), Joint { value, ..t.joint }));
        }
        if let Some(axes) = scene.joint_axes.get(&e) {
            let now = JointAxes {
                position: unv((f1.inverse() * f2).translation),
                angle: super::super::joint_angles(&f1, &f2),
                ..*axes
            };
            if now != *axes {
                out.joint_axes.push((Entity::from_bits(e), now));
            }
        }
    }
}

/// Records that joint `e`'s component now carries `value` (what physics
/// wrote back), so the next tick does not see it as changed.
pub(crate) fn joint_written(sim: &mut Sim, e: Entity, joint: &Joint) {
    if let Some(t) = sim.joints.get_mut(&e.to_bits()) {
        t.joint = *joint;
    }
}

/// The tracked joints by entity ([`Sim::form`]): og.Joint as built (its
/// `body` and `other` as entities), the bodies it joins (`first`, the
/// joint's body, and `second`, `other`'s or the ground's: 0), and the
/// rapier joint's state, which holds them as `body2` and `body1`.
pub(crate) fn joint_records(
    joints: &IdMap<u64, TrackedJoint>,
    w: &rp::PhysicsWorld,
    out: &mut Vec<og_core::block_form::Record>,
) {
    use og_core::block_form::{Field, Record};
    let of = |h: rp::RigidBodyHandle| {
        w.bodies
            .get(h)
            .map_or(Field::Entity(0), |b| Field::Entity(b.user_data as u64))
    };
    for (&e, t) in joints.iter() {
        let mut r = Record::new(e, "joint")
            .members(&t.joint, &["body", "other", "follow"])
            .field("break_force", Field::of(&t.joint.break_force))
            .field("break_torque", Field::of(&t.joint.break_torque))
            .field("broken", Field::of(&t.joint.broken))
            .field("first", of(t.first))
            .field("second", of(t.second));
        match t.handle {
            TrackedHandle::Impulse(h) => match w.impulse_joints.get(h) {
                Some(j) => r
                    .fields
                    .extend(super::super::sim::joint_fields(j, &w.bodies)),
                None => r = r.field("missing", Field::of(&true)),
            },
            TrackedHandle::Multibody(h) => {
                r = r.field("multibody", Field::of(&true));
                if w.multibody_joints.get(h).is_none() {
                    r = r.field("missing", Field::of(&true));
                }
            }
        }
        out.push(r);
    }
}
