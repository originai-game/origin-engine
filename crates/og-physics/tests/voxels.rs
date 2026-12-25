//! Ground made of voxels.
use crate::support::*;
use og_core::glam::{Mat4, Vec3};
use og_core::math::quat_from_axis_angle;
use og_ecs::{Entity, World};
use og_physics::*;

/// Each is a pair of its own, whose contacts are made anew on every step.
#[test]
fn a_ball_crosses_from_one_voxel_shape_to_the_next() {
    use rapier3d::parry::{math::IVector, shape::Voxels};
    use rapier3d::prelude::*;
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

const DEEP: u32 = 40;

/// 40 x 24 x 40 cells in the middle of the world, filled up to `height`.
fn land(p: &PhysicsSystem, height: impl Fn(i32, i32) -> i32) -> u64 {
    let size = [40, 24, DEEP];
    let mut cells = Vec::new();
    for z in 0..40 {
        for y in 0..24 {
            for x in 0..40 {
                let depth = height(x, z) - y;
                cells.push(match depth {
                    ..=0 => 0,
                    1 => 3,
                    _ => 1,
                });
            }
        }
    }
    p.create_voxels(&VoxelsDesc {
        size,
        cell: 1.0,
        cells,
    })
    .unwrap()
}

fn ground(w: &mut World, mesh: u64) -> Entity {
    let voxels = Collider {
        shape: SHAPE_VOXELS,
        mesh,
        ..Collider::default()
    };
    spawn_static(w, at(0.0, 0.0, 0.0), voxels)
}

fn down(w: &World, p: &PhysicsSystem, x: f32, z: f32) -> Option<RaycastHit> {
    let ray = RaycastDesc {
        origin: Vec3::new(x, 30.0, z),
        direction: -Vec3::Y,
        max_distance: 40.0,
        ..Default::default()
    };
    p.query(w).unwrap().raycast(&ray).unwrap()
}

#[test]
fn nothing_trips_where_chunks_meet() {
    let shapes = [
        (Collider::cuboid(Vec3::splat(0.8)), 0.4),
        (Collider::sphere(0.4), 0.4),
        (Collider::capsule(0.3, 0.8), 0.7),
    ];
    for (shape, half) in shapes {
        for (speed, ccd) in [(2.0, false), (10.0, false), (28.0, false), (28.0, true)] {
            let (mut w, p) = world(Physics::default(), 1);
            let mesh = land(&p, |_, _| 8);
            let g = ground(&mut w, mesh);
            w.insert(
                g,
                Collider {
                    friction: 0.0,
                    ..w.get::<Collider>(g).unwrap()
                },
            )
            .unwrap();
            let body = RigidBody {
                ccd,
                lock: LOCK_ROTATION_X | LOCK_ROTATION_Y | LOCK_ROTATION_Z,
                ..RigidBody::default()
            };
            let shape = Collider {
                friction: 0.0,
                ..shape
            };
            let e = spawn_body(&mut w, at(2.0, 8.0 + half, 15.9), body, shape);
            let way = Vec3::new(speed, 0.0, 0.05 * speed);
            w.insert(
                e,
                Velocity {
                    linear: way,
                    angular: Vec3::ZERO,
                },
            )
            .unwrap();
            let mut highest = 0.0f32;
            let ticks = (34.0 / speed * 60.0) as u32;
            for _ in 0..ticks {
                w.step().unwrap();
                highest = highest.max(transform(&w, e).position.y - 8.0 - half);
            }
            let way = (transform(&w, e).position.x - 2.0) / (speed * ticks as f32 / 60.0);
            let kept = way.min(velocity(&w, e).linear.x / speed);
            assert!(
                highest < 1e-3 && kept > 0.99,
                "{shape:?} at {speed}, ccd {ccd}: up {highest}, {kept}"
            );
        }
    }
}

/// On the edges of two rows of cells: at a seam between two of a row, the
/// farther one pushed it along.
#[test]
fn a_ball_keeps_its_way_on_the_edges_of_cells() {
    let height = 0.5 + (0.4f32 * 0.4 - 0.25 * 0.25).sqrt();
    for (drop, speed) in [(1.0, 0.0), (0.0, 4.0)] {
        let (mut w, p) = world(Physics::default(), 3);
        let cells = (0..3 * 96).map(|i| u8::from(i % 3 != 1)).collect();
        let desc = VoxelsDesc {
            size: [3, 1, 96],
            cell: 0.5,
            cells,
        };
        ground(&mut w, p.create_voxels(&desc).unwrap());
        // The seam at 8 is one between two chunks.
        let starts = [2.04, 8.02, 14.0];
        let balls = starts.map(|z| {
            let velocity = Velocity {
                linear: Vec3::Z * speed,
                angular: Vec3::X * speed / (height - 0.5),
            };
            w.spawn((
                Transform::at(Vec3::new(0.75, height + drop, z)),
                RigidBody::default(),
                velocity,
                Collider::sphere(0.4),
            ))
            .unwrap()
        });
        for _ in 0..300 {
            w.step().unwrap();
        }
        for (ball, z) in balls.into_iter().zip(starts) {
            let at = w.get::<Transform>(ball).unwrap().position;
            let off = at - Vec3::new(0.75, height, z + speed * 5.0);
            assert!(
                off.length() < 0.01,
                "dropped {drop}, at {speed} m/s from {z}: {at:?}"
            );
        }
    }
}

#[test]
fn what_stands_on_a_cell_falls_when_it_is_dug() {
    let settings = Physics {
        sleep_ticks: 20,
        ..Physics::default()
    };
    let (mut w, p) = world(settings, 1);
    let mesh = land(&p, |_, _| 8);
    ground(&mut w, mesh);
    // On the corner four chunks share, so all four are built again.
    let e = spawn_body(
        &mut w,
        at(16.0, 8.4, 16.0),
        RigidBody::default(),
        Collider::cuboid(Vec3::splat(0.8)),
    );
    run(&mut w, 60);
    assert!((transform(&w, e).position.y - 8.4).abs() < 0.01);
    p.fill_voxels(mesh, [15, 5, 15], [16, 7, 16], 0).unwrap();
    assert_eq!(p.voxel(mesh, [15, 7, 15]).unwrap(), 0);
    // What collides, and every query, follow at the step.
    let top = |w: &World| down(w, &p, 15.2, 15.2).unwrap().point.y;
    assert_eq!(top(&w), 8.0);
    run(&mut w, 90);
    assert!((transform(&w, e).position.y - 5.4).abs() < 0.01);
    assert_eq!(top(&w), 5.0);
    // And is not left inside what is filled over it.
    p.fill_voxels(mesh, [30, 8, 30], [30, 8, 30], 9).unwrap();
    run(&mut w, 1);
    let hit = down(&w, &p, 30.5, 30.5).unwrap();
    assert_eq!((hit.point.y, hit.surface_tag), (9.0, 9));
}

#[test]
fn queries_and_contacts_answer_the_material_of_the_cell() {
    let (mut w, p) = world(Physics::default(), 1);
    let mesh = land(&p, |x, _| if x < 20 { 8 } else { 12 });
    let g = ground(&mut w, mesh);
    let e = spawn_body(
        &mut w,
        at(10.5, 8.5, 10.5),
        RigidBody::default(),
        Collider::sphere(0.5),
    );
    run(&mut w, 20);
    let top = down(&w, &p, 5.5, 5.5).unwrap();
    assert_eq!((top.entity, top.point.y, top.surface_tag), (g, 8.0, 3));
    let q = p.query(&w).unwrap();
    let cliff = RaycastDesc {
        origin: Vec3::new(2.0, 9.5, 15.99),
        direction: Vec3::X,
        max_distance: 40.0,
        ..Default::default()
    };
    let hit = q.raycast(&cliff).unwrap().unwrap();
    assert_eq!(
        (hit.point.x, hit.normal, hit.surface_tag),
        (20.0, -Vec3::X, 1)
    );
    let touches = p.contacts(e, &|_| true);
    assert_eq!(touches.len(), 1);
    assert_eq!((touches[0].other, touches[0].other_surface_tag), (g, 3));
    // Two and a half cells deep the way out is up, not to the next cell.
    let inside = ProjectPointDesc {
        point: Vec3::new(16.1, 5.5, 8.4),
        max_distance: 5.0,
        solid: false,
        ..Default::default()
    };
    let out = q.project_point(&inside).unwrap().unwrap();
    assert_eq!((out.point, out.inside), (Vec3::new(16.1, 8.0, 8.4), true));
}

/// A world of voxels dug and filled at random while things tumble over them.
fn busy(profile: u32) -> (World, PhysicsSystem, u64) {
    let (mut w, p) = world(
        Physics {
            profile,
            ..Physics::default()
        },
        5,
    );
    let mesh = if profile == PROFILE_3D {
        land(&p, |x, z| 6 + (x / 5 + z / 7) % 4)
    } else {
        let cells = (0..200 * 24)
            .map(|i| u8::from(i / 200 < 6 + i % 200 / 9 % 4))
            .collect();
        let size = [200, 24, 1];
        p.create_voxels(&VoxelsDesc {
            size,
            cell: 1.0,
            cells,
        })
        .unwrap()
    };
    let deep = if profile == PROFILE_3D { 1.0 } else { 0.0 };
    ground(&mut w, mesh);
    for i in 0..24 {
        let shape = match i % 3 {
            0 => Collider::cuboid(Vec3::splat(0.9)),
            1 => Collider::sphere(0.45),
            _ => Collider::capsule(0.3, 0.6),
        };
        let place = at(
            8.0 + (i % 6) as f32 * 1.3,
            11.0 + i as f32 * 0.5,
            deep * (15.0 + (i % 5) as f32),
        );
        spawn_body(&mut w, place, RigidBody::default(), shape);
    }
    (w, p, mesh)
}

/// Digs or fills somewhere near the things of [`busy`].
fn edit(p: &PhysicsSystem, mesh: u64, deep: i32, k: u32) {
    let r = k.wrapping_mul(2_654_435_761) >> 8;
    let lo = [
        (7 + r % 10) as i32,
        (4 + r / 10 % 6) as i32,
        (13 + r / 60 % 7) as i32,
    ];
    let hi = lo.map(|x| x + (r / 420 % 3) as i32);
    p.fill_voxels(mesh, [lo[0], lo[1], lo[2] * deep], hi, (k % 3) as u8)
        .unwrap();
}

#[test]
fn a_restored_world_digs_on_as_the_saved_one() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (mut w, p, mesh) = busy(profile);
        // A flat grid has layer 0 alone.
        let deep = i32::from(profile == PROFILE_3D);
        for k in 0..12 {
            run(&mut w, 11);
            edit(&p, mesh, deep, k);
            // Saved between an edit and the step that takes it in.
            let save = w.snapshot();
            let (mut other, q, _) = busy(profile);
            edit(&q, mesh, deep, 77 + k);
            other.restore(&save).unwrap();
            assert_eq!(other.world_hash(), w.world_hash());
            let seen = |w: &World, p: &PhysicsSystem| {
                (0..9)
                    .map(|x| down(w, p, 8.5 + x as f32, 16.5).map(|h| h.point.y))
                    .collect::<Vec<_>>()
            };
            if profile == PROFILE_3D {
                assert_eq!(
                    seen(&other, &q),
                    seen(&w, &p),
                    "before the step, after edit {k}"
                );
            }
            let on = w.snapshot();
            for tick in 0..20 {
                for (w, p) in [(&mut w, &p), (&mut other, &q)] {
                    if tick % 7 == 3 {
                        edit(p, mesh, deep, 1000 + k + tick);
                    }
                    w.step().unwrap();
                }
                assert_eq!(other.world_hash(), w.world_hash(), "edit {k}, tick {tick}");
            }
            w.restore(&on).unwrap();
        }
    }
}

#[test]
fn voxels_are_static_ground_of_a_known_grid() {
    let refused = |spawn: &dyn Fn(&mut World, u64), why: &str| {
        let (mut w, p) = world(Physics::default(), 1);
        let mesh = land(&p, |_, _| 8);
        spawn(&mut w, mesh);
        let e = w.step().unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
    };
    let voxels = |mesh| Collider {
        shape: SHAPE_VOXELS,
        mesh,
        ..Collider::default()
    };
    let here = at(0.0, 0.0, 0.0);
    refused(
        &|w, m| _ = spawn_body(w, here, RigidBody::default(), voxels(m)),
        "static ground",
    );
    refused(
        &|w, m| _ = spawn_static(w, here, voxels(m + 1)),
        "no voxel grid",
    );
    let (_, p) = world(Physics::default(), 1);
    for (size, cell, cells) in [
        ([0, 1, 1], 1.0, 0),
        ([1 << 20, 1 << 20, 1 << 30], 1.0, 0),
        ([4, 4, 4], 0.0, 0),
        ([4, 4, 4], 1.0, 63),
    ] {
        let cells = vec![1; cells];
        assert!(p.create_voxels(&VoxelsDesc { size, cell, cells }).is_err());
    }
}

/// Turned, scaled and moved ground: the cell a ray hits is the one half a
/// cell under the hit, wherever its entity and its collider's offset put it.
#[test]
fn a_hit_answers_its_cell() {
    let (mut w, p) = world(Physics::default(), 1);
    let mesh = land(&p, |x, z| 4 + (x * 7 + z * 3) % 5);
    let turn = quat_from_axis_angle(Vec3::Y, 0.7) * quat_from_axis_angle(Vec3::X, 0.2);
    let place = Transform {
        position: Vec3::new(-6.0, 2.0, 9.0),
        quaternion: turn,
        scale: Vec3::splat(0.5),
    };
    let collider = Collider {
        shape: SHAPE_VOXELS,
        mesh,
        offset: Vec3::new(3.0, -1.0, 2.0),
        ..Collider::default()
    };
    spawn_static(&mut w, place, collider);
    w.step().unwrap();
    let m = Mat4::from_scale_rotation_translation(place.scale, turn, place.position);
    for (x, z) in [(3, 5), (15, 16), (16, 15), (38, 1), (0, 39)] {
        let top = 4 + (x * 7 + z * 3) % 5 - 1;
        let over = Vec3::new(x as f32 + 0.3, 20.0, z as f32 + 0.6) + collider.offset;
        let ray = RaycastDesc {
            origin: m.transform_point3(over),
            direction: turn * -Vec3::Y,
            max_distance: 40.0,
            ..Default::default()
        };
        let hit = p.query(&w).unwrap().raycast(&ray).unwrap().unwrap();
        let of = |d: f32| {
            p.voxel_at(&collider, m, hit.point + hit.normal * d)
                .unwrap()
        };
        assert_eq!(of(-0.25), ([x, top, z], Some(3)));
        assert_eq!(of(0.25), ([x, top + 1, z], Some(0)));
    }
    let off = p.voxel_at(&collider, m, Vec3::splat(-90.0)).unwrap();
    assert_eq!(off.1, None);
}

/// A character walks over chunk seams and up steps of one cell; a rope let
/// down and a cloth dropped come to lie on the ground.
#[test]
fn characters_ropes_and_cloth_meet_the_ground() {
    let (mut w, p) = world(Physics::default(), 1);
    let steps = land(&p, |x, _| 8 + (x - 24).clamp(0, 8));
    let ground = ground(&mut w, steps);
    let mut placed = at(0.0, 0.0, 0.0);
    placed.scale = Vec3::splat(0.25);
    w.insert(ground, placed).unwrap();
    let walker = w
        .spawn((
            at(1.0, 2.6, 4.1),
            Collider::capsule(0.2, 0.6),
            CharacterController {
                movement: Vec3::X * 2.0,
                ..CharacterController::default()
            },
        ))
        .unwrap();
    let feet = |w: &World| transform(w, walker).position.y - 0.5;
    run(&mut w, 60);
    let here = transform(&w, walker).position.x;
    let level = feet(&w);
    assert!((level - 2.0).abs() < 0.03, "{level}");
    for _ in 0..60 {
        w.step().unwrap();
        assert!((feet(&w) - level).abs() < 2e-3, "{}", feet(&w));
    }
    let gone = transform(&w, walker).position.x - here;
    assert!((gone - 2.0).abs() < 0.02, "{gone}");
    run(&mut w, 120);
    assert!((feet(&w) - 4.0).abs() < 0.03, "{}", feet(&w));

    let rope = Rope {
        length: 3.0,
        radius: 0.03,
        ..Rope::default()
    };
    let rope = w.spawn((at(2.0, 5.2, 2.0), rope)).unwrap();
    let cloth = Cloth {
        pins: 0,
        thickness: 0.03,
        ..Cloth::default()
    };
    let cloth = w.spawn((at(3.0, 3.0, 6.0), cloth)).unwrap();
    run(&mut w, 10);
    let mut r = w.get::<Transform>(rope).unwrap();
    for _ in 0..120 {
        r.position.y -= 0.02;
        w.insert(rope, r).unwrap();
        w.step().unwrap();
    }
    run(&mut w, 200);
    let mut low = f32::MAX;
    let cloth = p.cloth_points(cloth).unwrap().points;
    for q in p
        .rope_points(rope)
        .unwrap()
        .into_iter()
        .skip(1)
        .chain(cloth)
    {
        low = low.min(q.y);
    }
    assert!((1.97..2.06).contains(&low), "{low}");
}
