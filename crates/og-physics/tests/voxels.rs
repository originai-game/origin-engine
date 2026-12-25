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

/// Whatever the gap their last free step leaves: contacts within the
/// prediction distance were missed, and a sweep passed over cylinders and
/// shapes of several parts.
#[test]
fn nothing_fast_passes_a_voxel_floor() {
    use rapier3d::parry::{math::IVector, shape::Voxels};
    use rapier3d::prelude::*;
    let cells: Vec<IVector> = (0..400)
        .map(|i| IVector::new(i % 20 - 10, -1, i / 20 - 10))
        .collect();
    let floor = SharedShape::new(Voxels::new(Vector::splat(1.0), &cells));
    let two = |s: SharedShape| {
        let at = |x| Pose::translation(x, 0.0, 0.0);
        SharedShape::compound(vec![(at(-0.2), s.clone()), (at(0.2), s)])
    };
    let shapes = [
        SharedShape::ball(0.1),
        SharedShape::cylinder(0.1, 0.1),
        two(SharedShape::ball(0.1)),
        two(SharedShape::cuboid(0.1, 0.1, 0.1)),
    ];
    let through = |shape: &SharedShape, ccd: bool, k: usize| {
        let mut world = PhysicsWorld::new();
        world.colliders.insert(ColliderBuilder::new(floor.clone()));
        let body = RigidBodyBuilder::dynamic()
            .translation(Vector::new(0.3, 2.1 + k as f32 * 0.005, 0.2))
            .linvel(Vector::new(1.0, -60.0, 0.0))
            .angvel(Vector::new(0.3, 0.0, k as f32 * 0.02))
            .ccd_enabled(ccd)
            .soft_ccd_prediction(if ccd { 1.0e6 } else { 0.0 });
        let body = world.bodies.insert(body);
        let collider = ColliderBuilder::new(shape.clone());
        world
            .colliders
            .insert_with_parent(collider, body, &mut world.bodies);
        (0..8).any(|_| {
            world.step();
            world.bodies[body].translation().y < 0.0
        })
    };
    for (i, shape) in shapes.iter().enumerate() {
        for ccd in [false, true] {
            let passed = (0..200).filter(|&k| through(shape, ccd, k)).count();
            assert_eq!(passed, 0, "shape {i}, ccd {ccd}");
        }
    }
}
