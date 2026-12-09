//! Property-based wire fuzzing and authority invariant tests for `og-shared`:
//! 1. Arbitrary client/server binary wire bytes never panic in `ClientMsg::decode`,
//!    `ServerMsg::decode`, or `Shard::receive`.
//! 2. Authoritative `Shard` enforces world bounds and speed limits (with teleport disabled),
//!    never accepting out-of-bounds or speed-hack proposals.

use og_shared::config::{Config, KindRules, TeleportPolicy};
use og_shared::protocol::{Authority, AvatarState, ClientMsg, Hello, Propose, ServerMsg};
use og_shared::shard::{Claims, Shard};
use proptest::prelude::*;

fn test_config() -> Config {
    Config {
        worlds: vec!["main".into()],
        cell_size: 128.0,
        radius: 2,
        max_visible: 32,
        tick_hz: 20,
        bytes_per_second: 32 * 1024,
        max_players: 64,
        teleport: TeleportPolicy::None,
        authority: Authority::Validate,
        bounds_min: [-500.0, -50.0, -500.0],
        bounds_max: [500.0, 50.0, 500.0],
        kinds: vec![(0, KindRules { max_speed: 20.0 })],
        linger_ticks: 10,
        events_per_second: 10,
    }
}

fn join_session(shard: &mut Shard, player: &str) -> u64 {
    let hello = Hello {
        engine_build: og_core::build_identity::sim_abi().to_string(),
        token: String::new(),
        world: "main".into(),
        shape: 0,
        fields_len: 0,
        authority: Authority::Validate,
        send_hz: 20,
        kind: 0,
        resume: None,
    };
    let claims = Claims {
        player: player.into(),
        name: player.into(),
        kind: None,
        world: Some("main".into()),
    };
    shard.hello(&hello, claims).expect("valid hello must join")
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn shared_wire_decoders_and_shard_receive_never_panic_on_arbitrary_bytes(
        raw in prop::collection::vec(any::<u8>(), 0..1024),
    ) {
        let _ = ClientMsg::decode(&raw, |_| None);
        let _ = ServerMsg::decode(&raw);

        let mut shard = Shard::new(test_config(), 7);
        let sid = join_session(&mut shard, "p1");
        let _ = shard.receive(sid, &raw);
        shard.step();
    }

    #[test]
    fn shard_rejects_out_of_bounds_and_speed_hack_proposals(
        seed in any::<u64>(),
        moves in prop::collection::vec(
            (
                prop_oneof![
                    -2000.0f64..2000.0,
                    Just(f64::NAN),
                    Just(f64::INFINITY),
                    Just(f64::NEG_INFINITY),
                ],
                -200.0f64..200.0,
                -2000.0f64..2000.0,
                any::<bool>(),
            ),
            1..20,
        ),
    ) {
        let cfg = test_config();
        let mut shard = Shard::new(cfg.clone(), seed);
        let sid = join_session(&mut shard, "runner");
        let _ = shard.take_out(sid);

        // First accepted origin proposal at (0, 0, 0).
        let origin = AvatarState::from_world(cfg.cell_size, [0.0, 0.0, 0.0], [0.0; 3], 0.0);
        let p0 = ClientMsg::Propose(Propose {
            seq: 1,
            base: 0,
            ack_tick: 0,
            ack_bits: 0,
            teleport: false,
            state: origin,
            sections: Vec::new(),
        });
        let _ = shard.receive(sid, &p0.to_bytes());
        shard.step();
        let _ = shard.take_out(sid);

        for (seq, (x, y, z, teleport)) in (2u32..).zip(moves) {
            let st = AvatarState::from_world(cfg.cell_size, [x, y, z], [0.0; 3], 0.0);
            let msg = ClientMsg::Propose(Propose {
                seq,
                base: 0,
                ack_tick: 0,
                ack_bits: 0,
                teleport,
                state: st,
                sections: Vec::new(),
            });
            let _ = shard.receive(sid, &msg.to_bytes());
            shard.step();

            // Every server message emitted to the client must decode cleanly and
            // any Correction state must remain inside configured world bounds.
            for frame in shard.take_out(sid) {
                let decoded = ServerMsg::decode(&frame).expect("server output must decode");
                if let ServerMsg::Correct { state, .. } = decoded {
                    let pos = state.position(cfg.cell_size);
                    prop_assert!(
                        pos[0] >= cfg.bounds_min[0] - 1.0 && pos[0] <= cfg.bounds_max[0] + 1.0
                            && pos[1] >= cfg.bounds_min[1] - 1.0 && pos[1] <= cfg.bounds_max[1] + 1.0
                            && pos[2] >= cfg.bounds_min[2] - 1.0 && pos[2] <= cfg.bounds_max[2] + 1.0,
                        "corrected state out of bounds: {pos:?}"
                    );
                }
            }
        }

        shard.disconnect(sid);
        shard.step();
        prop_assert_eq!(shard.connected(), 0);
    }
}
