//! Property-based snapshot bisection tests for `og-ecs`:
//! `step(N)` must match `step(k) -> snapshot -> restore -> step(N - k)` bit-for-bit
//! under arbitrary seeds, entity mutations, structural archetype moves, and RNG draws.

use og_core::Rng;
use og_core::math::Vec3;
use og_ecs::{Entity, QueryDesc, Reflect, SystemDesc, World, WorldDesc};
use proptest::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
struct Pos {
    p: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
struct Vel {
    v: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
struct Tag {
    flag: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
struct TickEv {
    who: u64,
    step: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
struct Tally {
    count: u64,
    checksum: u64,
}

#[derive(Clone, Debug)]
enum Op {
    Spawn {
        x: f32,
        y: f32,
        z: f32,
        vx: f32,
        tagged: bool,
    },
    ToggleTag(usize),
    Despawn(usize),
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (
            -50.0f32..50.0,
            -50.0f32..50.0,
            -50.0f32..50.0,
            -5.0f32..5.0,
            any::<bool>()
        )
            .prop_map(|(x, y, z, vx, tagged)| Op::Spawn {
                x,
                y,
                z,
                vx,
                tagged
            }),
        (0usize..32).prop_map(Op::ToggleTag),
        (0usize..32).prop_map(Op::Despawn),
    ]
}

fn make_world(seed: u32) -> World {
    let mut w = World::new(&WorldDesc {
        seed,
        tick_rate: 60,
    })
    .unwrap();
    w.register::<Pos>().unwrap();
    w.register::<Vel>().unwrap();
    w.register::<Tag>().unwrap();
    w.register::<TickEv>().unwrap();
    w.register::<Tally>().unwrap();
    w.insert_resource(Tally::default()).unwrap();

    let pos_p = w.field::<Pos>("p").unwrap();
    let vel_v = w.field::<Vel>("v").unwrap();
    w.add_system(
        SystemDesc::new("integrate")
            .write::<Pos>()
            .read::<Vel>()
            .write::<Rng>()
            .write::<TickEv>()
            .query(QueryDesc::new().write::<Pos>().read::<Vel>()),
        move |ctx| {
            let mut rng = ctx.resource_mut::<Rng>()?;
            for a in ctx.query(0)? {
                let mut ps = a.write::<Vec3>(pos_p)?;
                let vs = a.read::<Vec3>(vel_v)?;
                for (row, e) in a.entities().iter().enumerate() {
                    let jitter = rng.next_f64() as f32 - 0.5;
                    ps[row] += vs[row] * (1.0 / 60.0) + Vec3::splat(jitter * 0.01);
                    if ps[row].x.abs() > 10.0 {
                        ctx.send(TickEv {
                            who: e.to_bits(),
                            step: row as u32,
                        })?;
                    }
                }
            }
            Ok(())
        },
    )
    .unwrap();

    w.add_system(
        SystemDesc::new("tally").read::<TickEv>().write::<Tally>(),
        |ctx| {
            let mut tally = ctx.resource_mut::<Tally>()?;
            for ev in ctx.events::<TickEv>()? {
                tally.count += 1;
                tally.checksum = tally
                    .checksum
                    .wrapping_mul(31)
                    .wrapping_add(ev.who ^ u64::from(ev.step));
            }
            Ok(())
        },
    )
    .unwrap();

    w
}

fn apply_ops(w: &mut World, live: &mut Vec<Entity>, ops: &[Op]) {
    for op in ops {
        match *op {
            Op::Spawn {
                x,
                y,
                z,
                vx,
                tagged,
            } => {
                let e = w
                    .spawn((
                        Pos {
                            p: Vec3::new(x, y, z),
                        },
                        Vel {
                            v: Vec3::new(vx, 0.25, -vx * 0.5),
                        },
                    ))
                    .unwrap();
                if tagged {
                    w.insert(e, Tag { flag: 1 }).unwrap();
                }
                live.push(e);
            }
            Op::ToggleTag(i) => {
                if !live.is_empty() {
                    let e = live[i % live.len()];
                    if w.is_alive(e) {
                        if w.get::<Tag>(e).is_ok() {
                            w.remove::<Tag>(e).unwrap();
                        } else {
                            w.insert(e, Tag { flag: 2 }).unwrap();
                        }
                    }
                }
            }
            Op::Despawn(i) => {
                if !live.is_empty() {
                    let idx = i % live.len();
                    let e = live.swap_remove(idx);
                    if w.is_alive(e) {
                        w.despawn(e).unwrap();
                    }
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 64,
        ..ProptestConfig::default()
    })]

    #[test]
    fn snapshot_bisection_matches_continuous_run_bit_for_bit(
        seed in any::<u32>(),
        init_ops in prop::collection::vec(op_strategy(), 1..24),
        k in 1usize..10,
        rem in 1usize..10,
    ) {
        let mut continuous = make_world(seed);
        let mut live = Vec::new();
        apply_ops(&mut continuous, &mut live, &init_ops);

        for _ in 0..k {
            continuous.step().unwrap();
        }
        let mid_snap = continuous.snapshot();
        let mid_hash = continuous.world_hash();

        for _ in 0..rem {
            continuous.step().unwrap();
        }
        let expected_hash = continuous.world_hash();
        let expected_snap = continuous.snapshot();

        let mut restored = make_world(seed ^ 0xDEAD_BEEF);
        restored.restore(&mid_snap).unwrap();
        prop_assert_eq!(restored.world_hash(), mid_hash);
        for _ in 0..rem {
            restored.step().unwrap();
        }

        prop_assert_eq!(restored.world_hash(), expected_hash);
        prop_assert_eq!(restored.snapshot(), expected_snap);
    }
}
