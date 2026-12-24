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
            let before = particles(&p, profile, e);
            run(&mut w, 1);
            let after = particles(&p, profile, e);
            let n = after.len() as f32;
            let moved = before.iter().zip(&after).map(|(a, b)| (*b - *a) * 60.0);
            let speed = (moved.map(Vec3::length_squared).sum::<f32>() / n).sqrt();
            let top = after.iter().map(|p| p.y).fold(0.0, f32::max);
            let case = format!("profile {profile}, {substeps} substeps");
            assert!(speed < 0.2, "{case}: {speed} m/s");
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
