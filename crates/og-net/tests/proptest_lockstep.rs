//! Property-based lockstep and rollback convergence tests for `og-net`:
//! Across randomized input delays, lockstep vs rollback modes, randomized input
//! streams, and lossy/reordered unreliable delivery, both peers must converge to
//! identical confirmed world hashes with zero desyncs.

use og_net::protocol::{Event, LOCKSTEP_CHANNEL, Payload};
use og_net::{Config, Gate, Lockstep, TickWorld};
use proptest::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
struct SimWorld {
    tick: u64,
    state: u64,
}

impl SimWorld {
    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16);
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.state.to_le_bytes());
        out
    }

    fn restore(&mut self, bytes: &[u8]) {
        self.tick = u64::from_le_bytes(bytes[..8].try_into().unwrap());
        self.state = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
    }

    fn step(&mut self, inputs: &[Vec<u8>]) {
        let mut acc = self.state;
        for (seat, bytes) in inputs.iter().enumerate() {
            for &b in bytes {
                acc = acc
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(u64::from(b) + seat as u64 + 1);
            }
        }
        self.state = acc.wrapping_add(self.tick);
        self.tick += 1;
    }
}

impl TickWorld for SimWorld {
    fn hash(&mut self) -> u64 {
        self.state
    }

    fn snapshot(&mut self) -> (u64, Vec<u8>) {
        (self.state, self.bytes())
    }
}

struct Peer {
    id: u32,
    ls: Lockstep,
    world: SimWorld,
    cfg: Config,
}

struct NetSim {
    rng: u64,
    max_jitter: u64,
    drop_pct: u64,
    seq: u64,
    flight: Vec<(u64, u64, u32, u32, Value)>,
    last_reliable_due: BTreeMap<(u32, u32), u64>,
}

impl NetSim {
    fn next_u64(&mut self) -> u64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn enqueue(&mut self, now: u64, from: u32, to: u32, data: Value, lossy: bool) {
        if lossy && self.drop_pct > 0 && (self.next_u64() % 100) < self.drop_pct {
            return;
        }
        let jitter = if self.max_jitter > 0 {
            self.next_u64() % (self.max_jitter + 1)
        } else {
            0
        };
        let mut due = now + 1 + jitter;
        if !lossy {
            let entry = self.last_reliable_due.entry((from, to)).or_insert(0);
            if due < *entry {
                due = *entry;
            }
            *entry = due;
        }
        self.seq += 1;
        self.flight.push((due, self.seq, from, to, data));
    }
}

fn drive_session(
    cfg: Config,
    seed: u64,
    max_jitter: u64,
    drop_pct: u64,
    p0_inputs: &[u8],
    p1_inputs: &[u8],
    target_ticks: u64,
) -> (Option<u64>, Option<u64>, bool, bool) {
    let mut peers = vec![
        Peer {
            id: 0,
            ls: Lockstep::new(),
            world: SimWorld { tick: 0, state: 1 },
            cfg,
        },
        Peer {
            id: 1,
            ls: Lockstep::new(),
            world: SimWorld { tick: 0, state: 1 },
            cfg,
        },
    ];
    let roster = vec![(0, String::new()), (1, String::new())];
    peers[0].ls.on_event(&Event::Joined {
        peer: 0,
        peers: vec![(0, String::new())],
        room: "r".into(),
    });
    peers[0].ls.on_event(&Event::PeerJoined {
        peer: 1,
        name: String::new(),
        was: None,
    });
    peers[1].ls.on_event(&Event::Joined {
        peer: 1,
        peers: roster,
        room: "r".into(),
    });

    let mut net = NetSim {
        rng: seed | 1,
        max_jitter,
        drop_pct,
        seq: 0,
        flight: Vec::new(),
        last_reliable_due: BTreeMap::new(),
    };

    for frame in 0..400u64 {
        // Deliver due packets in deterministic (due, seq) order.
        net.flight.sort_by_key(|m| (m.0, m.1));
        let mut keep = Vec::new();
        let mut deliver = Vec::new();
        for item in net.flight.drain(..) {
            if item.0 <= frame {
                deliver.push(item);
            } else {
                keep.push(item);
            }
        }
        net.flight = keep;
        for (_, _, from, to, data) in deliver {
            if let Some(p) = peers.iter_mut().find(|p| p.id == to) {
                p.ls.on_event(&Event::Message {
                    from,
                    channel: Some(LOCKSTEP_CHANNEL.into()),
                    payload: Payload::Json(data),
                });
            }
        }

        for peer in &mut peers {
            let stream = if peer.id == 0 { p0_inputs } else { p1_inputs };
            let inp = stream[(peer.world.tick as usize) % stream.len()];
            peer.ls.set_local(vec![peer.id as u8, inp]);
            peer.ls.set_clock(frame * 16);

            let mut steps = 0;
            while steps < 8 {
                let tick = peer.world.tick;
                let mut snap_fn = || peer.world.bytes();
                match peer.ls.gate(&peer.cfg, tick, &mut snap_fn) {
                    Gate::Wait => break,
                    Gate::Restore { snapshot, .. } | Gate::Rewind { snapshot, .. } => {
                        peer.world.restore(&snapshot);
                    }
                    Gate::Go => {
                        let inputs: Vec<Vec<u8>> = (0..2)
                            .map(|s| peer.ls.input(tick, s).unwrap_or(&[]).to_vec())
                            .collect();
                        peer.world.step(&inputs);
                        peer.ls.after_tick(peer.world.tick, &mut peer.world);
                        steps += 1;
                    }
                }
            }
        }

        // Route outbound messages.
        let mut outbound = Vec::new();
        for p in &mut peers {
            for (to, data, lossy) in p.ls.take_out() {
                outbound.push((p.id, to, data, lossy));
            }
        }
        for (from, to, data, lossy) in outbound {
            for dst in [0u32, 1u32] {
                if dst != from && (to.is_none() || to == Some(dst)) {
                    net.enqueue(frame, from, dst, data.clone(), lossy);
                }
            }
        }

        if peers
            .iter()
            .all(|p| p.ls.final_tick().is_some_and(|ft| ft >= target_ticks))
        {
            break;
        }
    }

    let h0 = peers[0].ls.final_hash(target_ticks);
    let h1 = peers[1].ls.final_hash(target_ticks);
    let d0 = peers[0].ls.take_desync().is_some();
    let d1 = peers[1].ls.take_desync().is_some();
    (h0, h1, d0, d1)
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 48,
        ..ProptestConfig::default()
    })]

    #[test]
    fn lockstep_and_rollback_converge_under_loss_and_jitter(
        rollback in any::<bool>(),
        delay in 1u32..4,
        max_pred in 1u32..5,
        seed in any::<u64>(),
        jitter in 0u64..4,
        drop_pct in 0u64..20,
        p0_in in prop::collection::vec(any::<u8>(), 4..32),
        p1_in in prop::collection::vec(any::<u8>(), 4..32),
    ) {
        let cfg = Config {
            enabled: true,
            players: 2,
            input_delay_ticks: delay,
            hash_every_ticks: 4,
            rollback,
            max_prediction_ticks: if rollback { max_pred } else { 0 },
            stall_timeout_ms: 0,
            ..Config::default()
        };
        let target = 24;
        let (h0, h1, d0, d1) = drive_session(cfg, seed, jitter, drop_pct, &p0_in, &p1_in, target);
        prop_assert!(h0.is_some() && h1.is_some(), "peers did not confirm tick {target}: {h0:?} / {h1:?}");
        prop_assert_eq!(h0, h1, "confirmed hashes diverged");
        prop_assert!(!d0 && !d1, "unexpected desync reported");
    }
}
