//! A query between an edit and the next step answers over the colliders that
//! step would build, and the step computes what it would have without it.
//!
//! Ways this could fail, each caught here: the query takes an edit as done
//! without doing it, so no later step does either (a door made a sensor
//! stays solid); it builds a collider the step builds otherwise (a terrain
//! without its cliffs), or without its contact hooks; it takes colliders in
//! before the step would, so the solver meets them in another order.

use crate::support::*;
use og_core::Reflect;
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

/// What rays down and along x through the slab and the terrain meet.
fn seen(p: &PhysicsSystem, w: &World) -> Vec<Option<(Entity, Vec3, Vec3)>> {
    let q = p.query(w).unwrap();
    let down = (0..70).map(|i| {
        let from = Vec3::new(i as f32 * 0.7 - 6.0, 20.0, (i % 5) as f32 * 0.4 - 0.8);
        (from, -Vec3::Y)
    });
    let along = (0..8).map(|i| (Vec3::new(20.0, i as f32 * 0.7 + 0.2, 0.1), Vec3::X));
    down.chain(along)
        .map(|(origin, direction)| {
            let desc = RaycastDesc {
                origin,
                direction,
                ..Default::default()
            };
            let hit = q.raycast(&desc).unwrap()?;
            Some((hit.entity, hit.point, hit.normal))
        })
        .collect()
}

#[test]
fn a_query_after_an_edit_sees_the_colliders_a_step_builds() {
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
        let before = seen(&p, &stepped);
        edit(&mut stepped, e);
        stepped.step().unwrap();
        let expected = (seen(&p, &stepped), p.dump_colliders());
        assert_ne!(before, expected.0, "{name}: the edit does nothing");

        let (mut queried, p, e) = slab();
        edit(&mut queried, e);
        if seen(&p, &queried) != expected.0 {
            wrong.push((name, "as the query saw it"));
        }
        queried.step().unwrap();
        if (seen(&p, &queried), p.dump_colliders()) != expected {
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

#[test]
fn a_query_between_ticks_changes_nothing_a_step_computes() {
    let hash = |profile: u32, query: bool| {
        let (mut w, p) = world(
            Physics {
                profile,
                ..Physics::default()
            },
            5,
        );
        floor(&mut w);
        let gone = spawn_static(&mut w, at(9.0, 1.0, 0.0), Collider::sphere(1.0));
        if query {
            p.query(&w).unwrap();
        }
        run(&mut w, 2);
        w.despawn(gone).unwrap();
        for i in 0..4 {
            let ramp = rotated(
                at(i as f32 * 1.5, 0.5, 0.0),
                og_core::math::quat_from_axis_angle(Vec3::Z, 0.2 * i as f32),
            );
            spawn_static(&mut w, ramp, Collider::cuboid(Vec3::new(2.0, 0.3, 2.0)));
        }
        let mut bodies = Vec::new();
        for i in 0..12 {
            let x = (i % 4) as f32 * 1.1;
            let t = at(x, 2.0 + (i / 4) as f32 * 1.05, (i % 2) as f32 * 0.2);
            let shape = Collider::cuboid(Vec3::ONE);
            bodies.push(spawn_body(&mut w, t, RigidBody::dynamic(), shape));
        }
        if query {
            p.query(&w).unwrap();
        }
        // What a query saw may be gone again before the step.
        let brief = spawn_static(&mut w, at(0.0, 9.0, 0.0), Collider::sphere(0.5));
        if query {
            p.query(&w).unwrap();
        }
        w.despawn(brief).unwrap();
        run(&mut w, 300);
        let at: Vec<Vec3> = bodies.iter().map(|&e| transform(&w, e).position).collect();
        (w.world_hash(), at)
    };
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (alone, queried) = (hash(profile, false), hash(profile, true));
        assert_eq!(alone, queried, "{profile}D");
    }
}

#[test]
fn a_system_that_reads_the_bodies_queries_what_was_spawned_since_the_step() {
    let (mut w, p, _) = slab();
    spawn_static(&mut w, at(50.0, 0.0, 0.0), Collider::sphere(1.0));
    // What a query gathers, without the settings, which it has no use for.
    let (mut desc, _) = p.query_system();
    desc.name = "game".into();
    desc.reads.retain(|name| name != Physics::NAME);
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let (physics, said) = (p.clone(), seen.clone());
    w.add_system(desc, move |ctx| {
        let hit = physics.tick_query_synced(ctx)?.raycast(&RaycastDesc {
            origin: Vec3::new(50.0, 20.0, 0.0),
            direction: -Vec3::Y,
            ..Default::default()
        })?;
        *said.lock().unwrap() = Some(hit.is_some());
        Ok(())
    })
    .unwrap();
    w.step().unwrap();
    assert_eq!(*seen.lock().unwrap(), Some(true));
}

/// Where a surface that moved past `at` in the last tick took it.
fn passed(p: &PhysicsSystem, at: Vec3) -> Option<Vec3> {
    let q = p.tick_query().unwrap();
    q.with_rays(|r| r.passed(at, &QueryFilter::default()))
        .map(|(to, _)| to)
}

#[test]
fn a_surface_passes_a_point_only_in_the_tick_it_moves() {
    let (mut w, p, slab) = slab();
    let lift = spawn_body(
        &mut w,
        at(20.0, 0.0, 0.0),
        RigidBody {
            kind: BODY_KINEMATIC,
            ..Default::default()
        },
        Collider::cuboid(Vec3::new(4.0, 1.0, 2.0)),
    );
    run(&mut w, 2);
    for (who, x) in [(slab, 0.0), (lift, 20.0)] {
        let (on, beneath) = (Vec3::new(x, 0.55, 0.0), Vec3::new(x, -0.52, 0.0));
        assert_eq!(passed(&p, on), None, "at rest");
        w.insert(who, at(x, 0.1, 0.0)).unwrap();
        run(&mut w, 1);
        let to = passed(&p, on).expect("it went past the point");
        assert!((to - Vec3::new(x, 0.6, 0.0)).length() < 1e-4, "{to}");
        // It left the one beneath behind, and one inside was in it before.
        assert_eq!(passed(&p, beneath), None);
        assert_eq!(passed(&p, Vec3::new(x, 0.45, 0.0)), None);
        w.hit_stop(1).unwrap();
        run(&mut w, 1);
        assert_eq!(passed(&p, on), None, "in a tick that steps nothing");
    }
}
