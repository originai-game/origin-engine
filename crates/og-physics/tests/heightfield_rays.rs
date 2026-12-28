//! A ray down onto a height field hits it wherever it lands, a sample
//! point (where several cells' triangles meet) included, and answers what
//! the field is made of there.

use crate::support::*;
use og_core::glam::{Vec2, Vec3};
use og_physics::*;
use std::sync::{Arc, Mutex};

#[test]
fn a_ray_down_at_every_sample_point_of_a_height_field_hits_at_its_height() {
    let (columns, rows) = (13u32, 11u32);
    let heights: Arc<[f32]> = (0..columns * rows)
        .map(|i| {
            let (c, r) = ((i % columns) as f32, (i / columns) as f32);
            og_core::math::sin(c * 0.7) * 1.3 + og_core::math::cos(r * 0.45) * 0.8 + 0.31 * c
                - 0.17 * r
        })
        .collect();
    let size = Vec2::new(12.0, 10.0);
    for (centre, scale) in [
        (Vec3::ZERO, Vec3::ONE),
        (Vec3::new(-6.0, 0.4, 3.0), Vec3::new(1.0, 1.0, 1.0)),
        (Vec3::new(37.5, -2.0, -11.25), Vec3::new(2.0, 1.5, 3.0)),
    ] {
        let (mut w, p) = world(Physics::default(), 3);
        p.set_heightfield(
            7,
            HeightfieldDesc {
                columns,
                rows,
                size,
                heights: heights.clone(),
                holes: None,
                stamps: Default::default(),
            },
        )
        .unwrap();
        let mut t = at(centre.x, centre.y, centre.z);
        t.scale = scale;
        spawn_static(
            &mut w,
            t,
            Collider {
                shape: SHAPE_HEIGHTFIELD,
                mesh: 7,
                ..Collider::default()
            },
        );
        w.step().unwrap();
        let q = p.query(&w).unwrap();
        let mut missed = Vec::new();
        for r in 0..rows {
            for c in 0..columns {
                let local = Vec2::new(
                    c as f32 * size.x / (columns - 1) as f32 - size.x / 2.0,
                    r as f32 * size.y / (rows - 1) as f32 - size.y / 2.0,
                );
                let x = centre.x + local.x * scale.x;
                let z = centre.z + local.y * scale.z;
                let y = centre.y + heights[(r * columns + c) as usize] * scale.y;
                let hit = q
                    .raycast(&RaycastDesc {
                        origin: Vec3::new(x, y + 20.0, z),
                        direction: -Vec3::Y,
                        max_distance: 40.0,
                        ..Default::default()
                    })
                    .unwrap();
                match hit {
                    Some(h) if (h.point.y - y).abs() < 1e-3 => {}
                    other => missed.push((c, r, other.map(|h| h.point.y))),
                }
            }
        }
        assert!(
            missed.is_empty(),
            "at {centre} scaled {scale}: rays at samples (column, row, hit) {missed:?}"
        );
    }
    // In 2D a field is its first row's profile.
    let (mut w, p) = world(
        Physics {
            profile: PROFILE_2D,
            ..Default::default()
        },
        3,
    );
    p.set_heightfield(
        7,
        HeightfieldDesc {
            columns,
            rows,
            size,
            heights: heights.clone(),
            holes: None,
            stamps: Default::default(),
        },
    )
    .unwrap();
    spawn_static(
        &mut w,
        at(0.0, 0.0, 0.0),
        Collider {
            shape: SHAPE_HEIGHTFIELD,
            mesh: 7,
            ..Collider::default()
        },
    );
    w.step().unwrap();
    let q = p.query(&w).unwrap();
    let missed: Vec<_> = (0..columns)
        .filter_map(|c| {
            let x = c as f32 * size.x / (columns - 1) as f32 - size.x / 2.0;
            let y = heights[c as usize];
            let hit = q
                .raycast(&RaycastDesc {
                    origin: Vec3::new(x, y + 20.0, 0.0),
                    direction: -Vec3::Y,
                    max_distance: 40.0,
                    ..Default::default()
                })
                .unwrap();
            (hit.is_none_or(|h| (h.point.y - y).abs() >= 1e-3))
                .then_some((c, hit.map(|h| h.point.y)))
        })
        .collect();
    assert!(
        missed.is_empty(),
        "in 2D: rays at samples (column, hit) {missed:?}"
    );
}

/// Material 5 west of the field's own x = 0, the collider's east of it, on a
/// field moved, turned a quarter and stretched, its scale unlike on each axis.
#[test]
fn a_contact_and_a_ray_on_a_height_field_answer_its_material_at_the_point() {
    let (mut w, p) = world(Physics::default(), 3);
    p.set_heightfield(
        7,
        HeightfieldDesc {
            columns: 9,
            rows: 5,
            size: Vec2::new(8.0, 4.0),
            heights: vec![0.5; 45].into(),
            holes: None,
            stamps: Default::default(),
        },
    )
    .unwrap();
    let normals = Arc::new(Mutex::new(Vec::new()));
    let seen = normals.clone();
    p.set_ground(
        7,
        Some(GroundKind {
            at: Arc::new(move |g| {
                seen.lock().unwrap().push(g.normal);
                Ground {
                    tag: if g.at.x < 0.0 { 5 } else { 0 },
                    ..Ground::default()
                }
            }),
            soft: false,
            dusty: false,
        }),
    );
    let (turn, scale) = (
        og_core::math::quat_from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2),
        Vec3::new(2.0, 1.5, 3.0),
    );
    let place = |x: f32, z: f32| Vec3::new(10.0, 2.0, -4.0) + turn * (Vec3::new(x, 0.5, z) * scale);
    let mut t = rotated(at(10.0, 2.0, -4.0), turn);
    t.scale = scale;
    let ground = Collider {
        shape: SHAPE_HEIGHTFIELD,
        mesh: 7,
        surface_tag: 9,
        ..Collider::default()
    };
    // One ball before the field and one after: it is either side of a pair.
    let ball = |w: &mut og_ecs::World, x: f32| {
        let mut t = at(0.0, 0.0, 0.0);
        t.position = place(x, 1.0) + Vec3::Y * 0.8;
        let collider = Collider {
            surface_tag: 3,
            ..Collider::sphere(0.5)
        };
        spawn_body(w, t, RigidBody::default(), collider)
    };
    let west = ball(&mut w, -1.0);
    let field = spawn_static(&mut w, t, ground);
    let east = ball(&mut w, 1.0);
    let hits = Arc::new(Mutex::new(Vec::new()));
    let log = hits.clone();
    w.add_system(
        og_ecs::SystemDesc::new("hits").read::<CollisionStarted>(),
        move |ctx| {
            log.lock()
                .unwrap()
                .extend(ctx.events::<CollisionStarted>()?);
            Ok(())
        },
    )
    .unwrap();
    run(&mut w, 60);
    let hits = hits.lock().unwrap();
    for (ball, ground) in [(west, 5), (east, 9)] {
        let hit = (hits.iter())
            .find(|h| h.a == ball.to_bits() || h.b == ball.to_bits())
            .expect("the ball lands");
        for (e, tag) in [(hit.a, hit.surface_tag_a), (hit.b, hit.surface_tag_b)] {
            let own = if e == field.to_bits() { ground } else { 3 };
            assert_eq!(tag, own, "{hit:?}");
        }
    }
    let q = p.query(&w).unwrap();
    for (x, tag) in [(-3.4, 5), (-0.3, 5), (0.3, 9), (3.4, 9)] {
        let hit = q
            .raycast(&RaycastDesc {
                origin: place(x, -1.6) + Vec3::Y * 3.0,
                direction: -Vec3::Y,
                max_distance: 9.0,
                ..Default::default()
            })
            .unwrap()
            .expect("the field");
        assert_eq!(hit.surface_tag, tag, "at x {x}");
    }
    for n in normals.lock().unwrap().iter() {
        assert!(n.y > 0.9, "a normal into the ground: {n}");
    }
}

/// A level field's box has no thickness, so where a ray leaves the box and
/// where it meets the triangles differ by rounding alone.
#[test]
fn a_ray_down_onto_a_level_field_turned_and_stretched_hits_it() {
    let (turn, scale) = (
        og_core::math::quat_from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2),
        Vec3::new(2.0, 1.5, 3.0),
    );
    for height in [0.0, 0.5, 0.7, 13.3] {
        let (mut w, p) = world(Physics::default(), 3);
        p.set_heightfield(
            7,
            HeightfieldDesc {
                columns: 9,
                rows: 5,
                size: Vec2::new(8.0, 4.0),
                heights: vec![height; 45].into(),
                holes: None,
                stamps: Default::default(),
            },
        )
        .unwrap();
        let mut t = rotated(at(10.0, 2.0, -4.0), turn);
        t.scale = scale;
        spawn_static(
            &mut w,
            t,
            Collider {
                shape: SHAPE_HEIGHTFIELD,
                mesh: 7,
                ..Collider::default()
            },
        );
        w.step().unwrap();
        let q = p.query(&w).unwrap();
        for k in 0..32 {
            let local = Vec3::new((k % 8) as f32 - 3.4, height, (k / 8) as f32 - 1.6);
            let on = t.position + turn * (local * scale);
            let hit = q
                .raycast(&RaycastDesc {
                    origin: on + Vec3::Y * 3.0,
                    direction: -Vec3::Y,
                    max_distance: 9.0,
                    ..Default::default()
                })
                .unwrap();
            assert!(
                hit.is_some_and(|h| (h.point.y - on.y).abs() < 1e-3),
                "{height} high at {local}: {hit:?}"
            );
        }
    }
}
