//! R9's garments on skinned characters (og.Garment), through the world: the
//! host registers a rig and hands in the skin's pose before every step, as
//! og-runtime's garment system does.
//!
//! Ways this could fail, each caught below: the points are not world
//! state, so a restore mid-swing goes on differently; two runs differ; a
//! garment given no pose moves anyway.

use crate::support;

use og_core::capsule::Capsule;
use og_core::glam::Vec3;
use og_ecs::{Entity, World};
use og_physics::*;

/// A cape of 7 × 8 points 0.1 apart in the xy plane at z -0.2, from y 1
/// down, its normals away from the body (-z), every point free.
fn cape() -> (GarmentRig, Vec<Vec3>) {
    let (columns, rows) = (7u32, 8u32);
    let mut rest = Vec::new();
    for r in 0..rows {
        for c in 0..columns {
            rest.push(Vec3::new(c as f32 * 0.1, 1.0 - r as f32 * 0.1, -0.2));
        }
    }
    let mut triangles = Vec::new();
    for r in 0..rows - 1 {
        for c in 0..columns - 1 {
            let a = r * columns + c;
            triangles.push([a, a + columns, a + 1]);
            triangles.push([a + 1, a + columns, a + columns + 1]);
        }
    }
    let n = rest.len();
    (
        GarmentRig {
            rest: rest.clone(),
            triangles,
            freedom: vec![1.0; n],
            ..Default::default()
        },
        rest,
    )
}

/// The skin's pose at `tick`: the cape on a body that sways along z.
fn pose(rest: &[Vec3], tick: u64, at: Vec3) -> GarmentPose {
    let sway = Vec3::new(
        if tick >= 60 { 3.0 } else { 0.0 },
        0.0,
        og_core::math::sin(tick as f32 * 0.15) * 0.6,
    );
    GarmentPose {
        targets: rest.iter().map(|p| *p + at + sway).collect(),
        start: vec![],
        normals: vec![Vec3::NEG_Z; rest.len()],
        scale: 1.0,
        capsules: vec![Capsule {
            a: at + sway + Vec3::new(0.3, 0.3, 0.0),
            b: at + sway + Vec3::new(0.3, 1.0, 0.0),
            radius_a: 0.22,
            radius_b: 0.25,
        }],
    }
}

fn world(settings: Physics) -> (World, PhysicsSystem) {
    let (w, p) = support::world(settings, 5);
    (w, p)
}

#[test]
fn moving_capsule_crosses_a_free_vertex_between_ticks() {
    let (mut w, p) = world(Physics::default());
    let e = w
        .spawn((Garment {
            pin_top: 0.,
            gravity_scale: 0.,
            max_distance: 1.,
            radius: 0.,
            substeps: 1,
            ..Default::default()
        },))
        .unwrap();
    let rest = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
    p.set_garment_rig(
        e,
        1,
        GarmentRig {
            rest: rest.clone(),
            triangles: vec![[0, 1, 2]],
            freedom: vec![1., 0., 0.],
            ..Default::default()
        },
    )
    .unwrap();
    for z in [-0.2, 0.2] {
        p.set_garment_pose(
            e,
            GarmentPose {
                targets: rest.clone(),
                start: vec![],
                normals: vec![Vec3::Z; 3],
                scale: 1.,
                capsules: vec![Capsule {
                    a: Vec3::new(0., -0.5, z),
                    b: Vec3::new(0., 0.5, z),
                    radius_a: 0.05,
                    radius_b: 0.05,
                }],
            },
        );
        w.step().unwrap();
    }
    let points = p.garment_points(e).unwrap().points;
    assert!((points[0].z - 0.25).abs() < 1e-5);
    assert_eq!(points[1..], rest[1..]);
}

#[test]
fn garment_contact_separates_panels_without_moving_pins() {
    let run = |split: bool, thickness: f32| {
        let (mut w, p) = world(Physics::default());
        let points = [
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            Vec3::new(0.25, 0.25, 0.002),
            Vec3::new(0.5, 0.25, 0.002),
            Vec3::new(0.25, 0.5, 0.002),
        ];
        let mut entities = Vec::new();
        for (index, part) in points.chunks(if split { 3 } else { 6 }).enumerate() {
            let e = w
                .spawn((Garment {
                    gravity_scale: 0.,
                    pin_top: 0.,
                    thickness,
                    ..Default::default()
                },))
                .unwrap();
            let rig = GarmentRig {
                rest: part.to_vec(),
                triangles: (0..part.len() as u32)
                    .step_by(3)
                    .map(|i| [i, i + 1, i + 2])
                    .collect(),
                freedom: part.iter().map(|v| f32::from(v.z > 0.)).collect(),
                ..Default::default()
            };
            p.set_garment_rig(e, index as u64 + 1, rig).unwrap();
            p.set_garment_pose(
                e,
                GarmentPose {
                    targets: part.to_vec(),
                    start: vec![],
                    normals: vec![Vec3::Z; part.len()],
                    scale: 1.,
                    capsules: vec![],
                },
            );
            entities.push(e);
        }
        w.step().unwrap();
        let result: Vec<_> = entities
            .iter()
            .flat_map(|&e| p.garment_points(e).unwrap().points)
            .collect();
        assert_eq!(result[..3], points[..3]);
        result[3].z
    };
    for split in [false, true] {
        assert!((run(split, 0.) - 0.002).abs() < 1e-6);
        assert!((run(split, 0.02) - 0.02).abs() < 1e-5);
    }
}

/// Steps `ticks` ticks from the world's tick, handing in each one's pose.
fn walk(w: &mut World, p: &PhysicsSystem, e: Entity, rest: &[Vec3], at: Vec3, ticks: u64) {
    for _ in 0..ticks {
        let tick = w.time().tick;
        let mut garment = w.get::<Garment>(e).unwrap();
        garment.substeps = if tick < 30 {
            1
        } else if tick < 70 {
            4
        } else {
            2
        };
        w.insert(e, garment).unwrap();
        p.set_garment_pose(e, pose(rest, tick, at));
        w.step().unwrap();
    }
}

#[test]
fn garments_are_world_state_identical_across_runs_and_after_a_restore() {
    let (rig, rest) = cape();
    let start = || {
        let (mut w, p) = world(Physics::default());
        let e = w
            .spawn((Garment {
                backstop_radius: 0.3,
                teleport_distance: 2.0,
                drag: 0.1,
                lift: 0.05,
                wind: Vec3::new(0.0, 0.0, -1.0),
                ..Garment::default()
            },))
            .unwrap();
        p.set_garment_rig(e, 42, rig.clone()).unwrap();
        (w, p, e)
    };
    let (mut w1, p1, e) = start();
    walk(&mut w1, &p1, e, &rest, Vec3::ZERO, 40);
    let mid = w1.snapshot();
    walk(&mut w1, &p1, e, &rest, Vec3::ZERO, 60);
    let end = p1.garment_points(e).unwrap();
    assert!(end.points.iter().all(|p| p.is_finite()));
    // It moved off the skin: the hem swings.
    let off = end
        .points
        .iter()
        .zip(&end.targets)
        .fold(0.0f32, |m, (p, t)| m.max((*p - *t).length()));
    assert!(off > 0.02, "the cape never left the skin ({off})");
    let (mut w2, p2, e2) = start();
    walk(&mut w2, &p2, e2, &rest, Vec3::ZERO, 100);
    assert_eq!(p2.garment_points(e2).unwrap(), end, "two runs differ");
    assert_eq!(w1.world_hash(), w2.world_hash());
    // Restored into a fresh world: the host registers the rig again (an
    // asset), the points come from the save.
    let (mut w3, p3, _) = start();
    w3.restore(&mid).unwrap();
    p3.set_garment_rig(e, 42, rig.clone()).unwrap();
    walk(&mut w3, &p3, e, &rest, Vec3::ZERO, 60);
    assert_eq!(p3.garment_points(e).unwrap(), end, "a restored run differs");
    assert_eq!(w3.world_hash(), w1.world_hash());
    // A tick with no pose keeps the points.
    w1.step().unwrap();
    assert_eq!(p1.garment_points(e).unwrap().points, end.points);
}

/// A hem that falls on a light plate gives it no more than its own speed:
/// each point struck it as if nothing had yet moved it.
#[test]
fn a_garment_drives_a_body_no_faster_than_it_falls() {
    let (mut w, p) = world(Physics::default());
    let body = RigidBody {
        mass: 0.05,
        gravity_scale: 0.0,
        ..RigidBody::dynamic()
    };
    let plate = Collider::cuboid(Vec3::new(4.0, 0.1, 4.0));
    let plate = support::spawn_body(&mut w, support::at(0.3, -0.5, 0.35), body, plate);
    let (rig, rest) = cape();
    // The cape laid flat, held by nothing within 5 m.
    let flat = |p: &Vec3| Vec3::new(p.x, 0.0, 1.0 - p.y);
    let targets: Vec<Vec3> = rest.iter().map(flat).collect();
    let garment = Garment {
        pin_top: 0.0,
        max_distance: 5.0,
        radius: 0.03,
        ..Garment::default()
    };
    let e = w.spawn((garment,)).unwrap();
    // The cape must pass its excluded plate to reach the light one.
    let excluded = support::spawn_static(
        &mut w,
        support::at(0.3, -0.2, 0.35),
        Collider::cuboid(Vec3::new(4.0, 0.01, 4.0)),
    );
    let mut hook = ContactHook::default();
    hook.ignore.push(excluded.to_bits()).unwrap();
    w.insert(e, hook).unwrap();
    let rig = GarmentRig {
        rest: targets.clone(),
        ..rig
    };
    p.set_garment_rig(e, 1, rig).unwrap();
    for tick in 1..=60 {
        let pose = GarmentPose {
            targets: targets.clone(),
            start: vec![],
            normals: vec![Vec3::Y; targets.len()],
            scale: 1.0,
            capsules: vec![],
        };
        p.set_garment_pose(e, pose);
        w.step().unwrap();
        let falling = 9.81 * tick as f32 / 60.0;
        let pushed = -support::velocity(&w, plate).linear.y;
        assert!(
            pushed < falling * 1.05,
            "tick {tick}: {pushed} m/s by a hem at {falling}"
        );
    }
    let pushed = -support::velocity(&w, plate).linear.y;
    assert!(pushed > 1.0, "it was struck: {pushed}");
}

/// A skirt on a body that drops and stands up again: with one pass a step
/// the links alone let it run out to several times its length. It gives no
/// further than its fabric, a tenth.
#[test]
fn free_cloth_hangs_no_longer_than_it_is_however_few_the_passes() {
    let (mut w, p) = world(Physics::default());
    let (mut rig, rest) = cape();
    let top = rest.iter().fold(f32::MIN, |m, p| m.max(p.y));
    for (f, p) in rig.freedom.iter_mut().zip(&rest) {
        *f = if p.y > top - 0.05 { 0.0 } else { 1.0 };
    }
    let e = w
        .spawn((Garment {
            pin_top: 0.0,
            max_distance: 5.0,
            iterations: 1,
            substeps: 4,
            ..Default::default()
        },))
        .unwrap();
    p.set_garment_rig(e, 1, rig).unwrap();
    for tick in 0..240u64 {
        let down = 0.5 - 0.5 * og_core::math::cos(tick as f32 * 0.1);
        let by = Vec3::new(0.0, -0.6 * down, 0.0);
        p.set_garment_pose(
            e,
            GarmentPose {
                targets: rest.iter().map(|p| *p + by).collect(),
                start: vec![],
                normals: vec![Vec3::NEG_Z; rest.len()],
                scale: 1.0,
                capsules: vec![],
            },
        );
        w.step().unwrap();
        let now = p.garment_points(e).unwrap().points;
        for (k, (now, rest)) in now.iter().zip(&rest).enumerate() {
            let held = (rest.with_y(top) + by).distance(*now);
            let long = top - rest.y;
            assert!(
                held <= long * 1.1 + 1e-3,
                "point {k}: {held} m from its {long} m"
            );
        }
    }
}
