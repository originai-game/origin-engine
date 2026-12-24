//! A ray down onto a height field hits it wherever it lands, a sample
//! point (where several cells' triangles meet) included.

use crate::support::*;
use og_core::glam::{Vec2, Vec3};
use og_physics::*;
use std::sync::Arc;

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
