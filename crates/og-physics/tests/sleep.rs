//! sleep (og.Physics.sleepTicks, og.RigidBody.canSleep and
//! sleeping, og.BodySlept and og.BodyWoke) is world state.
//!
//! Ways it could fail: the rest counters live outside the og.physics block,
//! or sleep depends on an iteration order: two runs, or a run restored
//! mid-sleep, diverge.

use crate::support;

use og_ecs::World;
use og_physics::*;

/// Steps one tick; the entities that fell asleep and woke during it.
fn step(w: &mut World) -> (Vec<u64>, Vec<u64>) {
    w.step().unwrap();
    let slept = w.pending_events::<BodySlept>().unwrap();
    let woke = w.pending_events::<BodyWoke>().unwrap();
    (
        slept.iter().map(|e| e.entity).collect(),
        woke.iter().map(|e| e.entity).collect(),
    )
}

/// Hashes and BodySlept/BodyWoke counts of the pen, ticks `from..to`.
fn pen_run(w: &mut World, from: u32, to: u32) -> (Vec<u64>, usize, usize) {
    let (mut hashes, mut slept, mut woke) = (Vec::new(), 0, 0);
    for _ in from..to {
        let (s, k) = step(w);
        slept += s.len();
        woke += k.len();
        hashes.push(w.world_hash());
    }
    (hashes, slept, woke)
}

fn asleep(w: &World) -> usize {
    w.entities()
        .into_iter()
        .filter(|&e| w.get::<RigidBody>(e).is_ok_and(|b| b.sleeping))
        .count()
}

#[test]
fn a_pen_sleeps_deterministically_and_restores_mid_sleep() {
    // 80 bodies dropped into a pen, damped so that rolling capsules and
    // spheres come to rest (undamped, one rolls for ever and keeps the
    // pile it touches awake, as it should). The seed is one whose pile
    // settles: with others, one body rolls on past tick 900, and a change
    // to any body's bits (seed 5 stopped settling when the hulls' inertia
    // frame moved with glamx's host-independent eigensolver,
    // third_party/glamx) means picking the seed again.
    let pen = || {
        let (mut w, p) = support::pile::pen(80, 3);
        *w.resource_mut::<Physics>().unwrap() = Physics {
            sleep_ticks: 30,
            ..Physics::default()
        };
        for e in w.entities() {
            if let Ok(b) = w.get::<RigidBody>(e) {
                let damped = RigidBody {
                    linear_damping: 0.2,
                    angular_damping: 1.0,
                    ..b
                };
                w.insert(e, damped).unwrap();
            }
        }
        (w, p)
    };
    let (mut a, _pa) = pen();
    // The pile falls asleep whole at tick 434: at 400 its bodies are
    // counting their calm ticks, which a restore must carry.
    let first = pen_run(&mut a, 0, 400);
    let counting = a.snapshot();
    let second = pen_run(&mut a, 400, 600);
    let slept = a.snapshot();
    let third = pen_run(&mut a, 600, 900);
    assert!(
        second.1 >= 70,
        "{} BodySlept by tick 600",
        first.1 + second.1
    );
    assert!(asleep(&a) >= 70, "{} asleep at tick 900", asleep(&a));

    // A second run is the same, tick for tick.
    let (mut b, _pb) = pen();
    assert_eq!(pen_run(&mut b, 0, 400), first);
    assert_eq!(pen_run(&mut b, 400, 600), second);
    assert_eq!(pen_run(&mut b, 600, 900), third);

    // Restored while bodies count their rest (tick 400) and while the pile
    // sleeps (tick 600), a world goes on as the original did.
    let (mut c, _pc) = pen();
    c.restore(&counting).unwrap();
    assert_eq!(asleep(&c), 0);
    assert_eq!(pen_run(&mut c, 400, 600), second);
    let (mut d, _pd) = pen();
    d.restore(&slept).unwrap();
    assert_eq!(pen_run(&mut d, 600, 900), third);
}

/// A sleeping body costs the step next to nothing, so it is the awake ones
/// that send it to the lanes pool: a settled pile leaves it, and goes back
/// when it is woken, in the same world as with lanes off.
#[test]
fn a_pile_that_sleeps_leaves_the_lanes_pool() {
    let run = |on: bool| {
        let (mut w, physics) = support::beyond::new_world(3, PROFILE_3D);
        support::floor(&mut w);
        w.resource_mut::<Physics>().unwrap().sleep_ticks = 20;
        physics.set_lanes(PhysicsLanes {
            on,
            grains: Some(Grains {
                pool_bodies_3d: 30,
                ..Grains::measured(4)
            }),
        });
        let boxes: Vec<_> = (0..40)
            .map(|i| {
                let place = support::at((i % 8) as f32 * 2.0, 0.6, (i / 8) as f32 * 2.0);
                let cube = Collider::cuboid(og_core::glam::Vec3::ONE);
                w.spawn((place, RigidBody::dynamic(), cube, Velocity::default()))
                    .unwrap()
            })
            .collect();
        let mut pool = Vec::new();
        let mut tick = |w: &mut World| {
            w.step().unwrap();
            pool.push(physics.stats().pool);
        };
        for _ in 0..200 {
            tick(&mut w);
        }
        assert_eq!(asleep(&w), 40);
        for &e in &boxes {
            let body = w.get::<RigidBody>(e).unwrap();
            let awake = RigidBody {
                sleeping: false,
                ..body
            };
            w.insert(e, awake).unwrap();
        }
        for _ in 0..5 {
            tick(&mut w);
        }
        assert_eq!(asleep(&w), 0);
        (pool, w.world_hash())
    };
    let (pool, hash) = run(true);
    let (off, alone) = run(false);
    assert_eq!(hash, alone);
    assert!(off.iter().all(|p| !p));
    if og_lanes::report().on {
        assert!(pool[0], "40 new bodies stayed off the pool");
        assert!(!pool[199], "40 sleeping bodies went to the pool");
        assert!(pool[204], "40 woken bodies stayed off the pool");
    }
}

// ── bodies under a load from outside the solver ─────────────────────────────

use og_core::glam::Vec3;
use og_ecs::Entity;
use support::{at, run, spawn_body, transform};

/// A floor in `profile` on which bodies sleep after half a second.
fn sleepy(profile: u32) -> (World, PhysicsSystem) {
    let settings = Physics {
        profile,
        sleep_ticks: 30,
        ..Physics::default()
    };
    let (mut w, physics) = support::world(settings, 5);
    support::floor(&mut w);
    (w, physics)
}

fn cube() -> Collider {
    Collider::cuboid(Vec3::ONE)
}

fn sleeps(w: &World, e: Entity) -> bool {
    w.get::<RigidBody>(e).unwrap().sleeping
}

/// Whether `e` falls asleep within `within` ticks and then stays asleep.
fn settles(w: &mut World, e: Entity, within: u32) -> bool {
    for _ in 0..within {
        w.step().unwrap();
        if sleeps(w, e) {
            return (0..300).all(|_| {
                w.step().unwrap();
                sleeps(w, e)
            });
        }
    }
    false
}

/// Rapier keeps what sleeps on a kinematic plate in the plate's island.
#[test]
fn a_box_asleep_on_a_still_kinematic_plate_does_not_sink() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (mut w, _p) = sleepy(profile);
        // Before rapier itself has let the plate sleep.
        w.resource_mut::<Physics>().unwrap().sleep_ticks = 10;
        let still = RigidBody {
            kind: BODY_KINEMATIC,
            ..RigidBody::default()
        };
        let plate = Collider::cuboid(Vec3::new(8.0, 1.0, 8.0));
        spawn_body(&mut w, at(0.0, 0.5, 0.0), still, plate);
        let e = spawn_body(&mut w, at(0.0, 1.5, 0.0), RigidBody::dynamic(), cube());
        assert!(settles(&mut w, e, 200), "profile {profile}");
        let awake = RigidBody {
            sleeping: false,
            ..w.get::<RigidBody>(e).unwrap()
        };
        w.insert(e, awake).unwrap();
        run(&mut w, 1);
        let y = transform(&w, e).position.y;
        assert!((y - 1.5).abs() < 0.005, "profile {profile}: woke at {y}");
    }
}
