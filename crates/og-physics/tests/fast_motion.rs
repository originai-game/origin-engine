//! Bodies that go or turn far within a tick. og.RigidBody.ccd: a body with it
//! neither passes through what it meets nor is stopped by what it does not, at
//! any phase of the tick. Balls roll as fast as they go, and nothing trips on
//! the edges within a flat ground.

use crate::support::{at, rotated, run, spawn_body, spawn_static, transform, velocity, world};
use og_core::glam::{Vec2, Vec3};
use og_core::math::double::sin_cos;
use og_core::math::{cos, quat_from_axis_angle, sin};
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
fn a_ccd_ball_is_hit_by_a_plain_bat() {
    each(|profile, speed, phase, what| {
        let mut w = space(profile);
        let hit = spawn_body(&mut w, at(0.0, 0.0, 0.0), ccd(RigidBody::dynamic()), ball());
        let (e, ticks) = coming(&mut w, RigidBody::kinematic(), plate(), speed, phase);
        run(&mut w, ticks);
        assert!(x(&w, hit) > x(&w, e), "{what}: passed");
    });
}

/// A `ccd` ball that comes at `target`, which goes up at 20 m/s or stands, along ways that fall
/// at 10 to 80 degrees as seen from it: aimed `off` its place, turning at 40 rad/s. Calls back
/// with the world, the ball, the target and the ball's velocity as seen from the target.
fn shots(
    off: impl Fn(Vec3) -> Vec3,
    target: Collider,
    mut check: impl FnMut(&mut World, Entity, Entity, Vec3, &str),
) {
    each(|profile, speed, phase, what| {
        for (angle, rises) in [
            (10.0f32, 0.0),
            (25.0, 20.0),
            (45.0, 0.0),
            (65.0, 20.0),
            (80.0, 0.0),
        ] {
            let (sin, cos) = sin_cos((angle as f64).to_radians());
            let way = Vec3::new(cos as f32, -sin as f32, 0.0);
            let up = Vec3::Y * rises;
            let mut w = space(profile);
            let stands = spawn_body(&mut w, at(0.0, 0.0, 0.0), heavy(), target);
            let from = off(way) - way * (speed / 60.0 * (3.0 + phase));
            let e = spawn_body(
                &mut w,
                at(from.x, from.y, 0.0),
                ccd(RigidBody::dynamic()),
                ball(),
            );
            let going = |linear, angular| Velocity { linear, angular };
            w.insert(stands, going(up, Vec3::ZERO)).unwrap();
            w.insert(e, going(way * speed + up, Vec3::Z * 40.0))
                .unwrap();
            let what = format!("{what}, falling at {angle} degrees, risen at {rises} m/s");
            check(&mut w, e, stands, way * speed, &what);
        }
    });
}

#[test]
fn a_ccd_body_flies_by_what_it_misses() {
    for gap in [0.03, 0.1] {
        // Past the edge at (0.5, 0.5).
        let past =
            |way: Vec3| Vec3::new(0.5, 0.5, 0.0) + Vec3::new(-way.y, way.x, 0.0) * (0.1 + gap);
        shots(
            past,
            Collider::cuboid(Vec3::ONE),
            |w, e, stands, seen, what| {
                for _ in 0..8 {
                    w.step().unwrap();
                    let hits = w.pending_events::<CollisionStarted>().unwrap();
                    assert!(hits.is_empty(), "{what}, {gap} m off: told of a hit");
                }
                let v = velocity(w, e).linear - velocity(w, stands).linear;
                assert!(v.distance(seen) < 1e-2, "{what}, {gap} m off: now {v}");
            },
        );
    }
}

#[test]
fn a_ccd_ball_stops_at_what_it_meets_at_any_angle() {
    let wide = Collider::cuboid(Vec3::new(60.0, 0.04, 4.0));
    shots(
        |_| Vec3::Y * 0.12,
        wide,
        |w, e, stands, _, what| {
            for _ in 0..8 {
                w.step().unwrap();
                let over = transform(w, e).position.y - transform(w, stands).position.y;
                assert!(over > 0.11, "{what}: {over} m over the plate's middle");
            }
            let v = velocity(w, e).linear.y - velocity(w, stands).linear.y;
            assert!(v.abs() < 0.1, "{what}: thrown back at {v} m/s");
        },
    );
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

/// A flat height field of `columns` samples 0.5 m apart, its middle at `middle`.
fn heights(w: &mut World, p: &PhysicsSystem, columns: u32, middle: f32) {
    let long = (columns - 1) as f32 * 0.5;
    let field = HeightfieldDesc {
        columns,
        rows: 9,
        size: Vec2::new(long, 4.0),
        heights: vec![0.0; columns as usize * 9].into(),
        holes: None,
        stamps: Default::default(),
    };
    p.set_heightfield(9, field).unwrap();
    let ground = Collider {
        shape: SHAPE_HEIGHTFIELD,
        mesh: 9,
        friction: 0.0,
        ..Collider::default()
    };
    spawn_static(w, at(middle, 0.0, 0.0), ground);
}

/// Balls, boxes and capsules sent along flat `ground` go on as they went.
fn none_trips_on(ground: &str, profile: u32) {
    let smooth = |c| Collider { friction: 0.0, ..c };
    let slides = [
        ("ball", ball(), 0.1),
        ("box", Collider::cuboid(Vec3::splat(0.2)), 0.1),
        ("capsule", Collider::capsule(0.1, 0.2), 0.2),
    ];
    for (name, slider, half) in slides {
        for (speed, k) in [2.0, 10.0, 30.0]
            .iter()
            .flat_map(|s| (0..6).map(move |k| (*s, k)))
        {
            let settings = Physics {
                profile,
                ..Physics::default()
            };
            let (mut w, p) = world(settings, 1);
            match ground {
                // Its chunks meet 128 m from its start, 1 m ahead of the slider.
                "the chunks of a height field" => heights(&mut w, &p, 601, 24.0),
                "a 2D height field" => heights(&mut w, &p, 121, 28.0),
                "a 2D mesh" => {
                    // Not quite straight, or its outline would be one edge.
                    let x = |i: u32| i as f32 * 0.5;
                    let top = |i: u32| Vec3::new(x(i), (i % 2) as f32 * -1e-5, 0.0);
                    let bottom = |i: u32| Vec3::new(x(i), -1.0, 0.0);
                    let quad = |i: u32| [[i, 101 + i, i + 1], [i + 1, 101 + i, 102 + i]];
                    let mesh = MeshDesc {
                        positions: (0..101).map(top).chain((0..101).map(bottom)).collect(),
                        indices: (0..100).flat_map(quad).collect(),
                    };
                    p.set_mesh(7, mesh).unwrap();
                    spawn_static(&mut w, at(0.0, 0.0, 0.0), smooth(Collider::trimesh(7)));
                }
                "a 2D polyline" => {
                    let line = MeshDesc {
                        positions: (0..101).map(|i| Vec3::X * i as f32 * 0.5).collect(),
                        indices: (0..100).map(|i| [i, i + 1, i + 1]).collect(),
                    };
                    p.set_mesh(7, line).unwrap();
                    let line = Collider {
                        shape: SHAPE_POLYLINE,
                        ..Collider::trimesh(7)
                    };
                    spawn_static(&mut w, at(0.0, 0.0, 0.0), smooth(line));
                }
                _ => {
                    for i in 0..100 {
                        let tile = Collider::cuboid(Vec3::splat(0.5));
                        let place = at(i as f32 * 0.5 + 0.25, -0.25, 0.0);
                        spawn_static(&mut w, place, smooth(tile));
                    }
                }
            }
            let start = at(1.0 + speed / 60.0 * k as f32 / 6.0, half, 0.13);
            let body = RigidBody {
                lock: LOCK_ROTATION_X | LOCK_ROTATION_Y | LOCK_ROTATION_Z,
                ..RigidBody::dynamic()
            };
            let e = spawn_body(&mut w, start, body, smooth(slider));
            let going = Velocity {
                linear: Vec3::X * speed,
                ..Velocity::default()
            };
            w.insert(e, going).unwrap();
            for _ in 0..60 {
                w.step().unwrap();
                let y = transform(&w, e).position.y;
                let what = format!("a {name} at {speed} m/s on {ground}, start {k}");
                assert!((y - half).abs() < 1e-3, "{what}: at {y}");
                let v = velocity(&w, e).linear;
                assert!(v.distance(Vec3::X * speed) < 0.01, "{what}: now {v}");
            }
        }
    }
}

#[test]
fn nothing_trips_on_the_chunks_of_a_height_field() {
    none_trips_on("the chunks of a height field", PROFILE_3D);
}

#[test]
fn nothing_trips_on_a_2d_height_field() {
    none_trips_on("a 2D height field", PROFILE_2D);
}

#[test]
fn nothing_trips_on_a_2d_mesh() {
    none_trips_on("a 2D mesh", PROFILE_2D);
}

#[test]
fn nothing_trips_on_a_2d_polyline() {
    none_trips_on("a 2D polyline", PROFILE_2D);
}

#[test]
fn nothing_trips_on_a_row_of_2d_boxes() {
    none_trips_on("a row of 2D boxes", PROFILE_2D);
}

/// What the ground beside a box hides is no wall; what stands out of it is.
#[test]
fn a_step_in_a_row_of_2d_boxes_still_stops_and_a_ridge_still_holds() {
    let flat = Physics {
        profile: PROFILE_2D,
        ..Physics::default()
    };
    let tile = Collider::cuboid(Vec3::splat(1.0));
    let smooth = |c| Collider { friction: 0.0, ..c };
    let block = Collider::cuboid(Vec3::splat(0.2));
    for (name, slider, rise) in [
        ("ball", ball(), 0.15),
        ("box", block, 0.15),
        ("box", block, 0.005),
    ] {
        // Up a step: stopped. The same way down it: not.
        for (up, way) in [(true, 1.0), (false, -1.0)] {
            let (mut w, _) = world(flat, 1);
            spawn_static(&mut w, at(-0.5, -0.5, 0.0), smooth(tile));
            spawn_static(&mut w, at(-1.5, -0.5, 0.0), smooth(tile));
            spawn_static(&mut w, at(0.5, rise - 0.5, 0.0), smooth(tile));
            let start = if up {
                at(-0.5, 0.1, 0.0)
            } else {
                at(0.5, rise + 0.1, 0.0)
            };
            let body = RigidBody {
                lock: LOCK_ROTATION_Z,
                ..RigidBody::dynamic()
            };
            let e = spawn_body(&mut w, start, body, smooth(slider));
            let going = Velocity {
                linear: Vec3::X * way * 2.0,
                ..Velocity::default()
            };
            w.insert(e, going).unwrap();
            run(&mut w, 30);
            let x = transform(&w, e).position.x;
            let there = if up { x < -0.09 } else { x < -0.3 };
            assert!(there, "a {name} at a step of {rise}, up: {up}: at {x}");
        }
    }
    // A wall that rises from the row holds what only its foot is met by.
    let (mut w, _) = world(flat, 1);
    spawn_static(&mut w, at(-0.5, -0.5, 0.0), smooth(tile));
    spawn_static(&mut w, at(0.5, 0.0, 0.0), smooth(tile));
    let turn = quat_from_axis_angle(Vec3::Z, 0.3);
    let low = 0.1 * (cos(0.3) + sin(0.3));
    let held = RigidBody {
        lock: LOCK_ROTATION_Z,
        ..RigidBody::dynamic()
    };
    let slider = smooth(Collider::cuboid(Vec3::splat(0.2)));
    let e = spawn_body(&mut w, rotated(at(-0.5, low, 0.0), turn), held, slider);
    let going = Velocity {
        linear: Vec3::X * 2.0,
        ..Velocity::default()
    };
    w.insert(e, going).unwrap();
    run(&mut w, 30);
    let x = transform(&w, e).position.x;
    assert!(
        x < 0.005 - low,
        "a leaning box against the foot of a wall: at {x}"
    );
    // Two boxes leant together, their upper corners at the origin.
    for lean in [0.1f32, 0.5] {
        let (mut w, _) = world(flat, 1);
        for side in [-1.0, 1.0] {
            let turn = quat_from_axis_angle(Vec3::Z, -side * lean);
            let middle = turn * Vec3::new(side * 0.5, -0.5, 0.0);
            spawn_static(&mut w, rotated(Transform::at(middle), turn), tile);
        }
        let held = RigidBody {
            lock: LOCK_TRANSLATION_X,
            ..RigidBody::dynamic()
        };
        let e = spawn_body(&mut w, at(0.0, 0.1, 0.0), held, ball());
        run(&mut w, 60);
        let y = transform(&w, e).position.y;
        assert!(
            (y - 0.1).abs() < 2e-3,
            "a ball on a ridge of {lean}: at {y}"
        );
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
