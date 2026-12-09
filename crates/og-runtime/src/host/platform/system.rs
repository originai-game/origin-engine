//! The og.platform system and the probe's dump.

use super::*;
use crate::host::wire::ToJson;
use serde_json::{Value, json};

/// Registers og.PlatformAnswered, og.PlatformChunk and the og.platform system (front).
pub(crate) fn mount(world: &mut World, mount: crate::engine::Mount<'_>) -> Result<(), String> {
    let engine_id = mount.id;
    world
        .register::<PlatformAnswered>()
        .map_err(|e| e.reason().to_string())?;
    world
        .register::<PlatformChunk>()
        .map_err(|e| e.reason().to_string())?;
    world
        .add_system(
            SystemDesc::new(PLATFORM_SYSTEM)
                .write::<PlatformAnswered>()
                .write::<PlatformChunk>(),
            move |ctx| {
                let tick = ctx.time().tick;
                let ms = tick_ms(engine_id);
                // The catalog versions answers and notices named, pinned
                // for og.load.data once the platform state is let go.
                let mut pins: Vec<WireValue> = Vec::new();
                let arrived = with(engine_id, |p| {
                    let inbox = std::mem::take(&mut p.inbox);
                    let mut arrived = Vec::new();
                    for (id, mut ans) in inbox {
                        if !p.log.contains_key(&id) {
                            continue;
                        }
                        let ok = ans.ok;
                        let host_time =
                            (ans.time > 0.0 && ans.time.is_finite()).then_some(ans.time);
                        if let Some(t) = host_time {
                            rebase(p, t, tick, ans.clock.as_deref(), ms);
                        }
                        if let Some(c) = &ans.clock {
                            p.clock = Some(c.clone());
                        }
                        // A slot call's store call: the slot call moves on,
                        // and only its own answer is sent.
                        let slot = p.sub.contains_key(&id);
                        let done = slot.then(|| advance_slot(p, id, &ans, tick)).flatten();
                        if ok && p.log.get(&id).is_some_and(|r| r.method == "catalog.head") {
                            pins.push(ans.data.clone());
                        }
                        ans.tick = tick;
                        if let Some(r) = p.log.get_mut(&id) {
                            r.answer = Some(ans);
                        }
                        if let Some((outer, mut answer)) = done {
                            // Every answer carries the host's time (og-platform-sdk
                            // §1): a slot call's, that of the store answer that
                            // ended it, or the clock moved on to this tick.
                            if answer.time <= 0.0
                                && let Some(t) = host_time.or_else(|| {
                                    p.base
                                        .map(|(t, at)| t + tick.saturating_sub(at) as f64 * ms)
                                })
                            {
                                answer.time = t;
                            }
                            answer.tick = tick;
                            let ok = answer.ok;
                            if let Some(r) = p.log.get_mut(&outer) {
                                r.answer = Some(answer);
                            }
                            arrived.push((outer, ok));
                        }
                        if !slot {
                            arrived.push((id, ok));
                        }
                    }
                    arrived
                });
                // Notices: numbered, kept, and announced when the game named
                // og.PlatformNotice (registered with the world).
                let notices = with(engine_id, |p| {
                    let mut out = Vec::new();
                    for n in std::mem::take(&mut p.notices_in) {
                        let time = n.time.filter(|t| t.is_finite() && *t > 0.0);
                        if let Some(t) = time {
                            rebase(p, t, tick, n.clock.as_deref(), ms);
                        }
                        p.next_notice = p.next_notice.wrapping_add(1).max(1);
                        let id = p.next_notice;
                        let kind = n.kind.map_or("", |k| k.as_str()).to_string();
                        if kind == "catalog" {
                            pins.push(n.data.clone());
                        }
                        out.push((id, kind.clone()));
                        p.notices.insert(
                            id,
                            Notice {
                                kind,
                                data: n.data,
                                time: time.unwrap_or(0.0),
                                tick,
                            },
                        );
                        while p.notices.len() > KEEP_NOTICES {
                            p.notices.pop_first();
                        }
                    }
                    out
                });
                if !pins.is_empty()
                    && let Ok(eng) = engine(engine_id)
                {
                    for data in &pins {
                        crate::world::data::pin(&eng, data);
                    }
                }
                let chunks_arrived = with(engine_id, |p| {
                    let incoming = std::mem::take(&mut p.chunks_in);
                    let mut out = Vec::with_capacity(incoming.len());
                    for c in incoming {
                        if !p.log.contains_key(&c.request) {
                            continue;
                        }
                        p.chunks.insert((c.request, c.seq), (tick, c.data));
                        out.push(PlatformChunk {
                            request: c.request,
                            seq: c.seq,
                            done: c.done,
                        });
                    }
                    // The oldest to arrive go first, and none announced in
                    // this tick or the last: its event may not be read yet.
                    while p.chunks.len() > MAX_CHUNKS {
                        let oldest = p
                            .chunks
                            .iter()
                            .filter(|(_, (at, _))| at + 1 < tick)
                            .min_by_key(|(key, (at, _))| (*at, **key))
                            .map(|(key, _)| *key);
                        let Some(key) = oldest else { break };
                        p.chunks.remove(&key);
                    }
                    out
                });
                for chunk in chunks_arrived {
                    ctx.send(chunk)?;
                }
                for (request, ok) in arrived {
                    ctx.send(PlatformAnswered { request, ok })?;
                }
                if !notices.is_empty()
                    && let Ok(id) = ctx.id_by_name(NOTICE)
                {
                    let layout = engine(engine_id)
                        .ok()
                        .and_then(|e| e.state.borrow().layouts.get(NOTICE).cloned());
                    if let Some(layout) = layout {
                        for (notice, kind) in notices {
                            let bytes = layout
                                .encode(None, Some(&json!({ "notice": notice, "kind": kind })))
                                .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
                            ctx.send_bytes(id, &bytes)?;
                        }
                    }
                }
                Ok(())
            },
        )
        .map_err(|e| e.reason().to_string())
}

/// `dump_platform`'s JSON: the host, its capabilities and every call.
pub(crate) fn dump(engine: u32) -> Value {
    with(engine, |p| {
        json!({
            "host": p.host.clone().unwrap_or_else(|| "none".into()),
            "capabilities": p.capabilities,
            "calls": p.log.iter().map(|(id, r)| {
                let mut c = json!({ "request": id, "method": r.method, "args": r.args.to_json(), "tick": r.tick, "oneway": r.oneway });
                match (&r.answer, r.oneway) {
                    (_, true) => c["state"] = json!("sent"),
                    (None, _) => c["state"] = json!("pending"),
                    (Some(_), _) => {
                        c["state"] = json!("answered");
                        c["result"] = result_of(*id, r).to_json();
                    }
                }
                c
            }).collect::<Vec<_>>(),
            "notices": p.notices.iter().map(|(n, x)| json!({
                "notice": n, "kind": x.kind, "data": x.data.to_json(), "tick": x.tick, "time": x.time,
            })).collect::<Vec<_>>(),
        })
    })
}
