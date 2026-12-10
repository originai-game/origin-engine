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

/// The scalloped floor of fill2d circles a pixel terrain is built of, as
/// its two chunk outlines (tolerance 0.5), in `profile`: 520 particles
/// poured between box walls; after 6 s, how many are still between the
/// walls above the floor, and the highest one's y.
fn pour_on_terrain(profile: u32) -> (usize, f32) {
    let (mut w, ph) = world(
        Physics {
            profile,
            ..Physics::default()
        },
        1,
    );
    let mut grid = PixelTerrain::new(64, 8, 32);
    for k in 0..16 {
        grid.circle(0.8 + 4.0 * k as f32, 4.0, 4.0, 2);
    }
    for k in 0..2 {
        let mesh = chunk_polyline(&grid, k, 0.5, 0.125).unwrap();
        ph.set_polyline(300 + u64::from(k), mesh).unwrap();
        spawn_static(
            &mut w,
            at(-4.0 + 4.0 * k as f32, -1.0, 0.0),
            Collider {
                shape: SHAPE_POLYLINE,
                mesh: 300 + u64::from(k),
                ..Default::default()
            },
        );
    }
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
    run(&mut w, 360);
    let p = ph.fluid_particles(fluid).unwrap();
    let held = p.iter().filter(|q| q.x.abs() < 4.0 && q.y > -0.25).count();
    let highest = p.iter().map(|q| q.y).fold(f32::NEG_INFINITY, f32::max);
    (held, highest)
}

/// A 2D fluid in the 3D profile is held by a polyline (a curve there, which
/// a ray meets only by chance) as in the 2D profile.
#[test]
fn a_pool_on_pixel_terrain_outlines_is_held_in_both_profiles() {
    for (name, profile) in [("2D", PROFILE_2D), ("3D", PROFILE_3D)] {
        let (held, highest) = pour_on_terrain(profile);
        assert_eq!(held, 520, "{name}: every particle stays in the pool");
        assert!(
            highest < 4.0,
            "{name}: none is thrown over the walls: highest {highest}"
        );
    }
}

/// Ambient wind (og.Wind) pushes cloth, ropes and air-drag bodies, never a
/// 2D fluid pool out of its basin.
#[test]
fn a_pool_under_strong_wind_stays_in_its_basin() {
    let (inside, lowest) = pour(|w, ph| {
        ph.set_air(og_env::air::Air {
            wind: Vec3::new(15.0, 0.0, 0.0),
            ..Default::default()
        });
        spawn_static(
            w,
            at(0.0, -0.5, 0.0),
            Collider::cuboid(Vec3::new(10.0, 1.0, 1.0)),
        );
    });
    assert_eq!(inside, 520, "wind must not eject particles from the basin");
    assert!(
        lowest > -0.05,
        "lowest particle stayed above floor: {lowest}"
    );
}

/// Despawning one body of a touching pair emits CollisionEnded for the survivor;
/// despawning both leaves no observer and emits none.
#[test]
fn despawning_both_colliding_bodies_emits_no_collision_ended() {
    let run_case = |despawn_both: bool| -> usize {
        let (mut w, _ph) = world(
            Physics {
                profile: PROFILE_2D,
                ..Physics::default()
            },
            1,
        );
        let floor = spawn_static(
            &mut w,
            at(0.0, -0.5, 0.0),
            Collider::cuboid(Vec3::new(10.0, 1.0, 1.0)),
        );
        let box_e = w
            .spawn((
                at(0.0, 0.5, 0.0),
                RigidBody::dynamic(),
                Collider::cuboid(Vec3::new(1.0, 1.0, 1.0)),
                Velocity::default(),
            ))
            .unwrap();
        run(&mut w, 10);
        w.despawn(box_e).unwrap();
        if despawn_both {
            w.despawn(floor).unwrap();
        }
        run(&mut w, 1);
        w.pending_events::<CollisionEnded>().unwrap().len()
    };
    assert_eq!(
        run_case(false),
        1,
        "surviving floor observes CollisionEnded"
    );
    assert_eq!(run_case(true), 0, "despawning both emits no CollisionEnded");
}
