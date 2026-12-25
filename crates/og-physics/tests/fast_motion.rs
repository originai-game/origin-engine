//! Bodies that go or turn far within a tick. Balls roll as fast as they go,
//! nothing trips on the edges within a flat ground, and nothing tumbles
//! through a thin plate.

use crate::support::{at, run, spawn_body, spawn_static, transform, velocity, world};
use og_core::glam::{Vec2, Vec3};
use og_core::math::{cos, sin};
use og_ecs::World;
use og_physics::*;

fn space(profile: u32) -> World {
    let settings = Physics {
        profile,
        gravity: Vec3::ZERO,
        ..Physics::default()
    };
    world(settings, 1).0
}

fn ball() -> Collider {
    Collider::sphere(0.1)
}

#[test]
fn what_tumbles_stops_at_a_thin_plate() {
    let shapes = [
        ("cylinder", Collider::cylinder(0.05, 0.2)),
        ("box", Collider::cuboid(Vec3::new(0.1, 0.2, 0.1))),
    ];
    for (name, shape) in shapes {
        for speed in [60.0, 200.0] {
            for k in 0..100 {
                let phase = k as f32 / 100.0;
                let mut w = space(PROFILE_3D);
                let plate = Collider::cuboid(Vec3::new(20.0, 0.04, 20.0));
                spawn_static(&mut w, at(0.0, 0.0, 0.0), plate);
                let start = at(0.0, 3.0 + speed / 60.0 * phase, 0.0);
                let e = spawn_body(&mut w, start, RigidBody::dynamic(), shape);
                let falling = Velocity {
                    linear: Vec3::Y * -speed,
                    angular: Vec3::Z * 40.0,
                };
                w.insert(e, falling).unwrap();
                run(&mut w, 15);
                let y = transform(&w, e).position.y;
                assert!(y > 0.0, "{name} at {speed} m/s, phase {phase}: at {y}");
            }
        }
    }
}

/// 60 by 4 m of flat ground in triangles of half a metre, `up` looking up.
fn triangles(up: bool) -> MeshDesc {
    let row = 9;
    let corner = |i: u32| Vec3::new((i / row) as f32 * 0.5, 0.0, (i % row) as f32 * 0.5 - 2.0);
    let mut indices = Vec::new();
    for a in (0..120 * row).filter(|a| a % row < row - 1) {
        let (b, c, d) = (a + 1, a + row, a + row + 1);
        for [i, j, k] in [[a, b, c], [b, d, c]] {
            indices.push(if up { [i, j, k] } else { [i, k, j] });
        }
    }
    MeshDesc {
        positions: (0..121 * row).map(corner).collect(),
        indices,
    }
}

#[test]
fn nothing_trips_on_the_edges_within_a_flat_ground() {
    let field = HeightfieldDesc {
        columns: 121,
        rows: 9,
        size: Vec2::new(60.0, 4.0),
        heights: vec![0.0; 121 * 9].into(),
        holes: None,
        stamps: Default::default(),
    };
    let grounds = [
        ("a mesh", Collider::trimesh(7), 0.0),
        ("a mesh from behind", Collider::trimesh(8), 0.0),
        (
            "a height field",
            Collider {
                shape: SHAPE_HEIGHTFIELD,
                mesh: 9,
                ..Collider::default()
            },
            30.0,
        ),
    ];
    let slides = [
        ("ball", ball(), 0.1),
        ("box", Collider::cuboid(Vec3::splat(0.2)), 0.1),
        ("cylinder", Collider::cylinder(0.1, 0.2), 0.1),
    ];
    for (ground, shape, middle) in grounds {
        for (name, slider, half) in slides {
            for speed in [2.0, 10.0, 40.0] {
                let (mut w, p) = world(Physics::default(), 1);
                p.set_mesh(7, triangles(true)).unwrap();
                p.set_mesh(8, triangles(false)).unwrap();
                p.set_heightfield(9, field.clone()).unwrap();
                let smooth = |c| Collider { friction: 0.0, ..c };
                spawn_static(&mut w, at(middle, 0.0, 0.0), smooth(shape));
                let start = at(1.0, half, 0.13);
                let e = spawn_body(&mut w, start, RigidBody::dynamic(), smooth(slider));
                let going = Velocity {
                    linear: Vec3::X * speed,
                    ..Velocity::default()
                };
                w.insert(e, going).unwrap();
                for _ in 0..60 {
                    w.step().unwrap();
                    let y = transform(&w, e).position.y;
                    let what = format!("a {name} at {speed} m/s on {ground}");
                    assert!((y - half).abs() < 1e-3, "{what}: at {y}");
                    let v = velocity(&w, e).linear;
                    assert!(v.distance(Vec3::X * speed) < 0.01, "{what}: now {v}");
                }
            }
        }
    }
}

/// Bodies of `shape` sent at 16 by 16 m of ground from 40 places, up from
/// below it or down from above: none gets through.
fn none_passes(name: &str, shape: Collider, speed: f32, up: bool, height: fn(f32, f32) -> f32) {
    let across = |i: usize| i as f32 * 0.5 - 8.0;
    let heights = (0..33 * 33).map(|i| height(across(i % 33), across(i / 33)));
    let field = HeightfieldDesc {
        columns: 33,
        rows: 33,
        size: Vec2::splat(16.0),
        heights: heights.collect(),
        holes: None,
        stamps: Default::default(),
    };
    let ground = Collider {
        shape: SHAPE_HEIGHTFIELD,
        mesh: 9,
        ..Collider::default()
    };
    let side = if up { -1.0 } else { 1.0 };
    for k in 0..40 {
        let k = k as f32;
        let weightless = Physics {
            gravity: Vec3::ZERO,
            ..Physics::default()
        };
        let (mut w, p) = world(weightless, 1);
        p.set_heightfield(9, field.clone()).unwrap();
        spawn_static(&mut w, at(0.0, 0.0, 0.0), ground);
        let away = side * (1.1 + speed / 60.0 * k / 40.0);
        let start = at(k * 0.071 - 1.4, away, k * 0.043 - 0.8);
        let e = spawn_body(&mut w, start, RigidBody::dynamic(), shape);
        let going = Velocity {
            linear: Vec3::Y * -side * speed,
            ..Velocity::default()
        };
        w.insert(e, going).unwrap();
        for _ in 0..90 {
            w.step().unwrap();
            let q = transform(&w, e).position;
            let beyond = (height(q.x, q.z) - q.y) * side;
            let over = q.x.abs() < 7.0 && q.z.abs() < 7.0;
            assert!(
                !over || beyond < 0.5,
                "{name} at {speed} m/s from {start:?}: at {q}"
            );
        }
    }
}

#[test]
fn a_height_field_is_solid_from_both_sides() {
    let hills = |x: f32, z: f32| 0.3 * sin(x * 1.3) * cos(z * 1.1);
    let slab = Collider::cuboid(Vec3::new(1.6, 0.2, 1.6));
    for speed in [2.0, 30.0, 100.0] {
        for (name, shape) in [("ball", ball()), ("slab", slab)] {
            for up in [true, false] {
                none_passes(name, shape, speed, up, |_, _| 0.0);
                none_passes(name, shape, speed, up, hills);
            }
        }
    }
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
            let what = format!("{profile}D ball of {radius} m at {speed} m/s");
            for _ in 0..180 {
                w.step().unwrap();
                let y = transform(&w, e).position.y;
                assert!((y - radius).abs() < 1e-3, "{what}: {y} m up");
            }
            let v = velocity(&w, e).linear.x;
            assert!(
                (v - speed).abs() < 0.01 * speed,
                "{what}: {v} m/s after 3 s"
            );
        }
    }
}
