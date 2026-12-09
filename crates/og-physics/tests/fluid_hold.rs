//! A 2D fluid is held by every collider shape a 2D collider can have, as
//! og.Fluid2D says ("colliders still hold it"): a pixel terrain's open
//! polyline outlines hold a pour as a box floor does.

use crate::support;

use og_core::glam::{Vec2, Vec3};
use og_ecs::World;
use og_physics::destruction::terrain2d::{PixelTerrain, collider::chunk_polyline};
use og_physics::*;
use support::*;

/// 520 particles poured onto a floor between two box walls, floor top at
/// y 0; after 3 s, how many are above the floor and the lowest one's y.
fn pour(floor: impl FnOnce(&mut World, &PhysicsSystem)) -> (usize, f32) {
    let (mut w, ph) = world(
        Physics {
            profile: PROFILE_2D,
            ..Physics::default()
        },
        1,
    );
    floor(&mut w, &ph);
    for x in [-4.5, 4.5] {
        spawn_static(
            &mut w,
            at(x, 1.5, 0.0),
            Collider::cuboid(Vec3::new(1.0, 5.0, 1.0)),
        );
    }
    let fluid = w
        .spawn((
            at(0.0, 1.5, 0.0),
            Fluid2D {
                count: 520,
                size: Vec2::new(6.0, 1.4),
                radius: 0.2,
                viscosity: 1.2,
                ..Fluid2D::default()
            },
        ))
        .unwrap();
    run(&mut w, 180);
    let p = ph.fluid_particles(fluid).unwrap();
    let inside = p.iter().filter(|q| q.y > -0.05).count();
    let lowest = p.iter().map(|q| q.y).fold(f32::INFINITY, f32::min);
    (inside, lowest)
}

#[test]
fn a_pour_is_held_by_a_box_floor_and_by_pixel_terrain_outlines_alike() {
    let boxed = pour(|w, _| {
        spawn_static(
            w,
            at(0.0, -0.5, 0.0),
            Collider::cuboid(Vec3::new(8.0, 1.0, 1.0)),
        );
    });
    assert_eq!(
        boxed.0, 520,
        "a box floor holds every particle (lowest {})",
        boxed.1
    );
    // The same floor as a pixel terrain's two chunk outlines: open chains,
    // solid on their right, cut where the chunks meet.
    let outlined = pour(|w, ph| {
        let mut grid = PixelTerrain::new(64, 8, 32);
        for y in 0..8 {
            for x in 0..64 {
                grid.set(x, y, 1);
            }
        }
        for k in 0..2 {
            let mesh = chunk_polyline(&grid, k, 0.0, 0.125).unwrap();
            ph.set_polyline(200 + u64::from(k), mesh).unwrap();
            spawn_static(
                w,
                at(-4.0 + 4.0 * k as f32, -1.0, 0.0),
                Collider {
                    shape: SHAPE_POLYLINE,
                    mesh: 200 + u64::from(k),
                    ..Default::default()
                },
            );
        }
    });
    assert_eq!(
        outlined.0, 520,
        "outlines hold every particle (lowest {})",
        outlined.1
    );
    assert!(
        outlined.1 > -0.5,
        "none falls through: lowest {}",
        outlined.1
    );
}
