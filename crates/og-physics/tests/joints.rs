//! Joints beside each other.

use crate::support::{run, world};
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
