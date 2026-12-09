//! A body under a parent moves as the same body at the top level does when
//! the parent's frame is the identity: physics steps it in world space and
//! writes its pose back in its parent's frame, and that written pose is not
//! a move of the game's.

use crate::support;

use og_core::glam::Vec3;
use og_physics::*;
use support::*;

/// A default car at full throttle on flat ground, at the top level or under
/// a plain entity at the origin; its og.Transform and og.Vehicle after 3 s.
fn drive(parented: bool) -> (Transform, Vehicle, bool) {
    let (mut w, _p) = world(Physics::default(), 7);
    spawn_static(
        &mut w,
        at(0.0, -0.5, 0.0),
        Collider::cuboid(Vec3::new(400.0, 1.0, 400.0)),
    );
    let root = w.spawn((Transform::default(),)).unwrap();
    let car = w
        .spawn((
            at(5.0, 1.0, 0.0),
            RigidBody {
                mass: 1000.0,
                ..RigidBody::dynamic()
            },
            Collider::cuboid(Vec3::new(1.6, 0.3, 4.0)),
            Vehicle {
                throttle: 1.0,
                ..Vehicle::default()
            },
        ))
        .unwrap();
    if parented {
        w.insert(
            car,
            Parent {
                entity: root.to_bits(),
            },
        )
        .unwrap();
    }
    run(&mut w, 180);
    // Then brake and wait: it stops, and sleeps or not, as the top-level car does.
    let mut v = w.get::<Vehicle>(car).unwrap();
    v.throttle = 0.0;
    v.brake = 1.0;
    w.insert(car, v).unwrap();
    run(&mut w, 600);
    let asleep = w.get::<RigidBody>(car).unwrap().sleeping;
    (transform(&w, car), w.get::<Vehicle>(car).unwrap(), asleep)
}

#[test]
fn a_body_under_an_identity_parent_moves_as_a_top_level_one() {
    let (free, child) = (drive(false), drive(true));
    assert!(
        free.0.position.z > 5.0,
        "the top-level car drove: {:?}",
        free.0.position
    );
    assert_eq!(child.0.position, free.0.position, "where each car is");
    assert_eq!(
        child.0.quaternion, free.0.quaternion,
        "how each car is turned"
    );
    assert_eq!(child.1.speed, free.1.speed);
    assert_eq!(child.2, free.2, "whether each car sleeps");
}

/// A door spun about its hinge, at the top level or under a plain entity at
/// the origin: the panel's og.Transform and the hinge's og.Joint.value.
fn swing(parented: bool) -> (Transform, f32) {
    let (mut w, _p) = world(Physics::default(), 7);
    let root = w.spawn((Transform::default(),)).unwrap();
    let post = spawn_body(
        &mut w,
        at(5.0, 1.0, 0.0),
        RigidBody::fixed(),
        Collider::cuboid(Vec3::new(0.2, 2.0, 0.2)),
    );
    let panel = spawn_body(
        &mut w,
        at(6.5, 1.0, 0.0),
        RigidBody {
            mass: 10.0,
            gravity_scale: 0.0,
            ..RigidBody::dynamic()
        },
        Collider::cuboid(Vec3::new(3.0, 1.0, 0.1)),
    );
    w.insert(
        panel,
        Velocity {
            linear: Vec3::ZERO,
            angular: Vec3::Y,
        },
    )
    .unwrap();
    if parented {
        for e in [post, panel] {
            w.insert(
                e,
                Parent {
                    entity: root.to_bits(),
                },
            )
            .unwrap();
        }
    }
    let hinge = w
        .spawn((Joint {
            body: post.to_bits(),
            other_anchor: Vec3::new(-1.5, 0.0, 0.0),
            axis: Vec3::Y,
            ..Joint::new(JOINT_REVOLUTE, panel.to_bits())
        },))
        .unwrap();
    run(&mut w, 60);
    (transform(&w, panel), w.get::<Joint>(hinge).unwrap().value)
}

#[test]
fn a_hinge_between_parented_bodies_reads_as_a_top_level_one() {
    let (free, child) = (swing(false), swing(true));
    assert!(free.1.abs() > 0.2, "the top-level door turned: {}", free.1);
    assert_eq!(child.0.position, free.0.position, "where each panel is");
    assert_eq!(
        child.0.quaternion, free.0.quaternion,
        "how each panel is turned"
    );
    assert_eq!(child.1, free.1, "each hinge's value");
}
