//! What an entity touches and how hard ([`PhysicsSystem::contacts`]): the
//! forces are those that hold the body, in newtons at any substep count, and
//! no contact outlives the world it was in.

use crate::support::*;
use og_core::glam::{Vec2, Vec3};
use og_ecs::{Entity, World};
use og_physics::*;

fn touches(w: &World, p: &PhysicsSystem, e: Entity) -> Vec<Touch> {
    p.contacts(e, &|e| w.is_alive(e))
}

fn profiles() -> [Physics; 2] {
    [Physics::profile_3d(), Physics::profile_2d()]
}

fn near(got: Vec3, want: Vec3, within: f32, what: &str) {
    assert!((got - want).length() <= within, "{what}: {got}, not {want}");
}

/// A 2 kg box of `friction` on a slope of 20°, let go, and the slope.
fn on_a_slope(settings: Physics, friction: f32) -> (World, PhysicsSystem, Entity, Entity, Vec3) {
    let (mut w, p) = world(settings, 1);
    let turn = og_core::math::quat_from_axis_angle(Vec3::Z, 20f32.to_radians());
    let up = turn * Vec3::Y;
    let rough = |c: Collider| Collider { friction, ..c };
    let slope = spawn_static(
        &mut w,
        rotated(at(0.0, 0.0, 0.0), turn),
        rough(Collider::cuboid(Vec3::new(40.0, 1.0, 4.0))),
    );
    let on = up * 1.0;
    let b = spawn_body(
        &mut w,
        rotated(at(on.x, on.y, 0.0), turn),
        RigidBody {
            mass: 2.0,
            ..RigidBody::dynamic()
        },
        rough(Collider::cuboid(Vec3::ONE)),
    );
    (w, p, b, slope, up)
}

#[test]
fn a_box_held_on_a_slope_is_pushed_and_dragged_by_its_weight() {
    for base in profiles() {
        for substeps in [1, 4] {
            let (mut w, p, b, slope, up) = on_a_slope(Physics { substeps, ..base }, 1.0);
            assert!(touches(&w, &p, b).is_empty(), "nothing before a step");
            run(&mut w, 120);
            let what = format!("{}D, {substeps} substeps", base.profile);
            let [t] = touches(&w, &p, b)[..] else {
                panic!("{what}: one contact")
            };
            let weight = Vec3::Y * 2.0 * 9.81;
            assert_eq!((t.collider, t.other, t.other_body), (b, slope, slope));
            near(t.normal, up, 1e-3, &what);
            let across = up * weight.dot(up);
            near(t.normal * t.force, across, 0.2, &what);
            near(t.friction, weight - across, 0.2, &what);
            near(t.slip, Vec3::ZERO, 0.01, &what);
            // What holds a still body holds it from right under its centre.
            let under = transform(&w, b).position.x;
            near(
                t.point,
                Vec3::new(under, (0.5 - under * up.x) / up.y, 0.0),
                0.01,
                &what,
            );
            // The slope is told the same, from its side.
            let [s] = touches(&w, &p, slope)[..] else {
                panic!("{what}: one contact")
            };
            assert_eq!((s.other, s.force, s.point), (b, t.force, t.point));
            assert_eq!((s.normal, s.friction), (-t.normal, -t.friction));
        }
    }
}

#[test]
fn a_sliding_box_is_dragged_against_its_slip_by_its_friction() {
    for settings in profiles() {
        let (mut w, p, b, _, up) = on_a_slope(settings, 0.1);
        run(&mut w, 60);
        let what = format!("{}D", settings.profile);
        let t = touches(&w, &p, b)[0];
        let velocity = velocity(&w, b).linear;
        assert!(velocity.length() > 1.0, "{what}: it slides");
        near(t.slip, velocity - up * velocity.dot(up), 0.05, &what);
        near(t.friction, -t.slip.normalize() * 0.1 * t.force, 0.1, &what);
    }
}

#[test]
fn a_plate_bears_all_that_stands_on_it_in_entity_order() {
    let (mut w, p) = world(Physics::default(), 1);
    let plate = spawn_static(
        &mut w,
        at(0.0, 0.0, 0.0),
        Collider::cuboid(Vec3::new(9.0, 1.0, 9.0)),
    );
    let boxes: Vec<Entity> = [3.0, -3.0, 0.0]
        .into_iter()
        .zip([1.0, 2.0, 4.0])
        .map(|(x, mass)| {
            let body = RigidBody {
                mass,
                ..RigidBody::dynamic()
            };
            spawn_body(&mut w, at(x, 1.0, 0.0), body, Collider::cuboid(Vec3::ONE))
        })
        .collect();
    run(&mut w, 120);
    let on = touches(&w, &p, plate);
    assert_eq!(on.iter().map(|t| t.other).collect::<Vec<_>>(), boxes);
    for (t, mass) in on.iter().zip([1.0, 2.0, 4.0]) {
        near(
            Vec3::Y * t.force,
            Vec3::Y * mass * 9.81,
            0.02 * mass * 9.81,
            "a box",
        );
    }
    // One that is gone is not told of, though no step has run since.
    w.despawn(boxes[1]).unwrap();
    let left: Vec<Entity> = touches(&w, &p, plate).iter().map(|t| t.other).collect();
    assert_eq!(left, [boxes[0], boxes[2]]);
}

#[test]
fn contacts_go_back_with_the_world_and_do_not_outlive_it() {
    for settings in profiles() {
        let (mut w, p, b, slope, _) = on_a_slope(settings, 1.0);
        let empty = w.snapshot();
        run(&mut w, 90);
        let (then, saved) = (touches(&w, &p, b), w.snapshot());
        assert_eq!(then.len(), 1);
        // Thrown off, it touches nothing; put back, what it did.
        w.insert(
            b,
            Velocity {
                linear: Vec3::Y * 30.0,
                ..Velocity::default()
            },
        )
        .unwrap();
        run(&mut w, 20);
        assert!(touches(&w, &p, b).is_empty());
        w.restore(&saved).unwrap();
        assert_eq!(touches(&w, &p, b), then);
        // Before it had ever stepped it touched nothing.
        w.restore(&empty).unwrap();
        assert!(touches(&w, &p, b).is_empty());
        // Everything despawned and made again where it was: a restart.
        w.restore(&saved).unwrap();
        let (t, body) = (transform(&w, b), RigidBody::dynamic());
        w.despawn(b).unwrap();
        w.despawn(slope).unwrap();
        let again = spawn_body(&mut w, t, body, Collider::cuboid(Vec3::ONE));
        assert!(touches(&w, &p, b).is_empty() && touches(&w, &p, again).is_empty());
    }
}

#[test]
fn a_body_of_children_and_each_child_tell_the_same_contacts() {
    let (mut w, p) = world(Physics::default(), 1);
    let ground = spawn_static(
        &mut w,
        at(0.0, -0.5, 0.0),
        Collider::cuboid(Vec3::new(20.0, 1.0, 20.0)),
    );
    let table = w.spawn((at(0.0, 1.0, 0.0), RigidBody::dynamic())).unwrap();
    let legs = [-1.0, 1.0].map(|x| {
        let leg = Collider::cuboid(Vec3::new(0.4, 2.0, 2.0));
        w.spawn((
            at(x, 0.0, 0.0),
            leg,
            Parent {
                entity: table.to_bits(),
            },
        ))
        .unwrap()
    });
    run(&mut w, 60);
    let whole = touches(&w, &p, table);
    assert_eq!(whole.iter().map(|t| t.collider).collect::<Vec<_>>(), legs);
    for (t, leg) in whole.iter().zip(legs) {
        assert_eq!(touches(&w, &p, leg), [*t]);
        assert_eq!(t.other, ground);
    }
    let mine: Vec<_> = touches(&w, &p, ground)
        .iter()
        .map(|t| (t.other, t.other_body))
        .collect();
    assert_eq!(mine, legs.map(|leg| (leg, table)));
}

#[test]
fn a_terrain_in_chunks_tells_what_stands_on_each() {
    let (mut w, p) = world(Physics::default(), 1);
    let (columns, rows) = (129, 129);
    let land = HeightfieldDesc {
        columns,
        rows,
        size: Vec2::splat(128.0),
        heights: vec![0.0; (columns * rows) as usize].into(),
        holes: None,
        stamps: Vec::new().into(),
    };
    p.set_heightfield(3, land).unwrap();
    let shape = Collider {
        shape: SHAPE_HEIGHTFIELD,
        mesh: 3,
        ..Collider::default()
    };
    let land = spawn_static(&mut w, at(0.0, 0.0, 0.0), shape);
    let boxes = [-50.0, 50.0].map(|x| {
        let body = RigidBody {
            mass: 2.0,
            ..RigidBody::dynamic()
        };
        spawn_body(&mut w, at(x, 0.5, x), body, Collider::cuboid(Vec3::ONE))
    });
    run(&mut w, 60);
    let on = touches(&w, &p, land);
    assert_eq!(on.iter().map(|t| t.other).collect::<Vec<_>>(), boxes);
    for t in &on {
        near(
            t.normal * t.force,
            Vec3::Y * -2.0 * 9.81,
            0.4,
            "a box on the land",
        );
    }
}
