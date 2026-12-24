//! A query between an edit and the next step answers over the colliders that
//! step would build, and leaves the step nothing it would have done itself.
//!
//! Ways this could fail, each caught here: the query takes an edit as done
//! without doing it, so no later step does either (a door made a sensor
//! stays solid); it builds a collider the step builds otherwise (a terrain
//! without its cliffs); it builds one without its contact hooks.

use crate::support::*;
use og_core::glam::{Quat, Vec2, Vec3};
use og_ecs::{Entity, World};
use og_physics::*;

const SET: u64 = 21;
const OTHER_SET: u64 = 22;
const FIELD: u64 = 7;

/// A stepped world with a 4 × 1 × 2 slab, whose assets the step has taken in.
fn slab() -> (World, PhysicsSystem, Entity) {
    let (mut w, p) = world(Physics::default(), 5);
    let one = |x: f32| (0u16, Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
    p.set_instances(SET, vec![one(-3.0), one(3.0)]).unwrap();
    p.set_instances(OTHER_SET, vec![one(0.0), one(8.0), one(12.0)])
        .unwrap();
    p.set_heightfield(
        FIELD,
        HeightfieldDesc {
            columns: 5,
            rows: 5,
            size: Vec2::splat(20.0),
            heights: vec![0.0; 25].into(),
            holes: None,
            // A wall 6 m high across x = 2, facing -x.
            stamps: [[
                Vec3::new(2.0, 0.0, -5.0),
                Vec3::new(2.0, 0.0, 5.0),
                Vec3::new(2.0, 6.0, 0.0),
            ]]
            .into(),
        },
    )
    .unwrap();
    let slab = spawn_static(
        &mut w,
        at(0.0, 0.0, 0.0),
        Collider::cuboid(Vec3::new(4.0, 1.0, 2.0)),
    );
    run(&mut w, 2);
    (w, p, slab)
}

#[test]
fn a_query_after_an_edit_leaves_the_colliders_a_step_builds() {
    type Edit = fn(&mut World, Entity);
    fn collider(w: &mut World, e: Entity, edit: impl FnOnce(&mut Collider)) {
        let mut c = w.get::<Collider>(e).unwrap();
        edit(&mut c);
        w.insert(e, c).unwrap();
    }
    let edits: [(&str, Edit); 6] = [
        ("sensor", |w, e| collider(w, e, |c| c.sensor = true)),
        ("quaternion", |w, e| {
            collider(w, e, |c| {
                c.quaternion = Quat::from_xyzw(0.0, 0.5f32.sqrt(), 0.0, 0.5f32.sqrt())
            })
        }),
        ("size", |w, e| {
            collider(w, e, |c| c.size = Vec3::new(1.0, 3.0, 1.0))
        }),
        ("instances", |w, e| collider(w, e, |c| c.instances = SET)),
        ("other instances", |w, e| {
            collider(w, e, |c| c.instances = SET);
            w.step().unwrap();
            collider(w, e, |c| c.instances = OTHER_SET);
        }),
        ("terrain with a cliff", |w, _| {
            spawn_static(
                w,
                at(30.0, 0.0, 0.0),
                Collider {
                    shape: SHAPE_HEIGHTFIELD,
                    mesh: FIELD,
                    ..Collider::default()
                },
            );
        }),
    ];
    let mut wrong = Vec::new();
    for (name, edit) in edits {
        let (mut stepped, p, e) = slab();
        let before = p.dump_colliders();
        edit(&mut stepped, e);
        stepped.step().unwrap();
        let expected = p.dump_colliders();
        assert_ne!(before, expected, "{name}: the edit does nothing");

        let (mut queried, p, e) = slab();
        edit(&mut queried, e);
        p.query(&queried).unwrap();
        if p.dump_colliders() != expected {
            wrong.push((name, "as the query saw it"));
        }
        queried.step().unwrap();
        if p.dump_colliders() != expected {
            wrong.push((name, "after the step"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_collider_a_query_rebuilt_keeps_its_contact_hooks() {
    let carried = |query: bool| {
        let (mut w, p) = world(Physics::default(), 5);
        let belt = floor(&mut w);
        w.insert(
            belt,
            ContactHook {
                surface_velocity: Vec3::new(2.0, 0.0, 0.0),
                ..ContactHook::default()
            },
        )
        .unwrap();
        let crate_ = spawn_body(
            &mut w,
            at(0.0, 0.5, 0.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::ONE),
        );
        run(&mut w, 2);
        w.insert(belt, Collider::cuboid(Vec3::new(60.0, 1.0, 60.0)))
            .unwrap();
        if query {
            p.query(&w).unwrap();
        }
        run(&mut w, 60);
        velocity(&w, crate_).linear.x
    };
    for query in [false, true] {
        let speed = carried(query);
        assert!(speed > 1.5, "queried {query}: the belt carries at {speed}");
    }
}

#[test]
fn a_query_names_the_surface_of_a_new_bodys_child_collider() {
    let (mut w, p, _) = slab();
    let body = w.spawn((at(0.0, 10.0, 0.0), RigidBody::dynamic())).unwrap();
    let child = w
        .spawn((
            at(0.0, 0.0, 0.0),
            Parent {
                entity: body.to_bits(),
            },
            Collider {
                surface_tag: 7,
                ..Collider::sphere(0.5)
            },
        ))
        .unwrap();
    let hit = p
        .query(&w)
        .unwrap()
        .raycast(&RaycastDesc {
            origin: Vec3::new(0.0, 20.0, 0.0),
            direction: -Vec3::Y,
            ..Default::default()
        })
        .unwrap()
        .expect("the new body");
    assert_eq!((hit.entity, hit.body, hit.surface_tag), (child, body, 7));
}
