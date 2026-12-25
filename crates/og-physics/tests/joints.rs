//! Joints beside each other.

use crate::support::{floor, run, world};
use og_core::glam::Vec3;
use og_physics::*;

/// The angle (degrees) every tenth tick of two seconds of an arm on a hinge
/// to the world, with a multibody's arm on the world beside it or not.
fn swing(profile: u32, joint: Joint, beside: bool) -> Vec<f32> {
    let physics = Physics {
        profile,
        ..Physics::default()
    };
    let (mut w, _p) = world(physics, 3);
    let mut arm = |x: f32, joint: Joint| {
        let pin = Vec3::new(x, 5.0, 0.0);
        let hinge = Joint {
            kind: JOINT_REVOLUTE,
            anchor: Vec3::X * -0.8,
            other_anchor: pin,
            axis: Vec3::Z,
            ..joint
        };
        let shape = Collider::cuboid(Vec3::new(1.5, 0.2, 0.2));
        let at = Transform::at(pin + Vec3::X * 0.8);
        w.spawn((at, RigidBody::dynamic(), shape, hinge)).unwrap()
    };
    let e = arm(0.0, joint);
    if beside {
        let multibody = Joint {
            multibody: true,
            ..Joint::default()
        };
        arm(4.0, multibody);
    }
    let mut angles = Vec::new();
    for _ in 0..12 {
        run(&mut w, 10);
        angles.push(w.get::<Joint>(e).unwrap().value.to_degrees());
    }
    angles
}

#[test]
fn a_multibody_on_the_world_leaves_the_worlds_other_hinges_as_they_are() {
    let driven = Joint {
        motor: MOTOR_POSITION,
        motor_target: 1.0,
        motor_stiffness: 60.0,
        motor_damping: 6.0,
        ..Joint::default()
    };
    for profile in [PROFILE_3D, PROFILE_2D] {
        for (what, joint) in [("free", Joint::default()), ("driven", driven)] {
            let (alone, beside) = (swing(profile, joint, false), swing(profile, joint, true));
            assert!(
                alone.iter().zip(&beside).all(|(a, b)| (a - b).abs() < 1.0),
                "{profile}D {what}: {alone:.0?} alone, {beside:.0?} beside a multibody"
            );
        }
    }
}

/// Chains dropped across each other onto a floor.
fn heap(profile: u32) -> og_ecs::World {
    let physics = Physics {
        profile,
        ..Physics::default()
    };
    let (mut w, _p) = world(physics, 11);
    floor(&mut w);
    for chain in 0..30u32 {
        let start = Vec3::new(
            (chain % 5) as f32 * 0.7 - 2.0,
            1.0 + chain as f32 * 0.35,
            (chain % 3) as f32 * 0.3,
        );
        let mut last = 0;
        for k in 0..8 {
            let joint = Joint {
                kind: JOINT_REVOLUTE,
                other: last,
                anchor: Vec3::X * -0.25,
                other_anchor: Vec3::X * 0.25,
                axis: Vec3::Z,
                ..Joint::default()
            };
            let at = Transform::at(start + Vec3::X * (k as f32 * 0.5));
            let link = Collider::cuboid(Vec3::new(0.4, 0.15, 0.15));
            let e = w.spawn((at, RigidBody::dynamic(), link)).unwrap();
            if k > 0 {
                w.insert(e, joint).unwrap();
            }
            last = e.to_bits();
        }
    }
    w
}

/// Rapier keeps the order it solves joints in while the contacts allow it;
/// a save must bring back that order, which the contacts alone do not tell.
#[test]
fn a_heap_of_chains_restored_at_any_tick_goes_on_as_it_would_have() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let mut w = heap(profile);
        run(&mut w, 40);
        let mut saves = Vec::new();
        for _ in 0..40 {
            saves.push((w.snapshot(), w.world_hash()));
            run(&mut w, 1);
        }
        let mut apart = Vec::new();
        for (i, (save, _)) in saves.iter().enumerate().take(30) {
            let mut again = heap(profile);
            again.restore(save).unwrap();
            run(&mut again, 10);
            if again.world_hash() != saves[i + 10].1 {
                apart.push(40 + i);
            }
        }
        assert!(
            apart.is_empty(),
            "{profile}D: restored at ticks {apart:?}, ten ticks on it is another world"
        );
    }
}

/// A machine's frame in the air, a wheel on it, and a second wheel and a rack
/// that follow that one.
struct Train {
    w: og_ecs::World,
    p: PhysicsSystem,
    frame: og_ecs::Entity,
    drive: og_ecs::Entity,
    wheel: og_ecs::Entity,
    rack: og_ecs::Entity,
}

fn train(frame: RigidBody, motor: Joint) -> Train {
    let settings = Physics {
        gravity: Vec3::ZERO,
        ..Physics::default()
    };
    let (mut w, p) = world(settings, 3);
    let part = |w: &mut og_ecs::World, x: f32, mass: f32, body: RigidBody| {
        let shape = Collider {
            sensor: true,
            ..Collider::cuboid(Vec3::new(1.0, 1.0, 0.2))
        };
        let body = RigidBody {
            mass,
            can_sleep: false,
            ..body
        };
        w.spawn((Transform::at(Vec3::X * x), body, shape)).unwrap()
    };
    let frame = part(&mut w, 0.0, 10.0, frame);
    let drive = part(&mut w, -3.0, 1.0, RigidBody::dynamic());
    let wheel = part(&mut w, 0.0, 8.0, RigidBody::dynamic());
    let rack = part(&mut w, 3.0, 2.0, RigidBody::dynamic());
    let on = |x: f32, joint: Joint| Joint {
        other: frame.to_bits(),
        other_anchor: Vec3::X * x,
        axis: Vec3::Z,
        multibody: true,
        ..joint
    };
    let hinge = Joint::new(JOINT_REVOLUTE, 0);
    w.insert(
        drive,
        on(
            -3.0,
            Joint {
                kind: JOINT_REVOLUTE,
                ..motor
            },
        ),
    )
    .unwrap();
    let follow = drive.to_bits();
    w.insert(
        wheel,
        on(
            0.0,
            Joint {
                follow,
                ratio: -0.4,
                ..hinge
            },
        ),
    )
    .unwrap();
    let mut slide = on(
        3.0,
        Joint {
            kind: JOINT_PRISMATIC,
            follow,
            ratio: 0.25,
            ..hinge
        },
    );
    slide.axis = Vec3::Y;
    w.insert(rack, slide).unwrap();
    Train {
        w,
        p,
        frame,
        drive,
        wheel,
        rack,
    }
}

#[test]
fn a_joint_moves_by_its_ratio_with_the_one_it_follows() {
    let motor = Joint {
        motor: MOTOR_VELOCITY,
        motor_target: 2.0,
        motor_stiffness: 200.0,
        ..Joint::default()
    };
    let mut t = train(RigidBody::fixed(), motor);
    run(&mut t.w, 60);
    let at = |t: &Train, e| t.w.get::<Joint>(e).unwrap().value;
    let turned = at(&t, t.drive);
    assert!(turned > 1.5, "{turned}");
    assert!((at(&t, t.wheel) + 0.4 * turned).abs() < 1e-3);
    assert!((at(&t, t.rack) - 0.25 * turned).abs() < 1e-3);

    // The rack's limit stops the whole train, motor and all.
    let mut rack = t.w.get::<Joint>(t.rack).unwrap();
    (rack.limits, rack.min, rack.max) = (true, 0.0, 0.6);
    t.w.insert(t.rack, rack).unwrap();
    run(&mut t.w, 120);
    let (slid, turned) = (at(&t, t.rack), at(&t, t.drive));
    assert!(
        (slid - 0.6).abs() < 0.02 && (turned - 2.4).abs() < 0.08,
        "{slid} {turned}"
    );

    // Let go, the wheel stops turning with the drive; geared anew, from there.
    let mut wheel = t.w.get::<Joint>(t.wheel).unwrap();
    let before = wheel.value;
    wheel.ratio = 3.0;
    t.w.insert(t.wheel, wheel).unwrap();
    run(&mut t.w, 1);
    assert!((at(&t, t.wheel) - before).abs() < 0.02);
}

#[test]
fn a_followed_joint_carries_what_follows_it() {
    // Seen from the drive, the wheel weighs its inertia times 0.4 squared
    // and the rack its mass times 0.25 squared. A 1 m square of mass m has
    // an inertia of m / 6.
    let carried = 1.0 / 6.0 + 0.4 * 0.4 * 8.0 / 6.0 + 0.25 * 0.25 * 2.0;
    let mut t = train(RigidBody::fixed(), Joint::default());
    let mut push = |ticks| {
        for _ in 0..ticks {
            t.p.apply_torque(t.drive, Vec3::Z).unwrap();
            run(&mut t.w, 1);
        }
        t.w.get::<Velocity>(t.drive).unwrap().angular.z
    };
    let first = push(1);
    let gained = push(6) - first;
    let want = 0.1 / carried;
    assert!((gained / want - 1.0).abs() < 0.01, "{gained}, not {want}");
}

#[test]
fn a_train_turns_its_free_frame_the_other_way() {
    let motor = Joint {
        motor: MOTOR_VELOCITY,
        motor_target: 2.0,
        motor_stiffness: 200.0,
        ..Joint::default()
    };
    let mut t = train(RigidBody::dynamic(), motor);
    run(&mut t.w, 30);
    // Nothing outside pushes: the turning of all four adds up to none.
    let (mut sum, mut most) = (0.0f32, 0.0f32);
    for (e, mass) in [
        (t.frame, 10.0),
        (t.drive, 1.0),
        (t.wheel, 8.0),
        (t.rack, 2.0),
    ] {
        let v = t.w.get::<Velocity>(e).unwrap();
        let at = t.w.get::<Transform>(e).unwrap().position;
        let l = mass / 6.0 * v.angular.z + mass * at.cross(v.linear).z;
        sum += l;
        most = most.max(l.abs());
    }
    assert!(most > 0.1 && sum.abs() < 0.03 * most, "{sum} of {most}");
    let v = |e| t.w.get::<Velocity>(e).unwrap().angular.z;
    let base = v(t.frame);
    assert!((v(t.wheel) - base + 0.4 * (v(t.drive) - base)).abs() < 1e-3);
}

#[test]
fn a_train_goes_on_from_a_snapshot_as_it_would_have() {
    let motor = Joint {
        motor: MOTOR_VELOCITY,
        motor_target: 2.0,
        motor_stiffness: 200.0,
        ..Joint::default()
    };
    let build = || train(RigidBody::fixed(), motor);
    let let_go = |t: &mut Train| {
        let drive = t.w.get::<Joint>(t.drive).unwrap();
        let broken = Joint {
            broken: true,
            ..drive
        };
        t.w.insert(t.drive, broken).unwrap();
    };
    let mut t = build();
    run(&mut t.w, 20);
    let whole = t.w.snapshot();
    run(&mut t.w, 20);
    let_go(&mut t);
    run(&mut t.w, 20);
    let apart = t.w.snapshot();
    run(&mut t.w, 20);
    for (snap, before) in [(whole, true), (apart, false)] {
        let mut again = build();
        again.w.restore(&snap).unwrap();
        if before {
            run(&mut again.w, 20);
            let_go(&mut again);
            run(&mut again.w, 20);
        }
        run(&mut again.w, 20);
        assert_eq!(again.w.world_hash(), t.w.world_hash());
    }
}

#[test]
fn what_followed_a_broken_joint_moves_freely() {
    let motor = Joint {
        motor: MOTOR_VELOCITY,
        motor_target: 2.0,
        motor_stiffness: 200.0,
        ..Joint::default()
    };
    let mut t = train(RigidBody::fixed(), motor);
    run(&mut t.w, 60);
    let drive = t.w.get::<Joint>(t.drive).unwrap();
    let broken = Joint {
        broken: true,
        ..drive
    };
    t.w.insert(t.drive, broken).unwrap();
    let speeds = |t: &Train| {
        [
            t.w.get::<Velocity>(t.wheel).unwrap().angular.z,
            t.w.get::<Velocity>(t.rack).unwrap().linear.y,
        ]
    };
    // They coast, and a push on one no longer moves the other.
    let [wheel, rack] = speeds(&t);
    for _ in 0..12 {
        t.p.apply_torque(t.wheel, Vec3::Z).unwrap();
        run(&mut t.w, 1);
    }
    let [turned, slid] = speeds(&t);
    assert!(turned > wheel + 0.1, "{wheel} to {turned}");
    assert!((slid - rack).abs() < 1e-3, "{rack} to {slid}");
}

#[test]
fn a_joint_that_cannot_follow_says_why() {
    type Break = fn(&mut Train);
    let cases: [(&str, Break); 4] = [
        ("the joint it follows is not `multibody`", |t| {
            let j = t.w.get::<Joint>(t.drive).unwrap();
            t.w.insert(
                t.drive,
                Joint {
                    multibody: false,
                    ..j
                },
            )
            .unwrap();
        }),
        ("it is not a hinge or a slider", |t| {
            let j = t.w.get::<Joint>(t.wheel).unwrap();
            t.w.insert(
                t.wheel,
                Joint {
                    kind: JOINT_BALL,
                    ..j
                },
            )
            .unwrap();
        }),
        ("no multibody joints join", |t| {
            let j = t.w.get::<Joint>(t.wheel).unwrap();
            t.w.insert(t.wheel, Joint { other: 0, ..j }).unwrap();
        }),
        ("a loop: entity e1v1 follows e2v1 follows e1v1", |t| {
            let j = t.w.get::<Joint>(t.drive).unwrap();
            let follow = t.wheel.to_bits();
            t.w.insert(t.drive, Joint { follow, ..j }).unwrap();
        }),
    ];
    for (want, spoil) in cases {
        let mut t = train(RigidBody::fixed(), Joint::default());
        spoil(&mut t);
        let got = t.w.step().err().map(|e| e.to_string()).unwrap_or_default();
        assert!(got.contains(want), "{want:?}, not {got:?}");
    }
}

#[test]
fn a_changed_joint_wakes_the_body_it_holds() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        for multibody in [false, true] {
            let physics = Physics {
                profile,
                sleep_ticks: 30,
                ..Physics::default()
            };
            let (mut w, _p) = world(physics, 3);
            let hinge = Joint {
                kind: JOINT_REVOLUTE,
                other_anchor: Vec3::Y * 5.0,
                axis: Vec3::Z,
                multibody,
                ..Joint::default()
            };
            let at = Transform::at(Vec3::Y * 5.0);
            let cube = Collider::cuboid(Vec3::ONE);
            let e = w.spawn((at, RigidBody::dynamic(), cube, hinge)).unwrap();
            run(&mut w, 120);
            let what = format!("{profile}D, multibody {multibody}");
            assert!(w.get::<RigidBody>(e).unwrap().sleeping, "{what}");
            let driven = Joint {
                motor: MOTOR_VELOCITY,
                motor_target: 2.0,
                ..w.get::<Joint>(e).unwrap()
            };
            w.insert(e, driven).unwrap();
            run(&mut w, 60);
            let turned = w.get::<Joint>(e).unwrap().value;
            assert!(turned > 1.0, "{what}: turned {turned}");
        }
    }
}

#[test]
fn a_multibody_generic_joint_with_two_turns_is_refused() {
    // Rapier would panic.
    let (mut w, _p) = world(Physics::default(), 3);
    let joint = Joint {
        kind: JOINT_GENERIC,
        lock_axes: LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y | LOCK_TRANSLATION_Z | LOCK_ROTATION_X,
        multibody: true,
        ..Joint::default()
    };
    let cube = Collider::cuboid(Vec3::ONE);
    w.spawn((Transform::default(), RigidBody::dynamic(), cube, joint))
        .unwrap();
    let why = w.step().unwrap_err().to_string();
    assert!(why.contains("one axis or all three, not two"), "{why}");
}
