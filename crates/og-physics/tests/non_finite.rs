//! A body whose motion overflows is stopped by rapier so that it cannot
//! spoil what it touches; the author is told which one, once.

use crate::support;

use og_core::glam::Vec3;
use og_physics::*;
use support::{at, beyond, floor, transform, velocity};

fn enable(w: &mut og_ecs::World, e: og_ecs::Entity, enabled: bool) {
    let body = w.get::<RigidBody>(e).unwrap();
    w.insert(e, RigidBody { enabled, ..body }).unwrap();
    w.step().unwrap();
}

#[test]
fn a_body_that_overflows_is_named_once_and_can_come_back() {
    for (profile, substeps) in [(PROFILE_3D, 1), (PROFILE_3D, 4), (PROFILE_2D, 1)] {
        let (mut w, physics) = beyond::new_world(3, profile);
        w.resource_mut::<Physics>().unwrap().substeps = substeps;
        floor(&mut w);
        let mut spawn = |x: f32| {
            let light = RigidBody {
                mass: 0.01,
                ..RigidBody::dynamic()
            };
            let cube = Collider::cuboid(Vec3::ONE);
            w.spawn((at(x, 0.6, 0.0), light, cube, Velocity::default()))
                .unwrap()
        };
        let (thrown, beside) = (spawn(0.0), spawn(1.05));
        support::run(&mut w, 30);
        assert!(!physics.has_warnings());

        // Finite, but not once it is divided by the mass.
        let shove = |physics: &PhysicsSystem| {
            let huge = Vec3::new(1.0e38, 0.0, 0.0);
            physics.apply_impulse(thrown, huge, None).unwrap();
        };
        shove(&physics);
        support::run(&mut w, 30);
        assert!(physics.has_warnings());
        let told = physics.take_warnings();
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains(&format!("entity {thrown}")), "{told:?}");
        for e in [thrown, beside] {
            assert!(transform(&w, e).position.is_finite());
            assert!(velocity(&w, e).linear.is_finite());
        }

        // What the warning says brings it back: it falls again.
        let mut raised = transform(&w, thrown);
        raised.position.y = 5.0;
        w.insert(thrown, raised).unwrap();
        enable(&mut w, thrown, false);
        enable(&mut w, thrown, true);
        support::run(&mut w, 30);
        assert!(transform(&w, thrown).position.y < 4.5);

        // The same body again is no news.
        shove(&physics);
        support::run(&mut w, 5);
        assert!(!physics.has_warnings());
    }
}
