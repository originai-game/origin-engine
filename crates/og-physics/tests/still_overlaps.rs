//! What a still collider stands in: the step makes no contact between two
//! bodies that forces do not move, so two buildings in each other are in no
//! contact list and are asked for by entity.

use crate::support;

use og_core::glam::Vec3;
use og_ecs::Entity;
use og_physics::*;
use support::*;

/// The entities `e` reaches into, with how deep.
fn into(p: &PhysicsSystem, e: Entity) -> Vec<(Entity, f32)> {
    p.still_overlaps(e)
        .iter()
        .map(|c| {
            assert_eq!(c.a, e.to_bits());
            (Entity::from_bits(c.b), -c.deepest_dist)
        })
        .collect()
}

#[test]
fn a_static_box_reports_what_it_stands_in_and_how_deep() {
    let (mut w, p) = world(Physics::default(), 1);
    let cube = || Collider::cuboid(Vec3::splat(4.0));
    let house = spawn_static(&mut w, at(0.0, 2.0, 0.0), cube());
    // Its east wall is 0.5 m inside this one; the next one stands 1 m clear.
    let east = spawn_static(&mut w, at(3.5, 2.0, 0.0), cube());
    spawn_static(&mut w, at(-5.0, 2.0, 0.0), cube());
    let lift = spawn_body(
        &mut w,
        at(0.0, 2.0, 3.0),
        RigidBody::kinematic(),
        Collider::cuboid(Vec3::new(1.0, 1.0, 2.5)),
    );
    // A zone and a falling crate in the house are not this question's.
    let mut zone = cube();
    zone.sensor = true;
    spawn_static(&mut w, at(0.0, 2.0, 0.0), zone);
    spawn_body(
        &mut w,
        at(0.0, 4.4, 0.0),
        RigidBody::dynamic(),
        Collider::cuboid(Vec3::ONE),
    );
    w.step().unwrap();

    let contacts = p.dump().unwrap().contacts;
    assert!(
        !contacts
            .iter()
            .any(|c| !c.sensor && [c.a, c.b].contains(&east.to_bits())),
        "the step has no contact between the two houses"
    );
    let hits = into(&p, house);
    let mut found: Vec<_> = hits.iter().map(|h| h.0).collect();
    found.sort_by_key(|e| e.to_bits());
    assert_eq!(found, [east, lift]);
    let depth = hits.iter().find(|h| h.0 == east).unwrap().1;
    assert!((depth - 0.5).abs() < 1e-3, "{depth}");
    let normal = p
        .still_overlaps(house)
        .iter()
        .find(|c| c.b == east.to_bits())
        .unwrap()
        .normal;
    assert!(normal.x > 0.99, "from the house into the other: {normal}");
}

#[test]
fn triangle_mesh_buildings_report_each_other() {
    let (mut w, p) = world(Physics::default(), 1);
    p.set_mesh(42, support::pile::octahedron(1.0)).unwrap();
    let a = spawn_static(&mut w, at(0.0, 0.0, 0.0), Collider::trimesh(42));
    let b = spawn_static(&mut w, at(1.5, 0.0, 0.0), Collider::trimesh(42));
    let clear = spawn_static(&mut w, at(-2.5, 0.0, 0.0), Collider::trimesh(42));
    w.step().unwrap();
    assert!(into(&p, a).iter().all(|h| h.0 == b && h.1 > 0.01));
    assert_eq!(into(&p, a).len(), 1);
    assert_eq!(into(&p, b).len(), 1);
    assert_eq!(into(&p, clear), []);
}
