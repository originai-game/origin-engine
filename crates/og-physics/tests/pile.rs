//! Determinism of the 500-body pile (`support/pile.rs`), in the shape of
//! og-ecs's bouncing boxes: two runs from one seed end in the same world
//! after 3600 ticks, and a run snapshotted at tick 1800 and restored into a
//! fresh world ends there too.
//!
//! Ways this could fail, each of which this test would catch: rapier state
//! surviving the tick outside the world (restore diverges); a hash-map or
//! pointer order leaking into body insertion (runs diverge); contacts carried
//! outside the snapshot (Started/Ended differ after restore); the step doing
//! nothing (the pile does not move, events are not counted).

use crate::support;

use og_physics::*;
use std::time::Instant;
use support::pile::{self, BODIES, PileStats};

#[test]
fn the_pile_is_deterministic_and_a_restore_at_tick_1800_ends_in_the_same_world() {
    #[allow(clippy::disallowed_methods)] // reports the test's own run time
    let started = Instant::now();
    let full = matches!(std::env::var("OG_GATE_ALL").as_deref(), Ok("1"))
        || std::env::var_os("OG_PHYSICS_PILE_REPORT").is_some();
    let ticks: u32 = if full { 3600 } else { 1200 };
    let half_tick = ticks / 2;
    // The second run goes on its own thread (a world is Send); it is the
    // same simulation either way.
    let second = std::thread::spawn(move || {
        let (mut b, _pb) = pile::build(42);
        let start = b.world_hash();
        pile::run(&mut b, ticks);
        (start, b)
    });
    let (mut a, _pa) = pile::build(42);
    let start_hash = a.world_hash();

    pile::run(&mut a, half_tick);
    let half = a.snapshot();
    let half_hash = a.world_hash();
    pile::run(&mut a, half_tick);
    let a_secs = started.elapsed().as_secs_f64();

    let (b_start, b) = second.join().unwrap();
    assert_eq!(b_start, start_hash);
    assert_eq!(a.time().tick, u64::from(ticks));
    assert_eq!(
        a.world_hash(),
        b.world_hash(),
        "two runs from seed 42 diverged"
    );
    assert_eq!(a.snapshot(), b.snapshot());

    // A fresh world (another seed: the snapshot carries the rng) restored at
    // `half_tick` ends in the same world as the uninterrupted run.
    let (mut c, _pc) = pile::build(99);
    c.restore(&half).unwrap();
    assert_eq!(c.world_hash(), half_hash);
    pile::run(&mut c, half_tick);
    assert_eq!(c.time().tick, u64::from(ticks));
    assert_eq!(c.world_hash(), a.world_hash(), "the restored run diverged");

    // The run did something: bodies collided, crossed the sensor and churned.
    let stats = *a.resource::<PileStats>().unwrap();
    let min_started = if full { 1_000 } else { 250 };
    let min_ended = if full { 500 } else { 100 };
    assert!(
        stats.started > min_started && stats.ended > min_ended,
        "{stats:?}"
    );
    assert!(stats.entered > 0 && stats.exited > 0, "{stats:?}");
    assert_eq!(stats.churned, u64::from(ticks / 20), "{stats:?}");
    assert_ne!(a.world_hash(), start_hash);
    let bodies = a
        .query(&og_ecs::QueryDesc::new().read::<RigidBody>())
        .unwrap()
        .entity_count();
    assert_eq!(bodies, BODIES + 1, "500 dynamic bodies and the paddle");

    // A different seed is a different world.
    let (mut d, _pd) = pile::build(43);
    pile::run(&mut d, 1);
    let (mut e, _pe) = pile::build(42);
    pile::run(&mut e, 1);
    assert_ne!(d.world_hash(), e.world_hash());

    let total = started.elapsed().as_secs_f64();
    let report = format!(
        "{{\"bodies\":{BODIES},\"ticks\":{ticks},\"seed\":42,\"hash_tick_0\":\"{start_hash:016x}\",\"hash_tick_{half_tick}\":\"{half_hash:016x}\",\"hash_tick_{ticks}\":\"{:016x}\",\"hash_tick_{ticks}_restored\":\"{:016x}\",\"stats\":{{\"collision_started\":{},\"collision_ended\":{},\"sensor_entered\":{},\"sensor_exited\":{},\"churned\":{}}},\"first_run_seconds\":{a_secs:.3},\"ms_per_tick\":{:.3},\"test_seconds\":{total:.3},\"profile\":\"{}\"}}\n",
        a.world_hash(),
        c.world_hash(),
        stats.started,
        stats.ended,
        stats.entered,
        stats.exited,
        stats.churned,
        a_secs * 1000.0 / ticks as f64,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    );
    print!("{report}");
    if let Some(path) = std::env::var_os("OG_PHYSICS_PILE_REPORT") {
        std::fs::write(path, report).unwrap();
    }
}

/// Lanes change who steps a world, never the world: a pen of the pile's
/// bodies large enough to go to the lanes pool (`pool_bodies` for this
/// process's thread count) stepped there and stepped with that world's
/// lanes off ends in the same world after 300 ticks, and the first run did
/// go to the pool when this process has one. The setting is each world's,
/// so tests running meanwhile keep their own.
#[test]
fn a_pen_on_the_lanes_and_off_them_ends_in_the_same_world() {
    let lanes = og_lanes::report();
    let bodies = pool_bodies(lanes.threads.max(2), false);
    let before = og_lanes::calls_here();
    let (mut a, _pa) = pile::pen(bodies, 5);
    pile::run(&mut a, 300);
    let on = og_lanes::calls_here() - before;
    let (mut b, pb) = pile::pen(bodies, 5);
    pb.set_lanes(PhysicsLanes {
        on: false,
        grains: None,
    });
    let before = og_lanes::calls_here();
    pile::run(&mut b, 300);
    assert_eq!(
        og_lanes::calls_here(),
        before,
        "a world with its lanes off split"
    );
    assert_eq!(a.world_hash(), b.world_hash(), "lanes on and off diverged");
    assert_eq!(a.snapshot(), b.snapshot());
    if lanes.on {
        // Every step went to the pool with its bodies.
        assert!(on >= 300, "{on} parallel calls");
    }
}
