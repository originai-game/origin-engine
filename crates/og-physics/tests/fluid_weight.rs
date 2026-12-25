//! A particle fluid comes to rest, weighs on a body as its volume does, in
//! the unit of og.Collider.density, however finely it is cut into particles,
//! and floats what is lighter than it.

use crate::support;

use og_core::glam::{Vec2, Vec3};
use og_ecs::{Entity, World};
use og_physics::*;
use support::*;

/// The force (N) of `count` particles of `radius` and `density`, at rest in
/// a basin 2 m wide on a plate too heavy to be moved by them.
fn weight(profile: u32, count: u32, radius: f32, density: f32) -> f32 {
    const PLATE: f32 = 1e6;
    let (mut w, _p) = world(
        Physics {
            profile,
            ..Physics::default()
        },
        1,
    );
    let plate = spawn_body(
        &mut w,
        at(0.0, -0.5, 0.0),
        RigidBody {
            mass: PLATE,
            gravity_scale: 0.0,
            ..RigidBody::dynamic()
        },
        Collider::cuboid(Vec3::new(6.0, 1.0, 6.0)),
    );
    let place = at(0.0, 1.0, 0.0);
    if profile == PROFILE_3D {
        let fluid = Fluid3D {
            count,
            size: Vec3::new(2.0, 1.0, 2.0),
            bounds: Vec3::new(2.0, 0.0, 2.0),
            radius,
            density,
            ..Fluid3D::default()
        };
        w.spawn((place, fluid)).unwrap();
    } else {
        let fluid = Fluid2D {
            count,
            size: Vec2::new(2.0, 1.0),
            bounds: Vec2::new(2.0, 0.0),
            radius,
            density,
            ..Fluid2D::default()
        };
        w.spawn((place, fluid)).unwrap();
    }
    run(&mut w, 240);
    let before = velocity(&w, plate).linear.y;
    run(&mut w, 240);
    (before - velocity(&w, plate).linear.y) * PLATE / 4.0
}

#[test]
fn a_fluid_weighs_what_its_volume_does_however_fine_its_particles() {
    // At the default restDensity, 2, a particle holds 0.3036 radius³ in 3D and
    // 0.3814 radius² in 2D: the lattice over which the poly6 sum is 2.
    for (profile, held, fine, coarse) in [
        (PROFILE_3D, 2.428, (1000, 0.2), (296, 0.3)),
        (PROFILE_2D, 1.717, (450, 0.1), (200, 0.15)),
    ] {
        for (count, radius) in [fine, coarse] {
            for density in [1.0, 3.0] {
                let expected = held * density * 9.81;
                let n = weight(profile, count, radius, density);
                assert!(
                    (n - expected).abs() < 0.1 * expected,
                    "profile {profile}, {count} of {radius} m at {density}: {n} N, not {expected}"
                );
            }
        }
    }
}

/// 1.2 m of default fluid in a basin 2 m wide on the floor.
fn pool(profile: u32, substeps: u32) -> (World, PhysicsSystem, Entity) {
    let (mut w, p) = world(
        Physics {
            profile,
            ..Physics::default()
        },
        1,
    );
    let floor = Collider::cuboid(Vec3::new(30.0, 1.0, 30.0));
    spawn_static(&mut w, at(0.0, -0.5, 0.0), floor);
    let place = at(0.0, 0.6, 0.0);
    let e = if profile == PROFILE_3D {
        let fluid = Fluid3D {
            count: 1900,
            size: Vec3::new(2.0, 1.2, 2.0),
            bounds: Vec3::new(2.0, 0.0, 2.0),
            substeps,
            ..Fluid3D::default()
        };
        w.spawn((place, fluid))
    } else {
        let fluid = Fluid2D {
            count: 190,
            size: Vec2::new(2.0, 1.2),
            bounds: Vec2::new(2.0, 0.0),
            substeps,
            ..Fluid2D::default()
        };
        w.spawn((place, fluid))
    };
    (w, p, e.unwrap())
}

fn particles(p: &PhysicsSystem, profile: u32, e: Entity) -> Vec<Vec3> {
    if profile == PROFILE_3D {
        return p.fluid3d_particles(e).unwrap();
    }
    let flat = p.fluid_particles(e).unwrap();
    flat.iter().map(|p| p.extend(0.0)).collect()
}

/// A step that corrects the pressure too far feeds the fluid energy: it
/// boils for ever, the harder the more substeps it takes.
#[test]
fn a_fluid_left_alone_comes_to_rest() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        for substeps in [1, 2, 8] {
            let (mut w, p, e) = pool(profile, substeps);
            run(&mut w, 300);
            // Over a second: a single tick's reading wavers by half.
            let (mut speed, mut after) = (0.0, particles(&p, profile, e));
            for _ in 0..60 {
                run(&mut w, 1);
                let before = std::mem::replace(&mut after, particles(&p, profile, e));
                let moved = before.iter().zip(&after).map(|(a, b)| (*b - *a) * 60.0);
                let squares = moved.map(Vec3::length_squared).sum::<f32>();
                speed += (squares / after.len() as f32).sqrt() / 60.0;
            }
            let top = after.iter().map(|p| p.y).fold(0.0, f32::max);
            let case = format!("profile {profile}, {substeps} substeps");
            // At 8 substeps one start in 24 still stirs at 0.2 m/s; a fluid
            // that boils does at 2 and more.
            assert!(speed < 0.3, "{case}: {speed} m/s");
            assert!((1.0..1.4).contains(&top), "{case}: up to {top} m");
        }
    }
}

/// Dropped into the pool, however light against the particles that meet it.
#[test]
fn boxes_stay_in_a_fluid_the_lighter_the_higher() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let mut above = f32::INFINITY;
        for density in [0.05, 0.3, 0.8, 2.0] {
            let (mut w, _p, _) = pool(profile, 2);
            // The fluid's bounds hold no body: a rim a little above the
            // surface keeps one that drifts, not one that is thrown.
            for side in [-1.5, 1.5] {
                let rim = Collider::cuboid(Vec3::new(1.0, 1.5, 4.0));
                spawn_static(&mut w, at(side, 0.75, 0.0), rim);
                if profile == PROFILE_3D {
                    let rim = Collider::cuboid(Vec3::new(4.0, 1.5, 1.0));
                    spawn_static(&mut w, at(0.0, 0.75, side), rim);
                }
            }
            let body = Collider {
                density,
                ..Collider::cuboid(Vec3::splat(0.5))
            };
            let e = spawn_body(&mut w, at(0.0, 2.0, 0.0), RigidBody::dynamic(), body);
            let mut y = 0.0;
            for tick in 0..600 {
                run(&mut w, 1);
                let p = transform(&w, e).position;
                let inside = p.x.abs() < 1.2 && p.z.abs() < 1.2 && p.y < 2.1;
                assert!(
                    inside,
                    "profile {profile}, density {density}: {p} at {tick}"
                );
                y = p.y;
            }
            assert!(y < above, "profile {profile}, density {density}: {y} m");
            above = y;
        }
        assert!(above < 0.5, "profile {profile}: the heaviest floats");
    }
}

/// Held under, a body is pushed up by the weight of what it displaces. The
/// particles are a tenth of its size: coarser ones fit about it by whole
/// layers, and the push jumps with them.
#[test]
fn a_fluid_lifts_a_body_by_what_it_displaces() {
    const HELD: f32 = 1e6;
    let ball = Collider {
        shape: SHAPE_SPHERE,
        radius: 0.3,
        ..Collider::default()
    };
    for (body, area) in [(ball, 0.2827), (Collider::cuboid(Vec3::splat(0.5)), 0.25)] {
        let (mut w, _p) = world(
            Physics {
                profile: PROFILE_2D,
                ..Physics::default()
            },
            1,
        );
        let floor = Collider::cuboid(Vec3::new(6.0, 1.0, 1.0));
        spawn_static(&mut w, at(0.0, -0.5, 0.0), floor);
        let held = RigidBody {
            mass: HELD,
            gravity_scale: 0.0,
            ..RigidBody::dynamic()
        };
        let e = spawn_body(&mut w, at(0.0, 0.7, 0.0), held, body);
        let fluid = Fluid2D {
            count: 720,
            size: Vec2::new(2.0, 1.5),
            bounds: Vec2::new(2.0, 0.0),
            radius: 0.1,
            ..Fluid2D::default()
        };
        w.spawn((at(0.0, 0.75, 0.0), fluid)).unwrap();
        run(&mut w, 300);
        let before = velocity(&w, e).linear.y;
        run(&mut w, 120);
        let up = (velocity(&w, e).linear.y - before) * HELD / 2.0;
        let share = up / (area * 9.81);
        assert!((0.8..1.2).contains(&share), "area {area}: {share}");
    }
}

/// How far the layer of `r` m particles nearest it stands off what `off`
/// measures from, over a second; those `off` gives none are not asked.
fn stands_off(
    w: &mut World,
    p: &PhysicsSystem,
    e: Entity,
    r: f32,
    off: impl Fn(Vec2) -> Option<f32>,
) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    for _ in 0..60 {
        run(w, 1);
        let all = p.fluid_particles(e).unwrap();
        for d in all.into_iter().filter_map(&off).filter(|d| *d < 0.45 * r) {
            sum += d;
            n += 1.0;
        }
    }
    sum / n
}

/// Boxes side by side or overlapping, outlines that meet end to end, and a
/// container's side level with a floor are one surface to the fluid on it; a
/// wall that meets the floor is another.
#[test]
fn a_floor_in_pieces_bears_a_fluid_as_a_whole_one_does() {
    const R: f32 = 0.2;
    let off = |pieces: &[(f32, f32)], outlined: bool, bounds: Vec2, side: bool| {
        let (mut w, p) = world(
            Physics {
                profile: PROFILE_2D,
                ..Physics::default()
            },
            1,
        );
        for (k, &(a, b)) in pieces.iter().enumerate() {
            let mesh = 100 + k as u64;
            let (centre, collider) = if outlined {
                let line = PolylineDesc {
                    positions: vec![Vec3::new(a, 0.0, 0.0), Vec3::new(b, 0.0, 0.0)],
                    segments: vec![[0, 1]],
                };
                p.set_polyline(mesh, line).unwrap();
                let shape = SHAPE_POLYLINE;
                let outline = Collider {
                    shape,
                    mesh,
                    ..Collider::default()
                };
                (at(0.0, 0.0, 0.0), outline)
            } else {
                let size = Vec3::new(b - a, 1.0, 1.0);
                (at((a + b) * 0.5, -0.5, 0.0), Collider::cuboid(size))
            };
            spawn_static(&mut w, centre, collider);
        }
        if side {
            for x in [-1.5, 1.5] {
                let wall = Collider::cuboid(Vec3::new(1.0, 6.0, 1.0));
                spawn_static(&mut w, at(x, 2.0, 0.0), wall);
            }
        }
        let fluid = Fluid2D {
            count: 157,
            size: Vec2::new(1.9, 1.2),
            bounds,
            radius: R,
            ..Fluid2D::default()
        };
        let e = w.spawn((at(0.0, 2.0, 0.0), fluid)).unwrap();
        run(&mut w, 420);
        let floor = stands_off(&mut w, &p, e, R, |p| Some(p.y));
        let wall = stands_off(&mut w, &p, e, R, |p| (p.y < 0.5).then_some(1.0 - p.x.abs()));
        (floor, wall)
    };
    let open = Vec2::new(2.0, 0.0);
    let (whole, by_side) = off(&[(-3.0, 3.0)], false, open, false);
    for (case, (floor, wall)) in [
        (
            "side by side",
            off(&[(-3.0, 0.1), (0.1, 3.0)], false, open, false),
        ),
        (
            "overlapping",
            off(&[(-3.0, 0.6), (-0.6, 3.0)], false, open, false),
        ),
        (
            "outlines",
            off(&[(-3.0, -0.4), (-0.4, 0.3), (0.3, 3.0)], true, open, false),
        ),
        (
            "level bounds",
            off(&[(-3.0, 3.0)], false, Vec2::new(2.0, 4.0), false),
        ),
        ("box walls", off(&[(-3.0, 3.0)], false, Vec2::ZERO, true)),
    ] {
        let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.08;
        assert!(
            near(floor, whole),
            "{case}: {floor} m off the floor, {whole} off a whole one"
        );
        assert!(
            near(wall, by_side),
            "{case}: {wall} m off the wall, {by_side}"
        );
    }
}

/// A plate 5 mm thick between two halves of a fluid.
#[test]
fn a_fluid_does_not_push_through_a_thin_plate() {
    const R: f32 = 0.2;
    let off = |both: bool| {
        let (mut w, p) = world(
            Physics {
                profile: PROFILE_2D,
                ..Physics::default()
            },
            1,
        );
        let floor = Collider::cuboid(Vec3::new(8.0, 1.0, 1.0));
        spawn_static(&mut w, at(0.0, -0.5, 0.0), floor);
        for x in [-1.5, 1.5] {
            let wall = Collider::cuboid(Vec3::new(1.0, 6.0, 1.0));
            spawn_static(&mut w, at(x, 2.0, 0.0), wall);
        }
        let plate = Collider::cuboid(Vec3::new(0.005, 4.0, 1.0));
        spawn_static(&mut w, at(0.0, 2.0, 0.0), plate);
        let half = Fluid2D {
            count: 58,
            size: Vec2::new(0.9, 1.0),
            radius: R,
            group: 1,
            ..Fluid2D::default()
        };
        let e = w.spawn((at(-0.5, 0.6, 0.0), half)).unwrap();
        if both {
            w.spawn((at(0.5, 0.6, 0.0), half)).unwrap();
        }
        run(&mut w, 420);
        stands_off(&mut w, &p, e, R, |p| (p.y < 0.6).then_some(-0.0025 - p.x))
    };
    let (alone, both) = (off(false), off(true));
    assert!(
        (both / alone - 1.0).abs() < 0.08,
        "{both} m off it with fluid behind, {alone} without"
    );
}

/// Pressed between a heavy box and a floor of outlines with nothing under it,
/// a particle pushed out of the one is not pushed through the other.
#[test]
fn a_fluid_pressed_onto_a_thin_floor_stays_above_it() {
    let (mut w, p) = world(
        Physics {
            profile: PROFILE_2D,
            ..Physics::default()
        },
        1,
    );
    for x in [-1.5, 1.5] {
        let wall = Collider::cuboid(Vec3::new(1.0, 200.0, 1.0));
        spawn_static(&mut w, at(x, 99.0, 0.0), wall);
    }
    for k in 0..4u64 {
        let a = -1.1 + 0.55 * k as f32;
        let line = PolylineDesc {
            positions: vec![Vec3::new(a, 0.0, 0.0), Vec3::new(a + 0.55, 0.0, 0.0)],
            segments: vec![[0, 1]],
        };
        p.set_polyline(200 + k, line).unwrap();
        let floor = Collider {
            shape: SHAPE_POLYLINE,
            mesh: 200 + k,
            ..Collider::default()
        };
        spawn_static(&mut w, at(0.0, 0.0, 0.0), floor);
    }
    let fluid = Fluid2D {
        count: 377,
        size: Vec2::new(1.8, 0.8),
        radius: 0.1,
        ..Fluid2D::default()
    };
    let e = w.spawn((at(0.0, 0.45, 0.0), fluid)).unwrap();
    run(&mut w, 30);
    let heavy = Collider {
        density: 50.0,
        ..Collider::cuboid(Vec3::new(0.8, 0.5, 0.8))
    };
    let falling = Velocity {
        linear: Vec3::new(0.0, -20.0, 0.0),
        ..Velocity::default()
    };
    w.spawn((at(0.0, 2.0, 0.0), RigidBody::dynamic(), heavy, falling))
        .unwrap();
    run(&mut w, 300);
    let through = p.fluid_particles(e).unwrap();
    let through = through.iter().filter(|p| p.y < 0.0).count();
    assert_eq!(through, 0, "of 377");
}
