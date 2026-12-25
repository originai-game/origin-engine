//! Bodies that go far within a tick: balls, which roll as fast as they go.

use crate::support::{at, run, spawn_body, spawn_static, velocity, world};
use og_core::glam::Vec3;
use og_physics::*;

#[test]
fn a_ball_rolls_on_however_fast_it_turns() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        for (radius, speed) in [(0.11, 10.0), (0.03, 3.0), (0.35, 30.0)] {
            let settings = Physics {
                profile,
                ..Physics::default()
            };
            let (mut w, _p) = world(settings, 1);
            let ground = Collider::cuboid(Vec3::new(400.0, 1.0, 40.0));
            spawn_static(&mut w, at(0.0, -0.5, 0.0), ground);
            let shape = Collider::sphere(radius);
            let e = spawn_body(&mut w, at(0.0, radius, 0.0), RigidBody::dynamic(), shape);
            let rolling = Velocity {
                linear: Vec3::X * speed,
                angular: Vec3::Z * -speed / radius,
            };
            w.insert(e, rolling).unwrap();
            run(&mut w, 180);
            let v = velocity(&w, e).linear.x;
            let what = format!("{profile}D ball of {radius} m at {speed} m/s");
            assert!(v > 0.9 * speed && v <= speed, "{what}: {v} m/s after 3 s");
        }
    }
}
