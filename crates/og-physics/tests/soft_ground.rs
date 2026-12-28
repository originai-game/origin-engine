//! Soft ground: what bears on it leaves a mark, whatever it is, and a world
//! restored in the middle goes on as the one that was not.

use crate::support::*;
use og_core::glam::{Vec2, Vec3};
use og_ecs::{Entity, World};
use og_env::marks::Soft;
use og_physics::*;
use std::sync::Arc;

const SNOW: Soft = Soft {
    depth: 0.2,
    firmness: 60.0,
    rim: 0.3,
    recovery: 0.0,
    print: 1.0,
    clods: 0.03,
    slope: 65.0,
    dust: 1.0,
    powder: true,
};

/// A level 40 × 40 m field, soft for x below 0.
fn field(w: &mut World, p: &PhysicsSystem, soft: Soft) -> Entity {
    p.set_heightfield(
        7,
        HeightfieldDesc {
            columns: 41,
            rows: 41,
            size: Vec2::splat(40.0),
            heights: vec![0.0; 41 * 41].into(),
            holes: None,
            stamps: Default::default(),
        },
    )
    .unwrap();
    p.set_ground(
        7,
        Some(GroundKind {
            at: Arc::new(move |g| Ground {
                tag: 0,
                soft: if g.at.x < 0.0 { soft } else { Soft::default() },
            }),
            soft: soft.depth > 0.0,
            dusty: soft.dust > 0.0,
        }),
    );
    let ground = Collider {
        shape: SHAPE_HEIGHTFIELD,
        mesh: 7,
        ..Collider::default()
    };
    spawn_static(w, at(0.0, 0.0, 0.0), ground)
}

fn car(w: &mut World, x: f32) -> Entity {
    let body = RigidBody {
        mass: 1200.0,
        ..RigidBody::dynamic()
    };
    let shell = Collider::cuboid(Vec3::new(1.6, 0.5, 3.6));
    let e = spawn_body(w, at(x, 0.9, -12.0), body, shell);
    w.insert(
        e,
        Vehicle {
            throttle: 0.4,
            // As wide as they are: what touches jumps about under the tread.
            wheel_cast: 1,
            compression_damping: 3.0,
            rebound_damping: 4.0,
            ..Vehicle::default()
        },
    )
    .unwrap();
    e
}

#[test]
fn a_car_sinks_on_the_soft_side_alone_and_stands_in_its_track() {
    let (mut w, p) = world(Physics::default(), 1);
    field(&mut w, &p, SNOW);
    let (soft, hard) = (car(&mut w, -6.0), car(&mut w, 6.0));
    run(&mut w, 180);
    let wheels = p.vehicle_wheels(soft).unwrap();
    for x in wheels.iter().filter(|x| x.contact) {
        assert!((0.05..=0.2).contains(&x.sunk), "{}", x.sunk);
        let under = x.contact_point.y - (x.position.y - x.radius);
        assert!((under - x.sunk).abs() < 0.03, "{under} {}", x.sunk);
    }
    assert!(p.sunk(soft) > 0.05);
    assert_eq!(p.sunk(hard), 0.0);
    // Its track lies behind it, and only there.
    let z = transform(&w, soft).position.z;
    assert!(z > -6.0, "it drove: {z}");
    let track = |x: f32| p.pressed(Vec3::new(x, 0.0, z - 3.0));
    assert!(track(-6.0 + 0.8) > 0.05 && track(-6.0 - 0.8) > 0.05);
    assert_eq!((track(-6.0), track(6.0 + 0.8)), (0.0, 0.0));
    // Every stretch of it runs the way the car went.
    for (m, ..) in p.marks(Vec2::new(-6.0, 0.0), 30.0) {
        let way = m.to - m.from;
        assert!(way.x.abs() < 0.2 * way.z, "{m:?}");
    }
}

#[test]
fn wheels_raise_dust_off_hard_ground_that_has_it_and_off_no_other() {
    let (mut w, p) = world(Physics::default(), 1);
    let gravel = Soft {
        dust: 0.6,
        ..Soft::default()
    };
    field(&mut w, &p, gravel);
    let (dusty, _clean) = (car(&mut w, -6.0), car(&mut w, 6.0));
    run(&mut w, 120);
    let raised = p.raised();
    let mut wheels: Vec<_> = raised.iter().map(|r| r.wheel).collect();
    wheels.sort_unstable();
    assert_eq!(wheels, [0, 1, 2, 3]);
    for r in raised {
        assert_eq!((r.entity, r.dust, r.powder), (dusty.to_bits(), 0.6, false));
        // It drives on along z: the wheels in front roll with it, those behind
        // spin and throw it back.
        assert!(r.goes.z > 1.0, "{r:?}");
        if r.wheel < 2 {
            assert!(r.slides.length() < 0.5 * r.goes.z, "{r:?}");
        } else {
            assert!(r.slides.z < -1.0, "{r:?}");
        }
    }
}

#[test]
fn a_walker_leaves_a_print_a_stride_and_a_dragged_box_one_trail() {
    let (mut w, p) = world(Physics::default(), 1);
    field(&mut w, &p, SNOW);
    let walker = w
        .spawn((
            at(-10.0, 0.95, -5.0),
            RigidBody::kinematic(),
            Collider::capsule(0.3, 1.2),
            CharacterController {
                step_length: 0.75,
                ..CharacterController::default()
            },
        ))
        .unwrap();
    let boxed = spawn_body(
        &mut w,
        at(-4.0, 0.3, -5.0),
        RigidBody {
            mass: 80.0,
            ..RigidBody::dynamic()
        },
        Collider::cuboid(Vec3::new(0.6, 0.6, 0.6)),
    );
    for _ in 0..180 {
        let mut c = w.get::<CharacterController>(walker).unwrap();
        c.movement = Vec3::Z * 1.5;
        w.insert(walker, c).unwrap();
        w.insert(
            boxed,
            Velocity {
                linear: Vec3::new(0.0, 0.0, 1.5),
                angular: Vec3::ZERO,
            },
        )
        .unwrap();
        w.step().unwrap();
    }
    let marks = p.marks(Vec2::new(-10.0, 0.0), 5.5);
    let prints: Vec<_> = marks.iter().filter(|(m, ..)| m.half < 0.1).collect();
    // 4.5 m in strides of 0.75, one foot and then the other.
    assert!((4..=7).contains(&prints.len()), "{}", prints.len());
    for pair in prints.windows(2) {
        let side = |m: &og_env::marks::Mark| m.from.x + 10.0;
        assert!(side(&pair[0].0) * side(&pair[1].0) < 0.0, "left, right");
    }
    // A foot that looks for its ground finds the bottom of its print.
    let print = prints[1].0.from;
    p.tick_query().unwrap().with_rays(|rays| {
        let down = RaycastDesc {
            origin: print + Vec3::Y,
            direction: Vec3::NEG_Y,
            max_distance: 2.0,
            ..Default::default()
        };
        let hit = rays.cast(&down).unwrap().unwrap();
        assert!(rays.pressed(&hit) > 0.05, "{}", rays.pressed(&hit));
    });
    // It stands in the snow as deep as it treads.
    let stands = 0.9 - transform(&w, walker).position.y;
    assert!(p.sunk(walker) > 0.05);
    assert!(
        (stands - p.sunk(walker)).abs() < 0.04,
        "{stands} {}",
        p.sunk(walker)
    );
    // The box: 0.36 m² under 80 kg presses softly but all along its way.
    assert!((0.005..0.06).contains(&p.sunk(boxed)), "{}", p.sunk(boxed));
    for z in [-4.0, -3.0, -2.0] {
        assert!(p.pressed(Vec3::new(-4.0, 0.0, z)) > 0.0, "{z}");
    }
}

#[test]
fn a_world_restored_in_the_middle_goes_on_the_same() {
    let build = || {
        let (mut w, p) = world(Physics::default(), 1);
        field(&mut w, &p, SNOW);
        car(&mut w, -6.0);
        (w, p)
    };
    let (mut a, pa) = build();
    run(&mut a, 70);
    let saved = a.snapshot();
    let (mut b, pb) = build();
    b.restore(&saved).unwrap();
    for w in [&mut a, &mut b] {
        run(w, 70);
    }
    assert_eq!(a.world_hash(), b.world_hash());
    let near = |p: &PhysicsSystem| p.marks(Vec2::new(-6.0, 0.0), 30.0);
    assert!(!near(&pa).is_empty());
    assert_eq!(near(&pa), near(&pb));
}

#[test]
fn a_locked_a_spinning_and_a_drifting_wheel_say_which_way_they_slide() {
    // How the wheel that slides most does, a third of a second after a car
    // that stood is thrown to `start`.
    let slides = |drives: &dyn Fn(&mut Vehicle), start: Vec3| {
        let (mut w, p) = world(Physics::default(), 1);
        field(&mut w, &p, SNOW);
        let e = car(&mut w, -10.0);
        let mut v = w.get::<Vehicle>(e).unwrap();
        v.throttle = 0.0;
        w.insert(e, v).unwrap();
        run(&mut w, 60);
        drives(&mut v);
        w.insert(e, v).unwrap();
        w.insert(
            e,
            Velocity {
                linear: start,
                angular: Vec3::ZERO,
            },
        )
        .unwrap();
        run(&mut w, 20);
        let marks = p.marks(Vec2::new(-10.0, 0.0), 40.0);
        let wheels = p.vehicle_wheels(e).unwrap();
        let under = wheels.iter().filter(|x| x.contact).filter_map(|x| {
            let near = |m: &Vec3| (*m - x.contact_point).length() < 0.35;
            marks.iter().rev().find(|(m, ..)| near(&m.to))
        });
        let all = under.map(|(m, ..)| m.slide[1]);
        all.max_by(|a, b| a.length().total_cmp(&b.length()))
            .unwrap()
    };
    let rolls = slides(&|_| {}, Vec3::Z * 8.0);
    let locks = slides(&|v| (v.brake, v.abs) = (1.0, 0.0), Vec3::Z * 12.0);
    let spins = slides(
        &|v| (v.throttle, v.engine_force) = (1.0, 9000.0),
        Vec3::ZERO,
    );
    let drifts = slides(&|_| {}, Vec3::new(6.0, 0.0, 6.0));
    assert!(rolls.length() < 0.15, "rolls {rolls}");
    assert!(locks.y > 0.5 && locks.x.abs() < 0.1, "locked {locks}");
    assert!(spins.y < -0.5, "thrown back: {spins}");
    assert!(drifts.x > 0.3, "to its outside: {drifts}");
}

#[test]
fn a_foot_the_animation_puts_down_prints_there_in_place_of_a_stride() {
    let (mut w, p) = world(Physics::default(), 1);
    let ground = field(&mut w, &p, SNOW);
    let walker = w
        .spawn((
            at(-10.0, 0.95, -5.0),
            RigidBody::kinematic(),
            Collider::capsule(0.3, 1.2),
            CharacterController {
                step_length: 0.75,
                ..CharacterController::default()
            },
        ))
        .unwrap();
    let foot = Vec3::new(-10.1, 0.0, -3.0);
    for i in 0..120 {
        let mut c = w.get::<CharacterController>(walker).unwrap();
        c.movement = Vec3::Z * 1.5;
        w.insert(walker, c).unwrap();
        // Down, and by its clip's jitter once more a moment later.
        let print = FootPrint {
            body: walker,
            foot: 1,
            point: foot + Vec3::Z * 0.01 * f32::from(i > 70),
            ahead: Vec3::X,
            ground,
        };
        let down = i == 70 || i == 75;
        p.tell_prints(vec![walker], if down { vec![print] } else { vec![] });
        w.step().unwrap();
    }
    let marks = p.marks(Vec2::new(-10.0, 0.0), 8.0);
    assert_eq!(marks.len(), 1, "one print, no strides");
    let way = marks[0].0.to - marks[0].0.from;
    assert!(
        way.x > 0.2 && way.z.abs() < 1e-3,
        "as the foot points: {way}"
    );
    assert!(p.pressed(foot) > 0.02);
}

#[test]
fn a_track_laid_before_its_ground_is_there_waits_for_it() {
    for other in [false, true] {
        let (mut w, p) = world(Physics::default(), 1);
        if other {
            floor(&mut w);
        }
        let ground = w.spawn((at(0.0, 0.0, 0.0),)).unwrap();
        let line = [Vec3::new(-10.0, 0.0, 2.0), Vec3::new(-2.0, 0.0, 2.0)];
        p.lay_track(ground, &line, 0.25, 3500.0).unwrap();
        run(&mut w, 3);
        let made = field(&mut w, &p, SNOW);
        let collider = w.get::<Collider>(made).unwrap();
        w.despawn(made).unwrap();
        w.insert(ground, collider).unwrap();
        run(&mut w, 2);
        let deep = p.pressed(Vec3::new(-5.0, 0.0, 2.0));
        assert!((deep - SNOW.depth).abs() < 0.01, "{deep}");
    }
}

#[test]
fn a_laid_track_is_there_before_anything_moves_and_only_where_the_ground_is_soft() {
    let (mut w, p) = world(Physics::default(), 1);
    let ground = field(&mut w, &p, SNOW);
    // Along x from the soft side to the hard, then a second line a tyre's
    // width off its start.
    let line = [Vec3::new(-10.0, 0.0, 2.0), Vec3::new(10.0, 0.0, 2.0)];
    p.lay_track(ground, &line, 0.25, 3500.0).unwrap();
    let beside = [Vec3::new(-10.0, 0.0, 3.0), Vec3::new(-6.0, 0.0, 3.0)];
    p.lay_track(ground, &beside, 0.25, 1750.0).unwrap();
    run(&mut w, 1);
    let deep = |x: f32, z: f32| p.pressed(Vec3::new(x, 0.0, z));
    // 3.5 kN over 0.25 by 0.2 m is 70 kPa, more than the snow's 60; half of
    // it presses 35 / 60 of the way down.
    assert!(
        (deep(-5.0, 2.0) - SNOW.depth).abs() < 0.01,
        "{}",
        deep(-5.0, 2.0)
    );
    let half = SNOW.depth * 35.0 / 60.0;
    assert!((deep(-8.0, 3.0) - half).abs() < 0.02, "{}", deep(-8.0, 3.0));
    // Nothing between the lines, past an end or on the hard side.
    assert_eq!([deep(-8.0, 2.5), deep(-4.0, 3.0), deep(5.0, 2.0)], [0.0; 3]);
    // It is not laid again.
    let count = p.marks(Vec2::ZERO, 30.0).len();
    run(&mut w, 5);
    assert_eq!(p.marks(Vec2::ZERO, 30.0).len(), count);
    assert!(p.lay_track(ground, &line[..1], 0.25, 3500.0).is_err());
}
