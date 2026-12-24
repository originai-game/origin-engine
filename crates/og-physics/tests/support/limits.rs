//! Hinges with limits whose middle is an angle macOS and libm, which the web
//! has, take the sine or cosine of differently in the last bit. The
//! cross-target check hashes it on the host and on wasm32.
#![allow(dead_code)]

use super::{at, world};
use og_core::glam::Vec3;
use og_ecs::World;
use og_physics::*;

/// Limits (degrees) whose middle (what 2D takes it of) or half of it (3D) is
/// 62.5 or -62.5, each holding its arm away from where it would hang.
const LIMITS: [(f32, f32); 4] = [
    (-80.0, -45.0),
    (45.0, 80.0),
    (-150.0, -100.0),
    (100.0, 150.0),
];

/// Arms on hinges to the world, made outside their limits, and a weight
/// dropped on each.
pub fn build(profile: u32) -> (World, PhysicsSystem) {
    let (mut w, p) = world(
        Physics {
            profile,
            ..Physics::default()
        },
        3,
    );
    for (k, (min, max)) in LIMITS.into_iter().enumerate() {
        let pin = Vec3::new(k as f32 * 4.0, 5.0, 0.0);
        w.spawn((
            Transform::at(pin + Vec3::X * 0.8),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::new(1.5, 0.2, 0.2)),
            Joint {
                kind: JOINT_REVOLUTE,
                anchor: Vec3::X * -0.8,
                other_anchor: pin,
                axis: Vec3::Z,
                limits: true,
                min: min.to_radians(),
                max: max.to_radians(),
                ..Joint::default()
            },
        ))
        .unwrap();
        w.spawn((
            at(pin.x + 0.4, 8.0, 0.0),
            RigidBody::dynamic(),
            Collider::sphere(0.3),
        ))
        .unwrap();
    }
    (w, p)
}
