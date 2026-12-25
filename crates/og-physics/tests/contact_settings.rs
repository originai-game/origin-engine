//! og.Physics.contactStiffness: how deep contacts give.

use crate::support::{at, floor, run, spawn_body, spawn_static, transform, world};
use og_core::glam::Vec3;
use og_ecs::{Entity, World};
use og_physics::*;

const PROFILES: [u32; 2] = [PROFILE_3D, PROFILE_2D];

fn cube() -> Collider {
    Collider::cuboid(Vec3::ONE)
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
            top = Some(spawn_body(&mut w, place, RigidBody::dynamic(), cube()));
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
fn settings_that_are_no_numbers_are_refused() {
    for bad in [f32::NAN, f32::INFINITY] {
        let (mut w, _p) = world(Physics::default(), 1);
        spawn_static(&mut w, at(0.0, 0.0, 0.0), cube());
        w.resource_mut::<Physics>().unwrap().contact_stiffness = bad;
        let told = w.step().unwrap_err().to_string();
        assert!(told.contains("og.Physics.contactStiffness"), "{told}");
    }
}
