//! Bodies that go or turn far within a tick. og.RigidBody.ccd: a body with it
//! neither passes through what it meets nor is stopped by what it does not, at
//! any phase of the tick. And balls, which roll as fast as they go.

use crate::support::{at, rotated, run, spawn_body, spawn_static, transform, velocity, world};
use og_core::glam::Vec3;
use og_core::math::quat_from_axis_angle;
use og_ecs::{Entity, World};
use og_physics::*;

/// Where in the tick the two meet matters: every case is met at all of these.
const PHASES: u32 = 20;

fn each(mut check: impl FnMut(u32, f32, f32, &str)) {
    for profile in [PROFILE_3D, PROFILE_2D] {
        for speed in [10.0, 60.0, 300.0] {
            for k in 0..PHASES {
                let phase = k as f32 / PHASES as f32;
                let what = format!("{profile}D at {speed} m/s, phase {phase}");
                check(profile, speed, phase, &what);
            }
        }
    }
}

fn space(profile: u32) -> World {
    let settings = Physics {
        profile,
        gravity: Vec3::ZERO,
        ..Physics::default()
    };
    world(settings, 1).0
}

fn ccd(body: RigidBody) -> RigidBody {
    RigidBody { ccd: true, ..body }
}

fn heavy() -> RigidBody {
    RigidBody {
        mass: 1000.0,
        ..RigidBody::dynamic()
    }
}

fn ball() -> Collider {
    Collider::sphere(0.1)
}

fn plate() -> Collider {
    Collider::cuboid(Vec3::new(0.02, 4.0, 4.0))
}

/// `body` coming along x at `speed`, to reach x = 0 after some ticks and
/// `phase` of one; and the ticks until it is well past.
fn coming(
    w: &mut World,
    body: RigidBody,
    shape: Collider,
    speed: f32,
    phase: f32,
) -> (Entity, u32) {
    let gap = 3.0 + speed / 60.0 * phase;
    let e = spawn_body(w, at(-gap, 0.0, 0.0), body, shape);
    let going = Velocity {
        linear: Vec3::X * speed,
        ..Velocity::default()
    };
    w.insert(e, going).unwrap();
    (e, (gap / speed * 60.0) as u32 + 7)
}

fn x(w: &World, e: Entity) -> f32 {
    transform(w, e).position.x
}

#[test]
fn two_ccd_bodies_meet() {
    each(|profile, speed, phase, what| {
        let mut w = space(profile);
        let stands = spawn_body(&mut w, at(0.0, 0.0, 0.0), ccd(heavy()), ball());
        let (e, ticks) = coming(&mut w, ccd(RigidBody::dynamic()), ball(), speed, phase);
        run(&mut w, ticks);
        assert!(x(&w, e) < x(&w, stands), "{what}: passed through");
    });
}

#[test]
fn a_ccd_bat_drives_the_ball_it_meets() {
    each(|profile, speed, phase, what| {
        for bat in [heavy(), RigidBody::kinematic()] {
            let mut w = space(profile);
            let hit = spawn_body(&mut w, at(0.0, 0.0, 0.0), RigidBody::dynamic(), ball());
            let (e, ticks) = coming(&mut w, ccd(bat), plate(), speed, phase);
            run(&mut w, ticks);
            assert!(x(&w, hit) > x(&w, e), "{what}, kind {}: passed", bat.kind);
            assert!(velocity(&w, hit).linear.x > 0.9 * speed, "{what}: not hit");
        }
    });
}

#[test]
fn a_ccd_rod_hits_what_it_turns_into() {
    each(|profile, speed, phase, what| {
        for body in [heavy(), RigidBody::kinematic()] {
            let mut w = space(profile);
            // 4 m long, turning about its middle by up to 30 degrees a tick.
            let spin = (speed / 2.0).min(31.0);
            let turn = quat_from_axis_angle(Vec3::Z, -0.3 - spin / 60.0 * phase);
            let start = rotated(at(0.0, 0.0, 0.0), turn);
            let rod = Collider::cuboid(Vec3::new(4.0, 0.05, 0.4));
            let e = spawn_body(&mut w, start, ccd(body), rod);
            let turning = Velocity {
                angular: Vec3::Z * spin,
                ..Velocity::default()
            };
            w.insert(e, turning).unwrap();
            // By its tip. Until this end is past, the other not yet there.
            let hit = spawn_body(&mut w, at(1.97, 0.0, 0.0), RigidBody::dynamic(), ball());
            run(&mut w, (0.6 / spin * 60.0) as u32 + 2);
            let v = velocity(&w, hit).linear.length();
            assert!(v > spin, "{what}, kind {}: left at {v} m/s", body.kind);
        }
    });
}

#[test]
fn ccd_on_a_ball_loses_no_hit_by_a_plain_bat() {
    each(|profile, speed, phase, what| {
        let driven = [RigidBody::dynamic(), ccd(RigidBody::dynamic())].map(|body| {
            let mut w = space(profile);
            let hit = spawn_body(&mut w, at(0.0, 0.0, 0.0), body, ball());
            let (e, ticks) = coming(&mut w, RigidBody::kinematic(), plate(), speed, phase);
            run(&mut w, ticks);
            x(&w, hit) > x(&w, e)
        });
        assert!(driven[1] || !driven[0], "{what}: driven only without ccd");
    });
}

#[test]
fn a_ccd_body_flies_by_what_it_misses() {
    each(|profile, speed, phase, what| {
        let mut w = space(profile);
        let wall = Collider::cuboid(Vec3::new(0.5, 4.0, 4.0));
        spawn_body(&mut w, at(0.0, 0.0, 0.0), heavy(), wall);
        let (e, ticks) = coming(&mut w, ccd(RigidBody::dynamic()), ball(), speed, phase);
        // 3 cm over the wall's edge.
        let from = transform(&w, e).position;
        w.insert(e, at(from.x, 2.13, 0.0)).unwrap();
        run(&mut w, ticks);
        let v = velocity(&w, e).linear;
        assert!(v.distance(Vec3::X * speed) < 1e-2, "{what}: now {v}");
    });
}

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
