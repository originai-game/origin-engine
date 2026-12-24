//! A particle fluid weighs on a body as its volume does, in the unit of
//! og.Collider.density, however finely it is cut into particles.

use crate::support;

use og_core::glam::{Vec2, Vec3};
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
