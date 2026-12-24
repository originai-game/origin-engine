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
use support::{at, rotated, run, spawn_body, spawn_static, transform, velocity};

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

/// The first of `ticks` ticks on which `e` is awake, `change` made before
/// each one.
fn wakes(w: &mut World, e: Entity, ticks: u32, mut change: impl FnMut(&mut World)) -> Option<u32> {
    (0..ticks).find(|_| {
        change(w);
        w.step().unwrap();
        !sleeps(w, e)
    })
}

fn wind(speed: f32) -> og_env::air::Air {
    og_env::air::Air {
        wind: Vec3::X * speed,
        ..Default::default()
    }
}

fn field(acceleration: Vec3) -> og_env::force::Forces {
    og_env::force::Forces {
        fields: vec![og_env::force::Field {
            at: og_env::volume::Placement::at(Vec3::ZERO),
            volume: None,
            kind: og_env::force::FieldKind::Directional,
            direction: acceleration.normalize(),
            strength: acceleration.length(),
        }],
    }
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

/// A box afloat in `profile`'s water: the water and the box.
fn afloat(w: &mut World, profile: u32, body: RigidBody) -> (Entity, Entity) {
    let water = if profile == PROFILE_3D {
        w.spawn((at(0.0, 3.0, 0.0), WaterSurface::default()))
    } else {
        w.spawn((at(0.0, 3.0, 0.0), WaterLine::default()))
    };
    // Flat: a cube this light turns on its edge.
    let light = Collider {
        density: 0.5,
        ..Collider::cuboid(Vec3::new(2.0, 0.5, 2.0))
    };
    (
        water.unwrap(),
        spawn_body(w, at(0.0, 3.0, 0.0), body, light),
    )
}

#[test]
fn a_floating_box_sleeps_and_wakes_when_its_water_goes() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (mut w, _p) = sleepy(profile);
        let (water, e) = afloat(&mut w, profile, RigidBody::dynamic());
        assert!(settles(&mut w, e, 1500), "profile {profile} never slept");
        let afloat = transform(&w, e).position.y;
        w.despawn(water).unwrap();
        assert_eq!(wakes(&mut w, e, 3, |_| {}), Some(0));
        run(&mut w, 120);
        assert!(transform(&w, e).position.y < afloat - 1.0);
    }
}

/// What woke it is judged against the load it fell asleep under, so water
/// that sinks a little each tick cannot leave it hanging.
#[test]
fn water_that_sinks_slowly_wakes_what_floats() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (mut w, _p) = sleepy(profile);
        let (water, e) = afloat(&mut w, profile, RigidBody::dynamic());
        assert!(settles(&mut w, e, 1500));
        let woke = wakes(&mut w, e, 1000, |w| {
            let mut t = transform(w, water);
            t.position.y -= 1e-4;
            w.insert(water, t).unwrap();
        });
        let sunk = woke.expect("slept on over sinking water") as f32 * 1e-4;
        assert!(sunk < 0.03, "woke only {sunk} m down");
        // Under what lifts it now, not that and what it slept under.
        let speed = velocity(&w, e).linear.length();
        assert!(speed < 0.01, "profile {profile}: woke at {speed} m/s");
    }
}

#[test]
fn a_box_in_steady_wind_or_a_steady_field_sleeps_until_it_changes() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let windy = RigidBody {
            air_drag: 0.3,
            ..RigidBody::dynamic()
        };
        let (mut w, p) = sleepy(profile);
        let e = spawn_body(&mut w, at(0.0, 0.5, 0.0), windy, cube());
        p.set_air(wind(3.0));
        assert!(settles(&mut w, e, 200), "profile {profile}: wind");
        let mut speed = 3.0;
        let woke = wakes(&mut w, e, 2000, |_| {
            speed += 0.002;
            p.set_air(wind(speed));
        });
        assert!(woke.is_some(), "slept on in {speed} m/s");

        let (mut w, p) = sleepy(profile);
        let e = spawn_body(&mut w, at(0.0, 0.5, 0.0), RigidBody::dynamic(), cube());
        p.set_forces(field(Vec3::X));
        assert!(settles(&mut w, e, 200), "profile {profile}: field");
        p.set_forces(field(Vec3::X * 20.0));
        assert_eq!(wakes(&mut w, e, 3, |_| {}), Some(0));
    }
}

/// A character that weighs on what it stands on.
fn heavy() -> CharacterController {
    CharacterController {
        mass: 60.0,
        ..CharacterController::default()
    }
}

/// The weight on a plank stays the same as a character walks along it; only
/// its torque changes.
#[test]
fn a_load_that_moves_along_a_body_wakes_it() {
    let (mut w, _p) = sleepy(PROFILE_3D);
    let plank = Collider::cuboid(Vec3::new(8.0, 0.4, 2.0));
    let heavy_plank = RigidBody {
        mass: 200.0,
        ..RigidBody::dynamic()
    };
    let e = spawn_body(&mut w, at(0.0, 0.2, 0.0), heavy_plank, plank);
    let c = w
        .spawn((at(0.0, 1.32, 0.0), Collider::capsule(0.25, 1.2), heavy()))
        .unwrap();
    assert!(settles(&mut w, e, 400));
    let walking = CharacterController {
        movement: Vec3::X * 0.5,
        ..w.get::<CharacterController>(c).unwrap()
    };
    w.insert(c, walking).unwrap();
    // 0.5% of the plank's weight at its radius of gyration, 2.38 m, is what
    // the character's weight turns it by 3.96 cm further on: the fifth tick
    // of 8.3 mm.
    assert_eq!(wakes(&mut w, e, 60, |_| {}), Some(4));
    let now = w.get::<CharacterController>(c).unwrap();
    assert!(now.grounded && now.ground_body == e.to_bits());
}

/// Two worlds, one whose box slept 600 ticks and one whose box may not
/// sleep: woken, the first moves on as the second does.
#[test]
fn a_body_woken_after_long_sleep_does_not_jump() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (mut w, _p) = sleepy(profile);
        let (_, e) = afloat(&mut w, profile, RigidBody::dynamic());
        let restless = RigidBody {
            can_sleep: false,
            ..RigidBody::dynamic()
        };
        let (mut v, _q) = sleepy(profile);
        let (_, twin) = afloat(&mut v, profile, restless);
        assert!(settles(&mut w, e, 1500));
        run(&mut w, 600);
        run(&mut v, w.time().tick as u32);
        let body = w.get::<RigidBody>(e).unwrap();
        let awake = RigidBody {
            sleeping: false,
            ..body
        };
        w.insert(e, awake).unwrap();
        run(&mut w, 1);
        run(&mut v, 1);
        assert!(!sleeps(&w, e));
        let (a, b) = (velocity(&w, e), velocity(&v, twin));
        let jump = (a.linear - b.linear).length();
        assert!(jump < 0.01, "profile {profile}: {jump} m/s");
        assert!((a.angular - b.angular).length() < 0.01);
    }
}

#[test]
fn a_box_a_character_stands_on_sleeps_until_the_character_leaves() {
    let (mut w, _p) = sleepy(PROFILE_3D);
    let crated = RigidBody {
        mass: 100.0,
        ..RigidBody::dynamic()
    };
    let lower = spawn_body(&mut w, at(0.0, 0.5, 0.0), crated, cube());
    let e = spawn_body(&mut w, at(0.0, 1.5, 0.0), crated, cube());
    let c = w
        .spawn((at(0.0, 2.92, 0.0), Collider::capsule(0.25, 1.2), heavy()))
        .unwrap();
    assert!(settles(&mut w, e, 400));
    let slept = w.snapshot();
    w.despawn(c).unwrap();
    assert_eq!(wakes(&mut w, e, 3, |_| {}), Some(0));
    assert!(!sleeps(&w, lower));

    // The box beneath goes: what stood on it falls.
    w.restore(&slept).unwrap();
    w.despawn(lower).unwrap();
    assert!(wakes(&mut w, e, 3, |_| {}).is_some());
    run(&mut w, 60);
    assert!(transform(&w, e).position.y < 0.6);
}

/// Everything a sleeping body is under at once, saved and restored asleep.
#[test]
fn a_world_restored_asleep_under_load_goes_on_the_same() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let build = || {
            let (mut w, p) = sleepy(profile);
            p.set_air(wind(2.0));
            p.set_forces(field(Vec3::X * 0.5));
            let windy = RigidBody {
                air_drag: 0.3,
                ..RigidBody::dynamic()
            };
            let (water, e) = afloat(&mut w, profile, RigidBody::dynamic());
            let dry = spawn_body(&mut w, at(15.0, 0.5, 0.0), windy, cube());
            (w, p, water, e, dry)
        };
        let (mut a, _p, water, e, dry) = build();
        // From the tick it falls asleep on, whose load is not yet kept.
        while !sleeps(&a, dry) {
            run(&mut a, 1);
        }
        let mut saves = vec![a.snapshot()];
        for _ in 0..3 {
            run(&mut a, 100);
            saves.push(a.snapshot());
        }
        for save in saves {
            let go = |w: &mut World| {
                let (first, ..) = pen_run(w, 0, 100);
                let mut t = transform(w, water);
                t.position.y -= 0.5;
                w.insert(water, t).unwrap();
                let (then, ..) = pen_run(w, 0, 100);
                (first, then)
            };
            a.restore(&save).unwrap();
            let on = go(&mut a);
            let (mut b, _p, ..) = build();
            b.restore(&save).unwrap();
            assert_eq!(go(&mut b), on, "profile {profile}");
            assert!(!sleeps(&b, e));
        }
    }
}

#[test]
fn a_box_under_a_cloth_sleeps_until_the_cloth_goes() {
    // The cloth weighs 3.8 kg: a tick of it is 0.13 m/s to the lighter box.
    for mass in [5.0, 50.0] {
        let (mut w, _p) = sleepy(PROFILE_3D);
        let body = RigidBody {
            mass,
            ..RigidBody::dynamic()
        };
        let e = spawn_body(&mut w, at(0.0, 0.5, 0.0), body, cube());
        let flat = og_core::math::quat_from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
        let cloth = Cloth {
            pins: 0,
            columns: 14,
            rows: 14,
            damping: 5.0,
            friction: 0.5,
            ..Cloth::default()
        };
        let cloth = w
            .spawn((rotated(at(-1.0, 1.3, -1.0), flat), cloth))
            .unwrap();
        // It creeps for a while, which wakes the box again.
        run(&mut w, 1500);
        assert!(settles(&mut w, e, 300), "{mass} kg");
        assert_eq!(velocity(&w, e), Velocity::default());
        w.despawn(cloth).unwrap();
        assert!(wakes(&mut w, e, 3, |_| {}).is_some(), "{mass} kg");
    }
}

/// A rope that weighs on a box, and pulls it once its other end goes.
#[test]
fn a_box_tied_to_a_rope_sleeps_until_the_rope_pulls() {
    let (mut w, p) = sleepy(PROFILE_3D);
    let hook = w.spawn((at(0.0, 4.0, 0.0),)).unwrap();
    let e = spawn_body(&mut w, at(0.0, 0.5, 0.0), RigidBody::dynamic(), cube());
    let rope = Rope {
        end: hook.to_bits(),
        length: 4.0,
        offset: Vec3::Y * 0.5,
        coupling: true,
        ..Rope::default()
    };
    w.insert(e, rope).unwrap();
    // The rope swings for a while yet, and may wake the box now and then.
    run(&mut w, 1200);
    let slept = (0..600).filter(|_| {
        run(&mut w, 1);
        sleeps(&w, e)
    });
    assert!(slept.count() > 500);
    while !sleeps(&w, e) {
        run(&mut w, 1);
    }
    // A kick is still a kick.
    let slept = w.snapshot();
    p.apply_impulse(e, Vec3::X, None).unwrap();
    assert_eq!(wakes(&mut w, e, 1, |_| {}), Some(0));
    w.restore(&slept).unwrap();
    let woke = wakes(&mut w, e, 300, |w| {
        let mut t = transform(w, hook);
        t.position.y += 0.02;
        w.insert(hook, t).unwrap();
    });
    assert!(woke.is_some());
    assert!(transform(&w, e).position.y < 0.6);
}

/// A parked car in `profile`, on the floor or on a plate.
fn car(w: &mut World, height: f32, controls: Vehicle) -> Entity {
    let body = Collider {
        density: 200.0,
        ..Collider::cuboid(Vec3::new(2.0, 0.6, 1.4))
    };
    let place = at(0.0, height, 0.0);
    w.spawn((place, RigidBody::dynamic(), body, controls))
        .unwrap()
}

#[test]
fn a_car_held_by_its_brakes_sleeps_until_its_controls_change() {
    let braked = Vehicle {
        brake: 1.0,
        ..Vehicle::default()
    };
    let parked = Vehicle {
        handbrake: 1.0,
        ..Vehicle::default()
    };
    let turned = Vehicle {
        steer: 0.5,
        ..Vehicle::default()
    };
    for profile in [PROFILE_3D, PROFILE_2D] {
        for (name, held) in [("brake", braked), ("handbrake", parked), ("steer", turned)] {
            let (mut w, _p) = sleepy(profile);
            let e = car(&mut w, 1.2, held);
            // In 2D its springs swing for a thousand ticks, brakes or none.
            assert!(settles(&mut w, e, 1500), "profile {profile}: {name}");
            let released = Vehicle {
                brake: 0.0,
                handbrake: 0.0,
                steer: 0.0,
                ..w.get::<Vehicle>(e).unwrap()
            };
            w.insert(e, released).unwrap();
            assert_eq!(wakes(&mut w, e, 1, |_| {}), Some(0), "{name} let go");
        }
    }
}

/// A 3D car stands on rays: no contact tells that its ground has gone.
#[test]
fn a_parked_car_wakes_when_what_it_stands_on_goes() {
    for dynamic in [false, true] {
        let (mut w, _p) = sleepy(PROFILE_3D);
        let plate = Collider::cuboid(Vec3::new(8.0, 1.0, 8.0));
        let under = if dynamic {
            spawn_body(&mut w, at(0.0, 0.5, 0.0), RigidBody::dynamic(), plate)
        } else {
            spawn_static(&mut w, at(0.0, 0.5, 0.0), plate)
        };
        let parked = Vehicle {
            handbrake: 1.0,
            ..Vehicle::default()
        };
        let e = car(&mut w, 2.2, parked);
        assert!(settles(&mut w, e, 900), "dynamic {dynamic}");
        let slept = w.snapshot();
        w.despawn(under).unwrap();
        assert!(
            wakes(&mut w, e, 2, |_| {}).is_some(),
            "ground gone, dynamic {dynamic}"
        );
        w.restore(&slept).unwrap();
        w.insert(under, at(0.0, -5.0, 0.0)).unwrap();
        assert!(
            wakes(&mut w, e, 2, |_| {}).is_some(),
            "ground moved, dynamic {dynamic}"
        );
    }
}

/// A character pushes by its own impulses, never through the solver: one
/// that only stands near a box, its height off by a rounding each tick,
/// leaves it asleep, and one that walks into it wakes it.
#[test]
fn a_box_beside_a_standing_character_sleeps() {
    let (mut w, _p) = sleepy(PROFILE_3D);
    let e = spawn_body(&mut w, at(0.8, 0.5, 0.0), RigidBody::dynamic(), cube());
    let c = w
        .spawn((at(0.0, 0.92, 0.0), Collider::capsule(0.25, 1.2), heavy()))
        .unwrap();
    assert!(settles(&mut w, e, 400));
    let walker = CharacterController {
        movement: Vec3::X * 2.0,
        ..w.get::<CharacterController>(c).unwrap()
    };
    w.insert(c, walker).unwrap();
    let start = transform(&w, e).position.x;
    run(&mut w, 60);
    assert!(transform(&w, e).position.x > start + 0.05);
}

#[test]
fn what_hung_from_a_joint_wakes_when_the_joint_goes() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        let (mut w, _p) = sleepy(profile);
        let e = spawn_body(&mut w, at(0.0, 3.0, 0.0), RigidBody::dynamic(), cube());
        let hinge = Joint {
            kind: JOINT_REVOLUTE,
            anchor: Vec3::Y * 0.5,
            other_anchor: Vec3::Y * 3.5,
            axis: Vec3::Z,
            ..Joint::default()
        };
        w.insert(e, hinge).unwrap();
        assert!(settles(&mut w, e, 400), "profile {profile}");
        w.remove::<Joint>(e).unwrap();
        assert_eq!(wakes(&mut w, e, 1, |_| {}), Some(0));
        run(&mut w, 120);
        assert!(transform(&w, e).position.y < 0.6);
    }
}
