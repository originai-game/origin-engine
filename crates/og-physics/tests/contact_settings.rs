//! og.Physics.contactStiffness and og.Collider.contactSkin: how deep contacts
//! give and how far off they hold, set and changed while the world runs.

use crate::support::{
    at, floor, rotated, run, spawn_body, spawn_static, transform, velocity, world,
};
use og_core::glam::Vec3;
use og_core::math::quat_from_axis_angle;
use og_ecs::{Entity, World};
use og_physics::*;

const PROFILES: [u32; 2] = [PROFILE_3D, PROFILE_2D];

fn cube(skin: f32) -> Collider {
    Collider {
        contact_skin: skin,
        ..Collider::cuboid(Vec3::ONE)
    }
}

fn settings(profile: u32) -> Physics {
    Physics {
        profile,
        ..Physics::default()
    }
}

/// How far under where it was put (m) `e` stands.
fn sunk(w: &World, e: Entity, y: f32) -> f32 {
    y - transform(w, e).position.y
}

#[test]
fn stiffer_contacts_hold_a_tower_higher() {
    for profile in PROFILES {
        let (mut w, _p) = world(settings(profile), 1);
        floor(&mut w);
        let mut top = None;
        for i in 0..12 {
            let place = at(0.0, 0.5 + i as f32, 0.0);
            top = Some(spawn_body(&mut w, place, RigidBody::dynamic(), cube(0.0)));
        }
        let top = top.unwrap();
        run(&mut w, 600);
        let soft = sunk(&w, top, 11.5);
        w.resource_mut::<Physics>().unwrap().contact_stiffness = 45.0;
        run(&mut w, 600);
        let stiff = sunk(&w, top, 11.5);
        // The give goes with the square of the frequency: 1 / 2.25.
        assert!(
            stiff > 0.0 && stiff < 0.6 * soft,
            "{profile}D: sank {soft} m at 30 Hz, {stiff} m at 45"
        );
    }
}

#[test]
fn skins_hold_bodies_off_each_other_by_their_sum() {
    for profile in PROFILES {
        let (mut w, _p) = world(settings(profile), 1);
        floor(&mut w);
        let low = spawn_body(&mut w, at(0.0, 0.52, 0.0), RigidBody::dynamic(), cube(0.01));
        let top = spawn_body(&mut w, at(0.0, 1.55, 0.0), RigidBody::dynamic(), cube(0.02));
        run(&mut w, 300);
        let gaps = [-sunk(&w, low, 0.5), -sunk(&w, top, 1.5)];
        assert!((gaps[0] - 0.01).abs() < 2e-3, "{profile}D: {gaps:?}");
        assert!((gaps[1] - 0.04).abs() < 3e-3, "{profile}D: {gaps:?}");
        assert_eq!(velocity(&w, top), Velocity::default(), "{profile}D: rests");
    }
}

#[test]
fn a_skin_changed_at_run_time_moves_what_rests_on_it() {
    for profile in PROFILES {
        for asleep in [false, true] {
            let physics = Physics {
                sleep_ticks: if asleep { 20 } else { 0 },
                ..settings(profile)
            };
            let (mut w, _p) = world(physics, 1);
            let ground = floor(&mut w);
            let place = at(0.0, 0.5, 0.0);
            let e = spawn_body(&mut w, place, RigidBody::dynamic(), cube(0.0));
            run(&mut w, 200);
            assert_eq!(w.get::<RigidBody>(e).unwrap().sleeping, asleep);
            let what = format!("{profile}D, asleep {asleep}");
            // The static floor's skin, then the body's own; wide enough that
            // the pair is not already near.
            for (which, skin, gap) in [(ground, 0.1, 0.1), (e, 0.05, 0.15), (ground, 0.0, 0.05)] {
                let collider = w.get::<Collider>(which).unwrap();
                let next = Collider {
                    contact_skin: skin,
                    ..collider
                };
                w.insert(which, next).unwrap();
                run(&mut w, 200);
                let stands = -sunk(&w, e, 0.5);
                assert!((stands - gap).abs() < 3e-3, "{what}: {stands} m, not {gap}");
            }
        }
    }
}

/// How many of 200 thin plates a 100 kg slab presses through a mesh floor.
fn pressed_through(skin: f32) -> usize {
    let (mut w, p) = world(Physics::default(), 1);
    let place = |i: u32| (i % 41) as f32 * 0.1 - 2.0;
    let mesh = MeshDesc {
        positions: (0..41 * 41)
            .map(|i| Vec3::new(place(i), 0.0, place(i / 41)))
            .collect(),
        indices: (0..40 * 40)
            .map(|i| i / 40 * 41 + i % 40)
            .flat_map(|a| [[a, a + 41, a + 1], [a + 1, a + 41, a + 42]])
            .collect(),
    };
    p.set_mesh(9, mesh).unwrap();
    let ground = Collider {
        shape: SHAPE_TRIMESH,
        mesh: 9,
        ..cube(skin)
    };
    spawn_static(&mut w, at(0.0, 0.0, 0.0), ground);
    let light = RigidBody {
        mass: 0.01,
        ..RigidBody::dynamic()
    };
    let plates: Vec<Entity> = (0..200)
        .map(|i| {
            let turn = quat_from_axis_angle(Vec3::X, i as f32)
                * quat_from_axis_angle(Vec3::Z, i as f32 * 0.7);
            let (x, z) = ((i % 10) as f32 * 0.06, (i / 10 % 10) as f32 * 0.06);
            let place = at(x - 0.3, 0.1 + (i / 100) as f32 * 0.1, z - 0.3);
            let plate = Collider::cuboid(Vec3::new(0.05, 0.01, 0.03));
            spawn_body(&mut w, rotated(place, turn), light, plate)
        })
        .collect();
    let slab = RigidBody {
        mass: 100.0,
        ..RigidBody::dynamic()
    };
    let shape = Collider::cuboid(Vec3::new(1.0, 0.1, 1.0));
    spawn_body(&mut w, at(0.0, 0.5, 0.0), slab, shape);
    run(&mut w, 600);
    let under = |e: &&Entity| transform(&w, **e).position.y < -0.02;
    plates.iter().filter(under).count()
}

#[test]
fn thin_bodies_are_not_pressed_through_a_mesh_with_a_skin() {
    let (bare, skinned) = (pressed_through(0.0), pressed_through(0.005));
    assert!(
        2 * skinned < bare,
        "{bare} through the bare mesh, {skinned} through the skinned one"
    );
}

#[test]
fn a_ray_meets_the_shape_not_its_skin() {
    for profile in PROFILES {
        let (mut w, p) = world(settings(profile), 1);
        spawn_static(&mut w, at(0.0, 0.0, 0.0), cube(0.2));
        run(&mut w, 1);
        let ray = RaycastDesc {
            origin: Vec3::Y * 5.0,
            direction: -Vec3::Y,
            max_distance: 10.0,
            ..RaycastDesc::default()
        };
        let hit = p.query(&w).unwrap().raycast(&ray).unwrap().unwrap();
        assert!((hit.point.y - 0.5).abs() < 1e-4, "{profile}D: {hit:?}");
    }
}

#[test]
fn settings_that_are_no_numbers_are_refused() {
    for bad in [f32::NAN, f32::INFINITY] {
        let (mut w, _p) = world(Physics::default(), 1);
        spawn_static(&mut w, at(0.0, 0.0, 0.0), cube(0.0));
        w.resource_mut::<Physics>().unwrap().contact_stiffness = bad;
        let told = w.step().unwrap_err().to_string();
        assert!(told.contains("og.Physics.contactStiffness"), "{told}");
    }
    for bad in [f32::NAN, -0.01] {
        let (mut w, _p) = world(Physics::default(), 1);
        spawn_static(&mut w, at(0.0, 0.0, 0.0), cube(bad));
        let told = w.step().unwrap_err().to_string();
        assert!(told.contains("og.Collider.contactSkin"), "{told}");
    }
}
