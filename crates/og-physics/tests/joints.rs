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
