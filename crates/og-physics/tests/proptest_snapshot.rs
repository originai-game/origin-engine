//! Property-based snapshot bisection tests for `og-physics` across both 2D and 3D
//! profiles: `step(N)` must match `step(k) -> snapshot -> restore -> step(N - k)`
//! bit-for-bit with randomized rigid body configurations and velocities.

use og_core::glam::Vec3;
use og_ecs::{World, WorldDesc};
use og_physics::{
    Collider, PROFILE_2D, PROFILE_3D, Physics, PhysicsSystem, RigidBody, SHAPE_BOX, SHAPE_SPHERE,
    Transform, Velocity,
};
use proptest::prelude::*;

#[derive(Clone, Debug)]
struct BodySpec {
    x: f32,
    y: f32,
    z: f32,
    vx: f32,
    vy: f32,
    vz: f32,
    sphere: bool,
    kinematic: bool,
}

fn body_spec() -> impl Strategy<Value = BodySpec> {
    (
        -8.0f32..8.0,
        1.0f32..10.0,
        -8.0f32..8.0,
        -4.0f32..4.0,
        -4.0f32..4.0,
        -4.0f32..4.0,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(x, y, z, vx, vy, vz, sphere, kinematic)| BodySpec {
            x,
            y,
            z,
            vx,
            vy,
            vz,
            sphere,
            kinematic,
        })
}

fn build_physics_world(profile: u32, seed: u32, bodies: &[BodySpec]) -> World {
    let mut w = World::new(&WorldDesc {
        seed,
        tick_rate: 60,
    })
    .unwrap();
    w.register::<Transform>().unwrap();
    PhysicsSystem::register(
        &mut w,
        Physics {
            profile,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            ..Physics::default()
        },
    )
    .unwrap();

    // Static floor so dynamic bodies collide and contact solvers engage.
    w.spawn((
        Transform {
            position: Vec3::new(0.0, -1.0, 0.0),
            ..Transform::default()
        },
        RigidBody::fixed(),
        Collider {
            shape: SHAPE_BOX,
            size: Vec3::new(50.0, 1.0, 50.0),
            ..Collider::default()
        },
    ))
    .unwrap();

    for b in bodies {
        let pos = if profile == PROFILE_2D {
            Vec3::new(b.x, b.y, 0.0)
        } else {
            Vec3::new(b.x, b.y, b.z)
        };
        let vel = if profile == PROFILE_2D {
            Vec3::new(b.vx, b.vy, 0.0)
        } else {
            Vec3::new(b.vx, b.vy, b.vz)
        };
        w.spawn((
            Transform {
                position: pos,
                ..Transform::default()
            },
            if b.kinematic {
                RigidBody::kinematic()
            } else {
                RigidBody::dynamic()
            },
            Velocity {
                linear: vel,
                angular: Vec3::ZERO,
            },
            Collider {
                shape: if b.sphere { SHAPE_SPHERE } else { SHAPE_BOX },
                radius: 0.5,
                size: Vec3::splat(1.0),
                ..Collider::default()
            },
        ))
        .unwrap();
    }
    w
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 32,
        ..ProptestConfig::default()
    })]

    #[test]
    fn physics_snapshot_bisection_matches_2d_and_3d(
        is_3d in any::<bool>(),
        seed in any::<u32>(),
        bodies in prop::collection::vec(body_spec(), 2..8),
        k in 1usize..8,
        rem in 1usize..6,
    ) {
        let profile = if is_3d { PROFILE_3D } else { PROFILE_2D };
        let mut continuous = build_physics_world(profile, seed, &bodies);
        for _ in 0..k {
            continuous.step().unwrap();
        }
        let mid_snap = continuous.snapshot();
        let mid_hash = continuous.world_hash();

        for _ in 0..rem {
            continuous.step().unwrap();
        }
        let expected_hash = continuous.world_hash();
        let expected_snap = continuous.snapshot();

        let mut restored = build_physics_world(profile, seed ^ 1, &[]);
        restored.restore(&mid_snap).unwrap();
        prop_assert_eq!(restored.world_hash(), mid_hash);

        for _ in 0..rem {
            restored.step().unwrap();
        }
        prop_assert_eq!(restored.world_hash(), expected_hash);
        prop_assert_eq!(restored.snapshot(), expected_snap);
    }
}
