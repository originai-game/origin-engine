//! What a snapshot carries of physics: the simulation without the geometry
//! of its mesh, convex-hull and height-field colliders, which are assets
//! (Meridian Loop's FINDINGS #11: a circuit's two triangle-mesh colliders
//! were 384 KB of a 400 KB save).
//!
//! Ways this could fail, each caught below: the mesh's triangles are still
//! in the snapshot; a restore does not rebuild the collider (the ball
//! falls through the ground) or rebuilds another (the hash differs, or the
//! run diverges); a restore without the mesh registered half-applies
//! instead of being refused with the fix; a convex hull on a dynamic body
//! or a height field is left out of either.

use crate::support;

use og_core::glam::{Vec2, Vec3};
use og_ecs::World;
use og_physics::*;
use std::sync::Arc;
use support::*;

#[test]
fn cooked_colliders_keep_scale_and_refuse_stale_geometry() {
    for kind in [BakeKind::Trimesh, BakeKind::Convex, BakeKind::Vhacd] {
        let (mut w, p) = world(
            Physics {
                gravity: Vec3::ZERO,
                ..Default::default()
            },
            13,
        );
        let mesh = support::pile::octahedron(1.0);
        let baked = bake_collider(&mesh, kind).unwrap();
        p.set_mesh(42, mesh).unwrap();
        let mut stale = baked.clone();
        let stamp = og_physics_data::trimesh::BAKED.len();
        let model = og_core::build_identity::Area::Model;
        assert_eq!(
            &baked[stamp..stamp + 8],
            &og_core::build_identity::identities(&[model]).to_le_bytes()
        );
        stale[stamp] ^= 1;
        assert!(p.set_baked_collider(42, &stale).is_err());
        p.set_baked_collider(42, &baked).unwrap();
        let mut tr = at(0.0, 0.0, 0.0);
        tr.scale = Vec3::new(-2.0, 3.0, 4.0);
        spawn_static(
            &mut w,
            tr,
            Collider {
                shape: if kind == BakeKind::Trimesh {
                    SHAPE_TRIMESH
                } else {
                    SHAPE_CONVEX
                },
                mesh: 42,
                ..Default::default()
            },
        );
        w.step().unwrap();
        let ray = RaycastDesc {
            origin: Vec3::new(0.5, 8.0, 0.0),
            direction: -Vec3::Y,
            max_distance: 20.0,
            ..Default::default()
        };
        let top = p.query(&w).unwrap().raycast(&ray).unwrap().unwrap().point.y;
        assert!(
            (top - 2.25).abs() < 0.1,
            "{kind:?} scales the hull, including a reflected axis: {top}"
        );
        let saved = w.snapshot();
        run(&mut w, 3);
        let end = w.snapshot();
        w.restore(&saved).unwrap();
        run(&mut w, 3);
        assert_eq!(w.snapshot(), end);
        // The handle stays the same, but the bake's content hash is stale.
        p.set_mesh(42, support::pile::octahedron(2.0)).unwrap();
        w.step().unwrap();
        let top = p.query(&w).unwrap().raycast(&ray).unwrap().unwrap().point.y;
        assert!(
            (top - 5.25).abs() < 0.001,
            "{kind:?} must not reuse a bake for other content: {top}"
        );
    }
}

#[test]
fn queries_share_the_simulation_across_restore() {
    for profile in [PROFILE_2D, PROFILE_3D] {
        let mut w = World::new(&og_ecs::WorldDesc {
            tick_rate: 60,
            seed: 1,
        })
        .unwrap();
        w.register::<Transform>().unwrap();
        let p = PhysicsSystem::register(
            &mut w,
            Physics {
                profile,
                gravity: Vec3::ZERO,
                ..Physics::default()
            },
        )
        .unwrap();
        let body = spawn_body(
            &mut w,
            at(0.0, 0.0, 0.0),
            RigidBody::kinematic(),
            Collider::sphere(0.5),
        );
        let (desc, run) = p.query_system();
        w.add_system(desc, run).unwrap();
        let pre = p.clone();
        w.add_system(
            og_ecs::SystemDesc::new("game")
                .write::<Transform>()
                .write::<RigidBody>()
                .write::<Collider>(),
            move |ctx| {
                let x = ctx.time().tick as f32 * 2.0;
                let q = pre.tick_query()?;
                assert_eq!(
                    q.overlap_point(&PointOverlapDesc {
                        point: Vec3::new(x, 0.0, 0.0),
                        ..Default::default()
                    })?,
                    vec![body]
                );
                ctx.set(body, at(x + 2.0, 0.0, 0.0))?;
                assert!(
                    q.overlap_point(&PointOverlapDesc {
                        point: Vec3::new(x + 2.0, 0.0, 0.0),
                        ..Default::default()
                    })?
                    .is_empty()
                );
                let spawned_at = Vec3::new(50.0 + x, 0.0, 0.0);
                ctx.spawn((
                    Transform::at(spawned_at),
                    RigidBody::fixed(),
                    Collider::sphere(0.25),
                ))?;
                assert!(
                    q.overlap_point(&PointOverlapDesc {
                        point: spawned_at,
                        ..Default::default()
                    })?
                    .is_empty(),
                    "a spawn is not visible before physics"
                );
                Ok(())
            },
        )
        .unwrap();
        p.schedule(&mut w).unwrap();
        let post = p.clone();
        w.add_system(og_ecs::SystemDesc::new("presentation"), move |ctx| {
            let x = (ctx.time().tick + 1) as f32 * 2.0;
            assert_eq!(
                post.tick_query()?.overlap_point(&PointOverlapDesc {
                    point: Vec3::new(x, 0.0, 0.0),
                    ..Default::default()
                })?,
                vec![body]
            );
            // A direct Transform write teleports this non-controller body;
            // querying must not invent a velocity for that teleport.
            assert_eq!(post.velocity_at_point(body, Vec3::ZERO)?.unwrap().x, 0.0);
            assert_eq!(
                post.tick_query()?
                    .overlap_point(&PointOverlapDesc {
                        point: Vec3::new(48.0 + x, 0.0, 0.0),
                        ..Default::default()
                    })?
                    .len(),
                1,
                "the same spawn is visible after physics"
            );
            Ok(())
        })
        .unwrap();
        // Initialize before any step, then keep this handle across both a
        // step and a restore: it must not retain a shadow collider world.
        let q = p.query(&w).unwrap();
        assert_eq!(
            q.overlap_point(&PointOverlapDesc::default()).unwrap(),
            vec![body]
        );
        w.step().unwrap();
        assert!(
            q.overlap_point(&PointOverlapDesc::default())
                .unwrap()
                .is_empty(),
            "the frame-zero body moved; no duplicate collider may remain at its old pose"
        );
        let saved = w.snapshot();
        w.step().unwrap();
        assert_eq!(
            q.overlap_point(&PointOverlapDesc {
                point: Vec3::new(4.0, 0.0, 0.0),
                ..Default::default()
            })
            .unwrap(),
            vec![body]
        );
        w.restore(&saved).unwrap();
        assert_eq!(
            q.overlap_point(&PointOverlapDesc {
                point: Vec3::new(2.0, 0.0, 0.0),
                ..Default::default()
            })
            .unwrap(),
            vec![body]
        );
        assert_eq!(
            w.snapshot(),
            saved,
            "querying a restore must not resync or mutate it"
        );
        w.step().unwrap();
    }
}

const GROUND: u64 = 7;
const HULL: u64 = 8;
const TERRAIN: u64 = 9;

/// A rolling 120 m square of 60 × 60 cells: 7,200 triangles.
// Test reference values: libm checks the result, never the tick.
#[allow(clippy::disallowed_methods)]
fn ground_mesh() -> MeshDesc {
    let n = 61;
    let mut positions = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (i as f32 * 2.0 - 60.0, j as f32 * 2.0 - 60.0);
            positions.push(Vec3::new(x, 0.3 * (x * 0.2).sin() * (z * 0.15).cos(), z));
        }
    }
    let mut indices = Vec::new();
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            indices.push([a, c, b]);
            indices.push([b, c, d]);
        }
    }
    MeshDesc { positions, indices }
}

fn register(p: &PhysicsSystem) {
    p.set_mesh(GROUND, ground_mesh()).unwrap();
    let corners = (0..8)
        .map(|i| Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, (i >> 2) as f32) - 0.5)
        .collect();
    p.set_mesh(
        HULL,
        MeshDesc {
            positions: corners,
            indices: Vec::new(),
        },
    )
    .unwrap();
    let heights: Arc<[f32]> = (0..16 * 16).map(|i| (i % 7) as f32 * 0.1).collect();
    p.set_heightfield(
        TERRAIN,
        HeightfieldDesc {
            columns: 16,
            rows: 16,
            size: Vec2::new(30.0, 30.0),
            heights,
            holes: None,
            stamps: Default::default(),
        },
    )
    .unwrap();
}

/// The scene; answers the ball on the triangle mesh.
fn scene(w: &mut World) -> og_ecs::Entity {
    spawn_static(w, at(0.0, 0.0, 0.0), Collider::trimesh(GROUND));
    spawn_static(
        w,
        at(200.0, 0.0, 0.0),
        Collider {
            shape: SHAPE_HEIGHTFIELD,
            mesh: TERRAIN,
            ..Collider::default()
        },
    );
    let ball = spawn_body(
        w,
        at(3.0, 2.0, 1.0),
        RigidBody::dynamic(),
        Collider::sphere(0.5),
    );
    w.spawn((
        at(-4.0, 3.0, 2.0),
        RigidBody::dynamic(),
        Collider::convex(HULL),
        Velocity {
            linear: Vec3::new(2.0, 0.0, 1.0),
            angular: Vec3::new(0.0, 3.0, 0.0),
        },
    ))
    .unwrap();
    spawn_body(
        w,
        at(200.0, 3.0, 0.0),
        RigidBody::dynamic(),
        Collider::sphere(0.4),
    );
    ball
}

#[test]
fn a_snapshot_carries_mesh_colliders_by_their_asset_and_restores_to_the_same_world() {
    let (mut w, p) = world(Physics::default(), 1);
    register(&p);
    let ball = scene(&mut w);
    for _ in 0..40 {
        w.step().unwrap();
    }
    let saved = w.snapshot();
    let hash = w.world_hash();
    // A snapshot carrying another engine build identity still restores cleanly
    // when all schemas and layout hashes match (cross-build save compatibility).
    let mut reader = og_core::bytes::ByteReader::new(&saved, "snapshot");
    let magic = reader.take(4).unwrap();
    let _ = reader.read_build_identity().unwrap();
    let mut other_build = Vec::new();
    let mut writer = og_core::bytes::ByteWriter::new(&mut other_build);
    writer.bytes(magic);
    writer.str("different-engine-source");
    writer.bytes(&saved[saved.len() - reader.remaining()..]);
    let (mut cross, cp) = world(Physics::default(), 99);
    register(&cp);
    cross.restore(&other_build).unwrap();
    assert_eq!(
        cross.world_hash(),
        hash,
        "a cross-build snapshot with matching schemas restores bit-identically"
    );
    // Corrupting the type table's layout hash is still cleanly refused,
    // leaving the live world intact.
    let mut bad_snap = saved.clone();
    let mut r2 = og_core::bytes::ByteReader::new(&saved, "snapshot");
    let _ = r2.take(4).unwrap();
    let _ = r2.read_build_identity().unwrap();
    let _ = r2.bool().unwrap();
    let _ = r2.u32().unwrap();
    let _ = r2.str().unwrap();
    let hash_at = r2.position();
    bad_snap[hash_at] ^= 0xff;
    let err = w.restore(&bad_snap).unwrap_err();
    assert!(
        err.to_string().contains("layout hash"),
        "expected layout hash mismatch error, got: {err}"
    );
    assert_eq!(
        w.world_hash(),
        hash,
        "a refused snapshot leaves the world intact"
    );
    // The triangles alone are 7,200 × 12 bytes of indices and 3,721 × 12
    // of positions before their BVH: the save holds none of them.
    assert!(
        saved.len() < 32 * 1024,
        "the snapshot is {} bytes",
        saved.len()
    );
    for _ in 0..120 {
        w.step().unwrap();
    }

    // A fresh engine registers its assets, then restores.
    let (mut r, rp) = world(Physics::default(), 2);
    register(&rp);
    r.restore(&saved).unwrap();
    assert_eq!(r.world_hash(), hash);
    assert_eq!(r.snapshot(), saved, "a restored world saves the same bytes");
    for _ in 0..120 {
        r.step().unwrap();
    }
    assert_eq!(r.world_hash(), w.world_hash());
    // The ball still rolls on the ground (it did not fall through).
    let y = transform(&r, ball).position.y;
    assert!(y > 0.0 && y < 1.0, "the ball is at {y}");

    // Without the mesh registered the save is refused, naming the fix,
    // and the world is left as it was.
    let (mut bare, _) = world(Physics::default(), 3);
    let before = bare.world_hash();
    let refused = bare.restore(&saved).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("register them before restoring")
            && refused.to_string().contains("og.Collider.mesh"),
        "{refused}"
    );
    assert_eq!(bare.world_hash(), before);
}

/// A 3 × 3 block of unit squares (two triangles each) without its centre,
/// its corners on whole numbers from (0, 0) to (3, 3): a ring with a hole.
fn ring() -> MeshDesc {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for y in 0..3 {
        for x in 0..3 {
            if (x, y) == (1, 1) {
                continue;
            }
            let a = positions.len() as u32;
            for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                positions.push(Vec3::new((x + dx) as f32, (y + dy) as f32, 0.0));
            }
            indices.push([a, a + 1, a + 2]);
            indices.push([a, a + 2, a + 3]);
        }
    }
    MeshDesc { positions, indices }
}

#[test]
fn a_generated_2d_outline_collides_and_restores_without_its_mesh() {
    // a tilemap's merged solid region is a generated mesh, a 2D
    // triangle mesh colliding as its outline, its shape saved with the
    // world. On the old code a 2D triangle mesh is refused; a restore that
    // still needed the mesh would be refused in the fresh engine below.
    let mesh = GENERATED_MESH | 5;
    let (mut w, p) = world(Physics::profile_2d(), 1);
    p.set_mesh(mesh, ring()).unwrap();
    spawn_static(&mut w, at(0.0, 0.0, 0.0), Collider::trimesh(mesh));
    // One ball dropped on the ring's top edge (y = 3), one in its hole.
    let top = spawn_body(
        &mut w,
        at(0.5, 5.0, 0.0),
        RigidBody::dynamic(),
        Collider::sphere(0.3),
    );
    let held = spawn_body(
        &mut w,
        at(1.5, 1.5, 0.0),
        RigidBody::dynamic(),
        Collider::sphere(0.3),
    );
    for _ in 0..60 {
        w.step().unwrap();
    }
    let saved = w.snapshot();
    let hash = w.world_hash();
    for _ in 0..120 {
        w.step().unwrap();
    }
    let rest = transform(&w, top).position;
    assert!(
        (rest.y - 3.3).abs() < 0.02 && (rest.x - 0.5).abs() < 0.05,
        "{rest}"
    );
    let h = transform(&w, held).position;
    assert!(
        (h.y - 1.3).abs() < 0.02 && h.x > 1.0 && h.x < 2.0,
        "the hole holds it: {h}"
    );

    // A fresh engine with no mesh registered restores and runs the same.
    let (mut r, _) = world(Physics::profile_2d(), 2);
    r.restore(&saved).unwrap();
    assert_eq!(r.world_hash(), hash);
    for _ in 0..120 {
        r.step().unwrap();
    }
    assert_eq!(r.world_hash(), w.world_hash());

    // In 3D (a region's prism) a generated triangle mesh is saved whole,
    // where an asset's is left for the restore to rebuild.
    let ground = GENERATED_MESH | 6;
    let (mut w, p) = world(Physics::default(), 1);
    p.set_mesh(ground, ground_mesh()).unwrap();
    spawn_static(&mut w, at(0.0, 0.0, 0.0), Collider::trimesh(ground));
    let ball = spawn_body(
        &mut w,
        at(3.0, 2.0, 1.0),
        RigidBody::dynamic(),
        Collider::sphere(0.5),
    );
    for _ in 0..40 {
        w.step().unwrap();
    }
    let saved = w.snapshot();
    let hash = w.world_hash();
    for _ in 0..120 {
        w.step().unwrap();
    }
    let (mut r, _) = world(Physics::default(), 2);
    r.restore(&saved).unwrap();
    assert_eq!(r.world_hash(), hash);
    for _ in 0..120 {
        r.step().unwrap();
    }
    assert_eq!(r.world_hash(), w.world_hash());
    let y = transform(&r, ball).position.y;
    assert!(y > 0.0 && y < 1.0, "the ball is at {y}");
}

/// One static collider stands a trunk at each instance of its kind, each
/// moved and scaled by it; another kind's instances stand nothing; new
/// instances rebuild it; a restore rebuilds it from the registered set.
#[test]
fn an_instanced_collider_stands_its_shape_at_each_instance_of_its_kind() {
    use og_core::glam::Quat;
    let (mut w, p) = world(
        Physics {
            gravity: Vec3::ZERO,
            ..Default::default()
        },
        5,
    );
    let trunk =
        |x: f32, z: f32, s: f32| (2u16, Vec3::new(x, 0.0, z), Quat::IDENTITY, Vec3::splat(s));
    let rock = (7u16, Vec3::new(20.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
    p.set_instances(900, vec![trunk(0.0, 0.0, 1.0), trunk(10.0, 0.0, 2.0), rock])
        .unwrap();
    spawn_static(
        &mut w,
        at(100.0, 0.0, 0.0),
        Collider {
            instances: 900,
            instance_kind: 2,
            ..Collider::cylinder(0.5, 4.0)
        },
    );
    w.step().unwrap();
    let top = |w: &World, x: f32| {
        let ray = RaycastDesc {
            origin: Vec3::new(100.0 + x, 20.0, 0.0),
            direction: -Vec3::Y,
            max_distance: 40.0,
            ..Default::default()
        };
        p.query(w)
            .unwrap()
            .raycast(&ray)
            .unwrap()
            .map(|h| h.point.y)
    };
    assert!((top(&w, 0.0).unwrap() - 2.0).abs() < 1e-3);
    // Twice the size: 8 m tall, 1 m in radius.
    assert!((top(&w, 10.8).unwrap() - 4.0).abs() < 1e-3);
    assert_eq!(top(&w, 5.0), None, "nothing between the trunks");
    assert_eq!(top(&w, 20.0), None, "a rock is another kind");
    let saved = w.snapshot();
    p.set_instances(900, vec![trunk(5.0, 0.0, 1.0)]).unwrap();
    w.step().unwrap();
    assert_eq!(top(&w, 0.0), None);
    assert!(top(&w, 5.0).is_some());
    // The last trunk felled: the collider stands nothing, and the world
    // steps on; a trunk planted again stands.
    p.set_instances(900, vec![rock]).unwrap();
    w.step().unwrap();
    assert_eq!(top(&w, 5.0), None);
    p.set_instances(900, vec![trunk(5.0, 0.0, 1.0)]).unwrap();
    w.step().unwrap();
    assert!(top(&w, 5.0).is_some());
    p.set_instances(900, vec![trunk(0.0, 0.0, 1.0), trunk(10.0, 0.0, 2.0), rock])
        .unwrap();
    w.restore(&saved).unwrap();
    w.step().unwrap();
    assert!((top(&w, 10.8).unwrap() - 4.0).abs() < 1e-3);
}

#[test]
fn heightfield_with_cliff_stamps_steps_rigid_and_soft_bodies_and_roundtrips() {
    use og_core::glam::Vec2;
    let build = || {
        let (mut w, p) = world(Physics::default(), 7);
        let stamps: Arc<[[Vec3; 3]]> = Arc::from([
            [
                Vec3::new(-2.0, 2.0, -2.0),
                Vec3::new(-2.0, 2.0, 2.0),
                Vec3::new(2.0, 2.0, 2.0),
            ],
            [
                Vec3::new(-2.0, 2.0, -2.0),
                Vec3::new(2.0, 2.0, 2.0),
                Vec3::new(2.0, 2.0, -2.0),
            ],
        ]);
        p.set_heightfield(
            55,
            HeightfieldDesc {
                columns: 5,
                rows: 5,
                size: Vec2::new(20.0, 20.0),
                heights: vec![0.0; 25].into(),
                holes: None,
                stamps,
            },
        )
        .unwrap();
        spawn_static(
            &mut w,
            at(0.0, 0.0, 0.0),
            Collider {
                shape: SHAPE_HEIGHTFIELD,
                mesh: 55,
                ..Collider::default()
            },
        );
        let on_ledge = spawn_body(
            &mut w,
            at(0.0, 3.0, 0.0),
            RigidBody::dynamic(),
            Collider::sphere(0.4),
        );
        let off_ledge = spawn_body(
            &mut w,
            at(6.0, 3.0, 0.0),
            RigidBody::dynamic(),
            Collider::sphere(0.4),
        );
        let soft_top = w
            .spawn((
                at(0.5, 2.6, 0.5),
                SoftBody {
                    radius: 0.35,
                    ..SoftBody::default()
                },
            ))
            .unwrap();
        let soft_under = w
            .spawn((
                at(0.0, 1.0, 0.0),
                SoftBody {
                    radius: 0.35,
                    ..SoftBody::default()
                },
            ))
            .unwrap();
        (w, p, on_ledge, off_ledge, soft_top, soft_under)
    };

    let (mut w, p, on_ledge, off_ledge, soft_top, soft_under) = build();
    run(&mut w, 60);
    let y_ledge = transform(&w, on_ledge).position.y;
    let y_ground = transform(&w, off_ledge).position.y;
    assert!(
        y_ledge > 2.2 && y_ledge < 2.6,
        "ball must land on cliff stamp ledge at y=2, got {y_ledge}"
    );
    assert!(
        y_ground > 0.2 && y_ground < 0.6,
        "ball off ledge must land on heightfield at y=0, got {y_ground}"
    );
    let top_pts = p.soft_body_points(soft_top).unwrap();
    let under_pts = p.soft_body_points(soft_under).unwrap();
    assert!(top_pts.points.iter().all(|q| q.is_finite() && q.y > 1.8));
    assert!(
        under_pts
            .points
            .iter()
            .all(|q| q.is_finite() && q.y > -0.2 && q.y < 2.1)
    );

    // Snapshot and restore with cliff stamps present.
    let mid = w.snapshot();
    run(&mut w, 30);
    let (mut w2, ..) = build();
    w2.restore(&mid).unwrap();
    run(&mut w2, 30);
    assert_eq!(w2.world_hash(), w.world_hash());
    assert_eq!(w2.snapshot(), w.snapshot());
}

#[test]
fn cooked_capsules_follow_instance_turn_scale_and_restore() {
    use og_core::math::quat_from_axis_angle;
    use og_physics_data::trimesh::bake_capsules;
    let (mut w, p) = world(Physics::default(), 9);
    let bytes = bake_capsules(&[
        [0., 0., 0., 0., 2., 0., 0.25],
        [0., 2., 0., 2., 2., 0., 0.1],
    ])
    .unwrap();
    p.set_baked_collider(901, &bytes).unwrap();
    p.set_instances(
        902,
        vec![(
            1,
            Vec3::X * 3.,
            quat_from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2),
            Vec3::splat(2.),
        )],
    )
    .unwrap();
    let c = Collider {
        shape: SHAPE_CAPSULES,
        mesh: 901,
        instances: 902,
        instance_kind: 1,
        offset: Vec3::Y,
        ..Default::default()
    };
    let frame = at(10., 0., 0.);
    let bounds = p.collider_bounds(&c, frame).unwrap();
    assert_eq!(bounds.len(), 2);
    assert!(bounds[0].1.abs_diff_eq(Vec3::new(13.5, 6.5, 0.5), 1e-4));
    spawn_static(&mut w, frame, c);
    w.step().unwrap();
    let top = |w: &World, x, z| {
        p.query(w)
            .unwrap()
            .raycast(&RaycastDesc {
                origin: Vec3::new(x, 10., z),
                direction: -Vec3::Y,
                max_distance: 20.,
                ..Default::default()
            })
            .unwrap()
            .map(|h| h.point.y)
    };
    assert!((top(&w, 13., 0.).unwrap() - 6.5).abs() < 1e-3);
    assert_eq!(top(&w, 16., 0.), None);
    let saved = w.snapshot();
    w.restore(&saved).unwrap();
    assert!((top(&w, 13., -3.).unwrap() - 6.2).abs() < 1e-3);
    p.set_baked_collider(
        901,
        &bake_capsules(&[[0., 0., 0., 0., 1., 0., 0.25]]).unwrap(),
    )
    .unwrap();
    w.step().unwrap();
    assert_eq!(top(&w, 13., -3.), None);
    assert!((top(&w, 13., 0.).unwrap() - 4.5).abs() < 1e-3);
    assert!(bake_capsules(&[[0.; 7]]).is_err());
}

#[test]
fn instanced_collider_rejects_composite_subshapes_without_panicking() {
    use og_core::glam::Quat;
    let (mut w, p) = world(Physics::default(), 9);
    p.set_instances(901, vec![(0u16, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)])
        .unwrap();
    p.set_mesh(
        902,
        MeshDesc {
            positions: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            indices: vec![[0, 1, 2]],
        },
    )
    .unwrap();
    let e = spawn_static(
        &mut w,
        at(0.0, 0.0, 0.0),
        Collider {
            shape: SHAPE_TRIMESH,
            mesh: 902,
            instances: 901,
            instance_kind: 0,
            ..Collider::default()
        },
    );
    let err = w.step().unwrap_err();
    assert_eq!(err.kind(), og_core::ErrorKind::Invalid);
    w.despawn(e).unwrap();

    p.set_polyline(
        903,
        PolylineDesc {
            positions: vec![Vec3::ZERO, Vec3::X],
            segments: vec![[0, 1]],
        },
    )
    .unwrap();
    spawn_static(
        &mut w,
        at(0.0, 0.0, 0.0),
        Collider {
            shape: SHAPE_POLYLINE,
            mesh: 903,
            instances: 901,
            instance_kind: 0,
            ..Collider::default()
        },
    );
    let err = w.step().unwrap_err();
    assert_eq!(err.kind(), og_core::ErrorKind::Invalid);
}

#[test]
fn snapshot_roundtrips_with_breakable_joints_and_underwater_state_together() {
    use og_core::glam::{Quat, Vec2};
    let lake = || WaterBody {
        entity: 1 << 40,
        sub_id: 0,
        position: Vec3::ZERO,
        depth: 50.0,
        shape: WaterShape::Plane {
            extent: Some((Vec2::splat(100.0), Quat::IDENTITY)),
            shore: None,
        },
        stirred: Default::default(),
    };
    let build = || {
        let (mut w, p) = world(Physics::default(), 13);
        p.set_waters(vec![lake()]);
        // Body submerged in the lake (populates EXT_UNDER = 9) AND held by a
        // breakable joint (populates EXT_JOINTS = 8) at the same time.
        let bob = spawn_body(
            &mut w,
            at(0.0, -1.0, 0.0),
            RigidBody {
                mass: 5.0,
                ..RigidBody::dynamic()
            },
            Collider::sphere(0.4),
        );
        w.insert(
            bob,
            Joint {
                kind: JOINT_BALL,
                anchor: Vec3::new(0.0, 1.0, 0.0),
                other_anchor: Vec3::new(0.0, 0.0, 0.0),
                break_force: 500.0,
                ..Joint::default()
            },
        )
        .unwrap();
        w.insert(bob, Buoyancy::default()).unwrap();
        (w, p, bob)
    };

    let (mut w, _, _) = build();
    run(&mut w, 20);
    let snap = w.snapshot();
    let hash = w.world_hash();
    run(&mut w, 20);

    let (mut w2, _, _) = build();
    w2.restore(&snap).unwrap();
    assert_eq!(w2.world_hash(), hash);
    run(&mut w2, 20);
    assert_eq!(w2.world_hash(), w.world_hash());
    assert_eq!(w2.snapshot(), w.snapshot());
}

/// The chunks of a field an edit went into, restored over the same heights:
/// whether they are the world's own, a fresh engine's, or, as a terrain
/// replays its edits, registered after the restore.
#[test]
fn an_edited_field_of_many_chunks_steps_on_as_the_saved_one() {
    const LAND: u64 = 77;
    // 3 by 2 chunks of 256 cells, half a meter each.
    let (columns, rows) = (600, 300);
    let land = |dug: bool| {
        let heights = (0..columns * rows).map(|i| {
            let (x, z) = (i % columns, i / columns);
            let hill = (x / 8 + z / 8) % 3;
            let hole = dug && (250..262).contains(&x) && (250..262).contains(&z);
            hill as f32 * 0.1 - if hole { 1.5 } else { 0.0 }
        });
        HeightfieldDesc {
            columns,
            rows,
            size: Vec2::new((columns - 1) as f32, (rows - 1) as f32) * 0.5,
            heights: heights.collect(),
            holes: None,
            stamps: Default::default(),
        }
    };
    let place = |i: u32| (Vec2::splat(i as f32) - Vec2::new(599.0, 299.0) * 0.5) * 0.5;
    let engine = |dug: bool| {
        let (w, p) = world(Physics::default(), 3);
        p.set_heightfield(LAND, land(dug)).unwrap();
        (w, p)
    };
    let (mut w, p) = engine(false);
    let ground = Collider {
        shape: SHAPE_HEIGHTFIELD,
        mesh: LAND,
        ..Collider::default()
    };
    spawn_static(&mut w, at(0.0, 0.0, 0.0), ground);
    // On the corner four chunks share, where it is dug, and around it.
    for i in 0..12 {
        let shape = [Collider::sphere(0.3), Collider::cuboid(Vec3::splat(0.6))][i as usize % 2];
        let by = Vec2::new((i % 4) as f32, (i / 4) as f32) * 1.4 - 2.0;
        let spot = place(256) + by;
        spawn_body(&mut w, at(spot.x, 1.0, spot.y), RigidBody::dynamic(), shape);
    }
    run(&mut w, 40);
    p.edit_heightfield(LAND, land(true), place(249), place(262))
        .unwrap();
    // Before the step that takes the edit in, after it, and later.
    for wait in [0, 1, 30] {
        run(&mut w, wait);
        let saved = w.snapshot();
        let hash = w.world_hash();
        let (mut fresh, _p) = engine(true);
        fresh.restore(&saved).unwrap();
        let (mut replayed, q) = engine(false);
        replayed.restore(&saved).unwrap();
        q.edit_heightfield(LAND, land(true), place(249), place(262))
            .unwrap();
        let mut hashes = Vec::new();
        for _ in 0..20 {
            w.step().unwrap();
            hashes.push(w.world_hash());
        }
        w.restore(&saved).unwrap();
        for (name, other) in [
            ("fresh", &mut fresh),
            ("replayed", &mut replayed),
            ("the same world", &mut w),
        ] {
            assert_eq!(other.world_hash(), hash, "{name}, restored");
            for (tick, hash) in hashes.iter().enumerate() {
                other.step().unwrap();
                assert_eq!(other.world_hash(), *hash, "{name}, tick {tick}");
            }
        }
        w.restore(&saved).unwrap();
    }
}
