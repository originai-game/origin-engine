//! og.JointAxes: a generic joint's axes, each with limits and a motor of its own.

use crate::support::{at, run, world};
use og_core::glam::Vec3;
use og_ecs::{Entity, World};
use og_physics::*;

const SLIDES: u32 = LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y | LOCK_TRANSLATION_Z;
const TURNS: u32 = LOCK_ROTATION_X | LOCK_ROTATION_Y | LOCK_ROTATION_Z;

/// A 2 kg box on a generic joint to the world that leaves `free` free.
fn joined(profile: u32, multibody: bool, free: u32, axes: Option<JointAxes>) -> (World, Entity) {
    let physics = Physics {
        profile,
        sleep_ticks: 30,
        ..Physics::default()
    };
    let (mut w, _p) = world(physics, 3);
    let joint = Joint {
        kind: JOINT_GENERIC,
        lock_axes: (SLIDES | TURNS) & !free,
        other_anchor: Vec3::Y * 5.0,
        motor_model: MOTOR_MODEL_FORCE,
        multibody,
        ..Joint::default()
    };
    let body = RigidBody {
        mass: 2.0,
        ..RigidBody::dynamic()
    };
    let cube = Collider::cuboid(Vec3::ONE);
    let e = w.spawn((at(0.0, 5.0, 0.0), body, cube, joint)).unwrap();
    if let Some(axes) = axes {
        w.insert(e, axes).unwrap();
    }
    (w, e)
}

fn each(mut check: impl FnMut(u32, bool, &str)) {
    for profile in [PROFILE_3D, PROFILE_2D] {
        for multibody in [false, true] {
            check(
                profile,
                multibody,
                &format!("{profile}D, multibody {multibody}"),
            );
        }
    }
}

/// Weight takes y to its lower stop, a motor x to its upper one.
fn stops() -> JointAxes {
    JointAxes {
        limits: LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y,
        min: Vec3::new(-0.5, -1.0, 0.0),
        max: Vec3::new(0.2, 0.0, 0.0),
        velocity: Vec3::X,
        damping: Vec3::X * 50.0,
        ..JointAxes::default()
    }
}

#[test]
fn each_axis_slides_between_its_own_limits() {
    let free = LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y;
    each(|profile, multibody, what| {
        let (mut w, e) = joined(profile, multibody, free, Some(stops()));
        run(&mut w, 120);
        let is = w.get::<JointAxes>(e).unwrap().position;
        assert!(
            (is - Vec3::new(0.2, -1.0, 0.0)).length() < 0.01,
            "{what}: {is}"
        );
        let stands = w.get::<Transform>(e).unwrap().position - Vec3::Y * 5.0;
        assert!((stands - is).length() < 1e-4, "{what}: {is}, at {stands}");
    });
}

#[test]
fn a_wheel_rides_a_spring_on_one_axis_and_spins_about_another() {
    each(|profile, multibody, what| {
        let (spin, axle) = match profile {
            PROFILE_3D => (LOCK_ROTATION_X, Vec3::X),
            _ => (LOCK_ROTATION_Z, Vec3::Z),
        };
        let axes = JointAxes {
            stiffness: Vec3::Y * 400.0,
            damping: Vec3::Y * 40.0,
            angular_velocity: axle * 3.0,
            angular_damping: axle * 20.0,
            ..JointAxes::default()
        };
        let (mut w, e) = joined(profile, multibody, LOCK_TRANSLATION_Y | spin, Some(axes));
        run(&mut w, 240);
        let gravity = Physics::default().gravity.y;
        let sag = w.get::<JointAxes>(e).unwrap().position.y;
        assert!(
            (sag - 2.0 * gravity / 400.0).abs() < 1e-3,
            "{what}: sags {sag}"
        );
        let turns = w.get::<Velocity>(e).unwrap().angular.dot(axle);
        assert!((turns - 3.0).abs() < 0.05, "{what}: turns at {turns}");
    });
}

/// Two servos and a stop, about three axes at once.
#[test]
fn each_axis_turns_to_its_own_target_and_stop() {
    for multibody in [false, true] {
        for (pull, stop) in [(1.0, 0.1), (-1.0, -0.15)] {
            let axes = JointAxes {
                limits: LOCK_ROTATION_X,
                angular_min: Vec3::X * -0.15,
                angular_max: Vec3::X * 0.1,
                angular_target: Vec3::new(pull, 0.3, -0.2),
                angular_stiffness: Vec3::new(5.0, 200.0, 200.0),
                angular_damping: Vec3::new(1.0, 20.0, 20.0),
                ..JointAxes::default()
            };
            let (mut w, e) = joined(PROFILE_3D, multibody, TURNS, Some(axes));
            run(&mut w, 240);
            let is = w.get::<JointAxes>(e).unwrap().angle;
            let off = (is - Vec3::new(stop, 0.3, -0.2)).abs().max_element();
            assert!(off < 0.02, "multibody {multibody}: {is}");
        }
    }
}

#[test]
fn a_weak_motor_gives_way() {
    each(|profile, multibody, what| {
        for (max_force, holds) in [(10.0, false), (40.0, true)] {
            let axes = JointAxes {
                stiffness: Vec3::Y * 4000.0,
                damping: Vec3::Y * 400.0,
                max_force: Vec3::Y * max_force,
                ..JointAxes::default()
            };
            let (mut w, e) = joined(profile, multibody, LOCK_TRANSLATION_Y, Some(axes));
            run(&mut w, 60);
            let y = w.get::<JointAxes>(e).unwrap().position.y;
            assert_eq!(y > -0.1, holds, "{what}: {max_force} N, at {y}");
        }
    });
}

/// At rest and asleep on its stops, it feels each change and no other.
#[test]
fn a_change_of_the_axes_wakes_the_body_and_holds() {
    let free = LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y;
    let still = JointAxes {
        damping: Vec3::ZERO,
        ..stops()
    };
    let asleep = |w: &World, e| w.get::<RigidBody>(e).unwrap().sleeping;
    each(|profile, multibody, what| {
        let (mut w, e) = joined(profile, multibody, free, Some(still));
        run(&mut w, 300);
        assert!(asleep(&w, e), "{what}");
        let now = w.get::<JointAxes>(e).unwrap();
        w.insert(e, now).unwrap();
        run(&mut w, 1);
        assert!(asleep(&w, e), "{what}: the same again");
        let lower = JointAxes {
            min: Vec3::new(-0.5, -1.5, 0.0),
            ..now
        };
        w.insert(e, lower).unwrap();
        run(&mut w, 90);
        let y = w.get::<JointAxes>(e).unwrap().position.y;
        assert!((y + 1.5).abs() < 0.01, "{what}: at {y}");
        run(&mut w, 300);
        assert!(asleep(&w, e), "{what}: on the lower stop");
        w.remove::<JointAxes>(e).unwrap();
        run(&mut w, 60);
        let y = w.get::<Transform>(e).unwrap().position.y - 5.0;
        assert!(y < -3.0, "{what}: held by limits that are gone, at {y}");
    });
}

#[test]
fn a_run_restored_goes_on_as_it_would_have() {
    let free = LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y;
    each(|profile, multibody, what| {
        let build = || joined(profile, multibody, free, Some(stops())).0;
        let mut w = build();
        run(&mut w, 15);
        let save = w.snapshot();
        run(&mut w, 60);
        let mut again = build();
        again.restore(&save).unwrap();
        run(&mut again, 60);
        assert_eq!(again.world_hash(), w.world_hash(), "{what}");
    });
}

#[test]
fn axes_that_cannot_be_say_why() {
    let free = LOCK_TRANSLATION_X | LOCK_TRANSLATION_Y;
    let told = |mut w: World| w.step().err().map(|e| e.to_string()).unwrap_or_default();
    let above = JointAxes {
        min: Vec3::Y,
        ..stops()
    };
    let (w, _) = joined(PROFILE_3D, false, free, Some(above));
    assert!(told(w).contains("og.JointAxes.min.y 1 is above its max 0"));
    let (mut w, e) = joined(PROFILE_3D, false, free, None);
    let hinge = Joint {
        kind: JOINT_REVOLUTE,
        ..w.get::<Joint>(e).unwrap()
    };
    w.insert(e, hinge).unwrap();
    run(&mut w, 1);
    w.insert(e, stops()).unwrap();
    assert!(told(w).contains("is for a `generic` og.Joint"));
}
