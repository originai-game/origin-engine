//! Ground made of voxels.
use rapier3d::parry::{math::IVector, shape::Voxels};
use rapier3d::prelude::*;

/// Each is a pair of its own, whose contacts are made anew on every step.
#[test]
fn a_ball_crosses_from_one_voxel_shape_to_the_next() {
    let cells: Vec<IVector> = (0..32 * 32 * 4)
        .map(|i| IVector::new(i % 32, i / 1024, i / 32 % 32))
        .collect();
    let mut world = PhysicsWorld::new();
    for x in [0.0, 32.0] {
        let shape = SharedShape::new(Voxels::new(Vector::splat(1.0), &cells));
        world.colliders.insert(
            ColliderBuilder::new(shape)
                .friction(0.0)
                .translation(Vector::new(x, 0.0, 0.0)),
        );
    }
    let ball = world.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(Vector::new(31.0, 4.4, 10.13))
            .linvel(Vector::new(2.0, 0.0, 0.0))
            .lock_rotations(),
    );
    let shape = ColliderBuilder::ball(0.4).friction(0.0);
    world
        .colliders
        .insert_with_parent(shape, ball, &mut world.bodies);
    for _ in 0..90 {
        world.step();
    }
    let at = world.bodies[ball].translation();
    assert!(at.x > 33.0 && (at.y - 4.4).abs() < 0.02, "{at:?}");
}
