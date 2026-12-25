//! og.SurfaceContact: every hit and splash told once, with what each side
//! is made of, however time runs and wherever a run was saved.

use crate::support::*;
use og_core::glam::{Quat, Vec3};
use og_physics::*;

/// What the last tick sent.
fn sent(w: &og_ecs::World) -> Vec<SurfaceContact> {
    w.pending_events::<SurfaceContact>().unwrap()
}

fn listening(settings: Physics) -> (og_ecs::World, PhysicsSystem) {
    let (mut w, p) = world(settings, 11);
    enable_surface_contacts(&mut w, SYSTEM_NAME).unwrap();
    (w, p)
}

fn tagged(collider: Collider, surface_tag: u32) -> Collider {
    Collider {
        surface_tag,
        ..collider
    }
}

#[test]
fn a_hit_is_told_from_the_side_that_moves_whichever_was_made_first() {
    for ball_first in [true, false] {
        let (mut w, _p) = listening(Physics::default());
        let ground = tagged(Collider::cuboid(Vec3::new(40.0, 1.0, 40.0)), 9);
        let ball = |w: &mut og_ecs::World| {
            let e = spawn_body(
                w,
                at(1.0, 0.8, 2.0),
                RigidBody {
                    mass: 2.0,
                    ..RigidBody::dynamic()
                },
                tagged(Collider::sphere(0.5), 3),
            );
            w.insert(
                e,
                Velocity {
                    linear: Vec3::new(4.0, -6.0, 0.0),
                    angular: Vec3::ZERO,
                },
            )
            .unwrap();
            e
        };
        let (ball, ground) = if ball_first {
            let b = ball(&mut w);
            (b, spawn_static(&mut w, at(0.0, -0.5, 0.0), ground))
        } else {
            let g = spawn_static(&mut w, at(0.0, -0.5, 0.0), ground);
            (ball(&mut w), g)
        };
        let mut told = Vec::new();
        for _ in 0..30 {
            w.step().unwrap();
            told.extend(sent(&w));
        }
        let [c] = told[..] else {
            panic!("one landing, one contact: {told:?}");
        };
        assert_eq!((c.kind, c.phase, c.merged), (SURFACE_IMPACT, 0, 0));
        assert_eq!((c.entity, c.other), (ball.to_bits(), ground.to_bits()));
        assert_eq!((c.surface_tag, c.other_surface_tag), (3, 9));
        assert!(c.normal.y > 0.99, "out of the ground: {c:?}");
        assert!((6.0..7.5).contains(&c.approach), "closing: {c:?}");
        assert!(c.slip.x > 3.5 && c.slip.y.abs() < 1e-3, "{c:?}");
        // 2 kg stopped from about 6.5 m/s.
        assert!((11.0..16.0).contains(&c.impulse), "{c:?}");
        assert_eq!(c.water_depth, 0.0);
    }
}

#[test]
fn a_body_entering_water_splashes_and_its_hit_below_is_told_under_water() {
    let (mut w, _p) = listening(Physics::default());
    spawn_static(
        &mut w,
        at(0.0, -2.5, 0.0),
        Collider::cuboid(Vec3::new(40.0, 1.0, 40.0)),
    );
    let water = w
        .spawn((
            at(0.0, 0.0, 0.0),
            WaterSurface {
                buoyancy: 0.0,
                drag: 0.0,
                ..WaterSurface::default()
            },
        ))
        .unwrap();
    let ball = spawn_body(
        &mut w,
        at(0.0, 1.5, 0.0),
        RigidBody {
            mass: 3.0,
            ..RigidBody::dynamic()
        },
        tagged(Collider::sphere(0.25), 4),
    );
    let mut told = Vec::new();
    for _ in 0..90 {
        w.step().unwrap();
        told.extend(sent(&w));
    }
    let [splash, hit] = told[..] else {
        panic!("a splash, then a hit: {told:?}");
    };
    assert_eq!((splash.kind, hit.kind), (SURFACE_SPLASH, SURFACE_IMPACT));
    assert_eq!(
        (splash.entity, splash.other, splash.surface_tag),
        (ball.to_bits(), water.to_bits(), 4)
    );
    assert!(splash.approach > 3.0 && splash.normal.y > 0.9, "{splash:?}");
    assert!(splash.impulse > 9.0, "{splash:?}");
    assert!((1.7..2.3).contains(&hit.water_depth), "{hit:?}");
}

/// Forty balls over a floor, each landing at its own time.
fn rain(settings: Physics) -> (og_ecs::World, PhysicsSystem) {
    let (mut w, p) = listening(settings);
    floor(&mut w);
    for k in 0..40 {
        let (x, z) = ((k % 8) as f32 * 2.0 - 7.0, (k / 8) as f32 * 2.0 - 4.0);
        spawn_body(
            &mut w,
            at(x, 1.0 + 0.13 * k as f32, z),
            RigidBody::dynamic(),
            tagged(Collider::sphere(0.4), 1 + k % 3),
        );
    }
    (w, p)
}

#[test]
fn a_restored_run_tells_the_same_contacts_and_a_hit_stop_tells_none_again() {
    let settings = Physics {
        substeps: 3,
        ..Physics::default()
    };
    let (mut w, _p) = rain(settings);
    w.resource_mut::<SurfaceContacts>().unwrap().limit = 2;
    let mut straight = Vec::new();
    let mut saved = None;
    for k in 0..90 {
        if k == 31 {
            saved = Some(w.snapshot());
        }
        w.step().unwrap();
        straight.push(sent(&w));
    }
    assert!(straight.iter().flatten().count() >= 40);
    let counts = *w.resource::<SurfaceContacts>().unwrap();
    let (mut again, _p) = rain(settings);
    for world in [&mut w, &mut again] {
        world.restore(saved.as_ref().unwrap()).unwrap();
        for told in &straight[31..] {
            world.step().unwrap();
            assert_eq!(&sent(world), told);
        }
        assert_eq!(*world.resource::<SurfaceContacts>().unwrap(), counts);
    }
    // Time held for 7 ticks as balls touch: nothing is told, then the rest.
    w.restore(saved.as_ref().unwrap()).unwrap();
    let mut held = Vec::new();
    for k in 0..59 + 7 {
        if k == 10 {
            w.hit_stop(7).unwrap();
        }
        w.step().unwrap();
        held.push(sent(&w));
    }
    let list = |ticks: &[Vec<SurfaceContact>]| ticks.concat();
    assert_eq!(list(&held), list(&straight[31..]));
}

#[test]
fn a_crowd_of_hits_is_cut_to_the_limit_and_the_rest_counted() {
    let (mut w, _p) = listening(Physics::default());
    floor(&mut w);
    for k in 0..100 {
        let (x, z) = ((k % 10) as f32 * 1.5 - 7.0, (k / 10) as f32 * 1.5 - 7.0);
        spawn_body(
            &mut w,
            at(x, 1.0, z),
            RigidBody::dynamic(),
            tagged(Collider::sphere(0.4), 1 + u32::from(k == 57)),
        );
    }
    w.resource_mut::<SurfaceContacts>().unwrap().limit = 10;
    let mut told = Vec::new();
    for _ in 0..40 {
        w.step().unwrap();
        let now = sent(&w);
        assert!(now.len() <= 10);
        told.extend(now);
    }
    let counts = *w.resource::<SurfaceContacts>().unwrap();
    let merged: u32 = told.iter().map(|c| c.merged).sum();
    assert_eq!(merged, counts.total_merged);
    assert_eq!(
        told.len() as u32 + counts.total_merged + counts.total_dropped,
        100
    );
    assert!(counts.total_merged >= 89, "{counts:?}");
}

/// A world built again hands its bodies recycled ids in another order.
#[test]
fn a_rebuilt_world_keeps_the_same_ones_of_a_row_that_lands_at_once() {
    let landing = |recycled: bool| {
        let (mut w, _p) = listening(Physics::default());
        floor(&mut w);
        if recycled {
            let old: Vec<_> = (0..90)
                .map(|_| w.spawn((at(0.0, 0.0, 0.0),)).unwrap())
                .collect();
            for e in old {
                w.despawn(e).unwrap();
            }
        }
        w.resource_mut::<SurfaceContacts>().unwrap().limit = 10;
        let mut ids = Vec::new();
        for k in 0..90 {
            let (x, z) = ((k % 10) as f32 * 2.0 - 9.0, (k / 10) as f32 * 2.0 - 9.0);
            let size = Collider::cuboid(Vec3::ONE);
            ids.push(spawn_body(&mut w, at(x, 1.0, z), RigidBody::dynamic(), size).to_bits());
        }
        let mut told = Vec::new();
        for _ in 0..40 {
            w.step().unwrap();
            told.push(
                sent(&w)
                    .iter()
                    .map(|c| (c.point, c.impulse, c.merged))
                    .collect::<Vec<_>>(),
            );
        }
        (ids.is_sorted(), told)
    };
    let (sorted, first) = landing(false);
    let (still, again) = landing(true);
    assert!(sorted && !still, "the ids are handed out in another order");
    let most = first.iter().map(Vec::len).max();
    assert_eq!(most, Some(10), "more land at once than the limit");
    assert_eq!(first, again);
}

/// Slowed until a ball rises centimetres a bounce, each landing is told in
/// the tick that turns the ball back, as hard as it was.
#[test]
fn every_bounce_is_told_once_with_its_impulse_at_any_time_scale() {
    for scale in [1.0, 0.5, 0.2, 0.05] {
        let (mut w, _p) = listening(Physics::default());
        floor(&mut w);
        let bouncy = Collider {
            restitution: 0.7,
            ..Collider::sphere(0.3)
        };
        let ball = spawn_body(
            &mut w,
            at(0.0, 1.0, 0.0),
            RigidBody {
                mass: 2.0,
                ..RigidBody::dynamic()
            },
            bouncy,
        );
        w.insert(ball, Velocity::default()).unwrap();
        w.set_time_scale(scale).unwrap();
        let mut bounces = 0;
        for tick in 0..(75.0 / scale) as u32 {
            let before = w.get::<Velocity>(ball).unwrap().linear.y;
            w.step().unwrap();
            let after = w.get::<Velocity>(ball).unwrap().linear.y;
            let told = sent(&w);
            let turned = before < -0.3 && after > before + 0.3;
            if turned {
                bounces += 1;
                let [c] = told[..] else {
                    panic!("x{scale}, tick {tick}: one bounce, {told:?}");
                };
                let expected = 2.0 * (after - before);
                assert!(
                    (c.impulse - expected).abs() < 0.2 * expected,
                    "x{scale}: {c:?} for {expected} N s"
                );
                assert!((c.approach + before).abs() < 0.01, "x{scale}: {c:?}");
            } else {
                // The last few are too low to see turn, and no harder than that.
                assert!(told.iter().all(|c| c.approach < 0.5), "x{scale}: {told:?}");
            }
        }
        assert!(bounces >= 2, "x{scale}: {bounces}");
    }
}

#[test]
fn a_controller_tells_its_landing_and_each_stride_with_the_ground_it_is_on() {
    let (mut w, _p) = listening(Physics::default());
    // Stone up to x = 3, then mud under 0.2 m of water.
    for (x, tag) in [(-7.0, 5), (13.0, 7)] {
        spawn_static(
            &mut w,
            at(x, -0.5, 0.0),
            tagged(Collider::cuboid(Vec3::new(20.0, 1.0, 10.0)), tag),
        );
    }
    let puddle = WaterSurface {
        size: 8.0,
        depth: 0.2,
        ..WaterSurface::default()
    };
    w.spawn((at(7.0, 0.2, 0.0), puddle)).unwrap();
    let walker = w
        .spawn((
            at(0.0, 2.5, 0.0),
            tagged(Collider::capsule(0.3, 0.8), 2),
            CharacterController {
                step_length: 0.7,
                ..Default::default()
            },
        ))
        .unwrap();
    let (mut told, mut strides, mut falls) = (Vec::new(), Vec::new(), Vec::new());
    for tick in 0..240 {
        if tick == 60 {
            let mut c = w.get::<CharacterController>(walker).unwrap();
            c.movement = Vec3::X * 2.0;
            w.insert(walker, c).unwrap();
        }
        w.step().unwrap();
        told.extend(sent(&w).into_iter().filter(|c| c.kind == SURFACE_STEP));
        for e in w.pending_events::<CharacterEvent>().unwrap() {
            match e.kind {
                CHARACTER_FOOTSTEP => strides.push(e.speed),
                CHARACTER_LANDED => falls.push(-e.speed),
                _ => {}
            }
        }
    }
    let landing = told.remove(0);
    assert_eq!(falls, [landing.approach]);
    assert!(landing.approach > 3.0, "{landing:?}");
    assert_eq!(told.len(), strides.len(), "a stride, a contact");
    for (c, speed) in told.iter().zip(strides) {
        assert_eq!(
            (c.entity, c.surface_tag, c.impulse),
            (walker.to_bits(), 2, 0.0)
        );
        assert!(
            c.approach > 0.4 * speed && c.approach < 0.7 * speed,
            "{c:?}"
        );
        assert!((c.slip.length() - speed).abs() < 1e-3, "{c:?}");
        let wet = c.point.x > 3.0;
        assert_eq!(c.other_surface_tag, if wet { 7 } else { 5 }, "{c:?}");
        assert_eq!(c.water_depth > 0.1, wet, "{c:?}");
    }
    let wet = told.iter().filter(|c| c.water_depth > 0.1).count();
    assert!(wet >= 2 && told.len() - wet >= 3, "{told:?}");
}

#[test]
fn a_hit_by_one_of_a_bodys_instances_is_told_where_it_was() {
    for settings in [Physics::profile_3d(), Physics::profile_2d()] {
        let (mut w, p) = world(settings, 1);
        let one = |x: f32| (0u16, Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
        p.set_instances(4, vec![one(-5.0), one(5.0)]).unwrap();
        let shape = Collider {
            instances: 4,
            ..Collider::sphere(0.5)
        };
        let pair = spawn_body(&mut w, at(0.0, 2.0, 0.0), RigidBody::dynamic(), shape);
        let post = Collider::cuboid(Vec3::new(4.0, 1.0, 4.0));
        let post = spawn_static(&mut w, at(5.0, 0.0, 0.0), post);
        // Turning, the far ball falls faster than the body's middle.
        let spin = Velocity {
            angular: Vec3::Z * -0.4,
            ..Velocity::default()
        };
        w.insert(pair, spin).unwrap();
        let (mut hits, mut before) = (vec![], Velocity::default());
        while hits.is_empty() && w.time().tick < 120 {
            before = velocity(&w, pair);
            w.step().unwrap();
            hits.extend(w.pending_events::<CollisionStarted>().unwrap());
        }
        let what = format!("{}D: {hits:?}", settings.profile);
        let hit = hits[0];
        assert!(
            (hit.point - Vec3::new(5.0, 0.5, 0.0)).length() < 0.2,
            "{what}"
        );
        // It closes at the body's fall and what the turn adds 5 m out.
        let closing = -before.linear.y - before.angular.z * 5.0;
        let told = hit.relative_velocity.dot(hit.normal).abs();
        assert!((told - closing).abs() < 0.3, "{what}, not {closing}");
        let [touch] = p.contacts(post, &|e| w.is_alive(e))[..] else {
            panic!("{what}")
        };
        assert!(
            (touch.point - hit.point).length() < 1e-3,
            "{what}: {touch:?}"
        );
    }
}
