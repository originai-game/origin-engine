//! The tick: whether the session lets it run, and what follows it.

use super::*;

/// og.Lockstep's settings as the world holds them.
pub(super) fn config(eng: &Engine, world: &World) -> Config {
    let layout = eng.state.borrow().layouts.get(LOCKSTEP).cloned();
    let v = layout.and_then(|l| {
        let id = world.id_by_name(LOCKSTEP).ok()?;
        l.read::<record::Lockstep>(&world.resource_bytes(id).ok()?)
            .ok()
    });
    let Some(v) = v else {
        return Config::default();
    };
    // A script's peer that compiles its pipelines for a screenshot is silent
    // for as long as its machine takes, and still plays: it keeps its seat.
    let unpaced = eng.render.borrow().display.kind.unpaced();
    Config {
        enabled: v.enabled,
        players: v.players.clamp(1, 16),
        input_delay_ticks: if v.mode == NetMode::Rollback {
            v.input_delay_ticks.min(30)
        } else {
            v.input_delay_ticks.clamp(1, 30)
        },
        hash_every_ticks: v.hash_every_ticks,
        rollback: v.mode == NetMode::Rollback,
        max_prediction_ticks: v.max_prediction_ticks.clamp(1, 30),
        stall_timeout_ms: if unpaced {
            0
        } else {
            v.stall_timeout_ms.min(600_000)
        },
        rejoin: v.rejoin,
        budget: with(eng.id, |n| n.cost.budget(world.time().seconds(1))),
        state_bytes: with(eng.id, |n| n.shape.state_bytes as u32),
        shape: with(eng.id, |n| n.shape.fingerprint),
    }
}

/// The probe's tick gate: whether the next tick may run.
/// Whether lockstep (or rollback) runs on this engine now: its world is
/// shared with the room's other peers.
pub(crate) fn session_running(engine: u32) -> bool {
    crate::engine::engine(engine)
        .is_ok_and(|eng| eng.modules.net.try_borrow().is_ok_and(|n| n.ls.running()))
}

/// The last tick that never runs again, while a session runs.
pub(crate) fn final_tick(engine: u32) -> Option<u64> {
    let eng = crate::engine::engine(engine).ok()?;
    eng.modules.net.try_borrow().ok()?.ls.final_tick()
}

pub(crate) fn gate(engine: u32, world: &mut World) -> bool {
    if !with(engine, |n| n.ls.me().is_some()) {
        return true;
    }
    gate_active(engine, world)
}

// A guarded entry into the engine's `net` module (wasm-modules.json).
#[inline(never)]
fn gate_active(engine: u32, world: &mut World) -> bool {
    let Ok(eng) = engine_of(engine) else {
        return true;
    };
    let cfg = config(&eng, world);
    if cfg.enabled {
        // Before the start's snapshot, so every peer's world holds them.
        for name in SEAT_EVENTS {
            if let Err(e) = crate::engine::lazy::ensure(&eng, world, name) {
                eng.state
                    .borrow_mut()
                    .log
                    .push(json!({ "tick": world.time().tick, "warning": true, "text": e }));
            }
        }
    }
    // A run that could not stay in step is refused before it starts: the
    // room stays a lobby, and the game hears why once.
    if with(engine, |n| n.ls.would_start(&cfg))
        && let Some(why) = crate::world::stream::cells::session_refusal(&eng, world)
    {
        let text = format!("lockstep: not started: {why}");
        let mut st = eng.state.borrow_mut();
        if st.ui_warned.insert(text.clone()) {
            st.log
                .push(json!({ "tick": world.time().tick, "warning": true, "text": text }));
        }
        return true;
    }
    loop {
        let tick = world.time().tick;
        let gate = with(engine, |n| {
            n.ls.set_clock(
                n.frame_clock
                    .unwrap_or_else(|| crate::author::probe::now_ms() as u64),
            );
            let g = n.ls.gate(&cfg, tick, &mut || world.snapshot());
            let players = n.ls.players().unwrap_or(0);
            for (peer, seat, ms) in n.ls.take_stalls() {
                n.pending.push((
                    PEER_STALLED,
                    json!({ "peer": peer, "seat": seat.unwrap_or(players), "silentMs": ms.min(u64::from(u32::MAX)) }),
                ));
            }
            flush(engine, n, tick);
            g
        });
        match gate {
            Gate::Go => {
                with(engine, |n| {
                    n.cost.started = Some(crate::author::probe::now_ms())
                });
                return true;
            }
            Gate::Wait => return false,
            Gate::Rewind { snapshot, tick: to } => {
                let t0 = crate::author::probe::now_ms();
                if let Err(e) = crate::world::save::rewind(&eng, world, &snapshot, to, &[LOCKSTEP])
                {
                    eng.state.borrow_mut().log.push(json!({
                        "tick": tick, "warning": true,
                        "text": format!("rollback: the rewind to tick {to} failed: {e}; this peer leaves the room"),
                    }));
                    with(engine, |n| n.outbox.push(RoomHostOp::Leave));
                    return true;
                }
                if let Some(link) = og_audio::link(engine) {
                    let tick_ms = (world.time().seconds(1) * 1000.0).max(1.0);
                    link.rewound(to, tick, (LATE_PLAY_MS as f64 / tick_ms).ceil() as u64);
                }
                let ms = crate::author::probe::now_ms() - t0;
                with(engine, |n| Cost::note(&mut n.cost.rewind_ms, ms));
            }
            Gate::Restore { snapshot, .. } => {
                if let Err(e) =
                    crate::world::save::restore_session(&eng, world, &snapshot, &[LOCKSTEP])
                {
                    eng.state.borrow_mut().log.push(json!({
                        "tick": tick, "warning": true,
                        "text": format!("lockstep: the peer's snapshot was refused: {e}; this peer leaves lockstep"),
                    }));
                    with(engine, |n| n.outbox.push(RoomHostOp::Leave));
                    return true;
                }
            }
        }
    }
}

/// The world lockstep hashes after a tick, and snapshots on the ticks it
/// keeps one of (og-net's `TickWorld`).
struct Kept<'a>(&'a World);

impl og_net::TickWorld for Kept<'_> {
    fn hash(&mut self) -> u64 {
        self.0.world_hash()
    }

    fn snapshot(&mut self) -> (u64, Vec<u8>) {
        let bytes = self.0.snapshot_with_mode(og_core::SnapshotMode::SimOnly);
        (self.0.world_hash(), bytes)
    }
}

/// After every tick: this peer's input for the tick inputDelayTicks on, and the
/// world's hash.
pub(crate) fn after_tick(engine: u32, world: &mut World) {
    if !with(engine, |n| n.ls.running()) {
        return;
    }
    after_tick_active(engine, world);
}

// A guarded entry into the engine's `net` module (wasm-modules.json).
#[inline(never)]
fn after_tick_active(engine: u32, world: &mut World) {
    let tick = world.time().tick;
    with(engine, |n| {
        let ran = crate::author::probe::now_ms();
        // This tick's commands go with this peer's input inputDelayTicks on,
        // after its state (whole, so the commands start where every peer
        // reads them).
        let given = std::mem::take(&mut n.given);
        if !given.is_empty() {
            if n.ls.local().len() != n.shape.state_bytes {
                let zero = state_zero(engine, n.shape.input());
                n.ls.set_local(zero);
            }
            for c in &given {
                n.ls.push_commands(c);
            }
        }
        n.ls.after_tick(tick, &mut Kept(world));
        // A re-simulated tick pays for its hash, and its snapshot where one
        // is kept, so the budget counts them.
        let kept = crate::author::probe::now_ms();
        Cost::note(&mut n.cost.keep_ms, kept - ran);
        if let Some(t0) = n.cost.started.take() {
            Cost::note(&mut n.cost.tick_ms, kept - t0);
        }
        flush(engine, n, tick);
    });
}

pub(super) fn send(
    ctx: &og_ecs::SystemContext<'_>,
    layouts: &BTreeMap<String, crate::host::codec::Layout>,
    name: &str,
    v: &Value,
) -> og_core::Result<()> {
    let Some(layout) = layouts.get(name) else {
        return Ok(());
    };
    let bytes = layout
        .encode(None, Some(v))
        .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
    ctx.send_bytes(ctx.id_by_name(name)?, &bytes)
}
