//! The room's lifecycle, the host's side: what the engine asks for and what the host delivers.

use super::*;

pub(crate) fn has_outbox(engine: u32) -> bool {
    with(engine, |n| !n.host_later && !n.outbox.is_empty())
}

/// `og_room_take`: the ops since the last call, oldest first; none while the
/// host has yet to name what carries the rooms.
pub fn og_room_take(engine: u32) -> Vec<RoomHostOp> {
    with(engine, |n| {
        if n.host_later {
            return Vec::new();
        }
        std::mem::take(&mut n.outbox)
    })
}

pub(super) const CANCELLED: &str = "cancelled: roomLeave while joining";

/// og.RoomJoined for a room this engine did not get into.
pub(super) fn not_joined(reason: &str) -> (&'static str, Value) {
    (
        JOINED,
        json!({ "ok": false, "room": "", "peer": 0, "peers": 0, "reason": reason }),
    )
}

/// `og_room_set_host`: what carries the rooms, and with `join` the room a
/// Play link (`?room=<id>`) puts this engine in. The engine joins it itself
/// (once: a link is not joined again after a leave), so the game hears the
/// same og.RoomJoined as for its own roomJoin, and a roomJoin of its own
/// meanwhile is refused as one already being joined. Without a host, or
/// with a malformed id, og.RoomJoined says why.
///
/// A request the game made before the host was named (CreateOptions.roomsLater)
/// goes to it now, or og.RoomJoined says there is none. A Play link takes its
/// place: the player asked for that room.
pub fn og_room_set_host(engine: u32, info: &[u8]) -> Result<(), String> {
    let RoomHostInfo { host, join } = wire::decode(Some(info), "info")?;
    with(engine, |n| {
        n.host = host;
        let waited = std::mem::take(&mut n.host_later) && n.stage == Stage::Joining;
        let linked = protocol::valid_room(&join);
        if waited && (linked || !n.carries_rooms()) {
            n.outbox.clear();
            n.stage = Stage::None;
            if !linked {
                n.pending
                    .push(not_joined("unavailable: this page carries no rooms"));
            }
        }
        if join.is_empty() || n.link == join {
            return;
        }
        n.link = join.clone();
        if !linked {
            n.pending.push(not_joined(&format!(
                "the Play link's room '{join}' is not a room id: 1 to 64 of letters, digits, '.', '_' and '-'"
            )));
            return;
        }
        if !n.carries_rooms() {
            n.link.clear();
            if n.link_waiting != join {
                n.link_waiting = join.clone();
                n.pending.push(not_joined(&format!(
                    "the Play link's room '{join}': this page carries no rooms (the platform's Player answers room.join)"
                )));
            }
            return;
        }
        match can_join(n) {
            Ok(()) => {
                n.stage = Stage::Joining;
                n.outbox.push(RoomHostOp::Join(RoomHostJoin {
                    room: join,
                    name: String::new(),
                }));
            }
            Err(e) => n
                .pending
                .push(not_joined(&format!("the Play link's room '{join}': {e}"))),
        }
    });
    Ok(())
}

/// `og_room_deliver`: one event from the host.
pub fn og_room_deliver(engine: u32, event: &[u8]) -> Result<(), String> {
    let event: RoomHostEvent = wire::decode(Some(event), "event")?;
    let e = match event {
        RoomHostEvent::Joined(e) => Event::Joined {
            room: e.room,
            peer: e.peer,
            peers: e.peers.into_iter().map(|p| (p.peer, p.name)).collect(),
        },
        RoomHostEvent::PeerJoined(e) => Event::PeerJoined {
            peer: e.peer,
            name: e.name,
            was: e.was,
        },
        RoomHostEvent::PeerLeft(e) => Event::PeerLeft { peer: e.peer },
        RoomHostEvent::Message(e) => Event::Message {
            from: e.from,
            channel: e.channel,
            payload: e
                .bytes
                .map_or_else(|| Payload::Json(e.data.to_json()), Payload::Bytes),
        },
        RoomHostEvent::Left(e) => Event::Left { reason: e.reason },
        RoomHostEvent::Error(e) => Event::Error {
            op: e.op,
            code: e.code,
            message: e.message,
        },
    };
    let tick = tick_of(engine);
    with(engine, |n| {
        n.ls.set_clock(crate::author::probe::now_ms() as u64);
        n.ls.on_event(&e);
        match e {
            Event::Joined { room, peer, peers } => {
                n.stage = Stage::In;
                n.room = room.clone();
                n.peer = peer;
                n.peers = peers.into_iter().collect();
                n.peers.entry(peer).or_default();
                let count = n.peers.len();
                n.pending.push((
                    JOINED,
                    json!({ "ok": true, "room": room, "peer": peer, "peers": count, "reason": "" }),
                ));
            }
            Event::PeerJoined { peer, name, .. } => {
                n.peers.insert(peer, name);
                let count = n.peers.len();
                n.pending
                    .push((PEER_JOINED, json!({ "peer": peer, "peers": count })));
            }
            Event::PeerLeft { peer } => {
                n.peers.remove(&peer);
                let count = n.peers.len();
                n.pending
                    .push((PEER_LEFT, json!({ "peer": peer, "peers": count })));
            }
            Event::Left { .. } => {
                if n.stage == Stage::Joining {
                    n.pending.push(not_joined(CANCELLED));
                }
                let was = (n.stage == Stage::In).then_some(n.peer);
                n.stage = Stage::None;
                n.room.clear();
                n.peers.clear();
                if let Some(peer) = was {
                    n.pending
                        .push((PEER_LEFT, json!({ "peer": peer, "peers": 0 })));
                }
            }
            Event::Error { op, code, message } => {
                if matches!(op.as_str(), "create" | "join" | "quick") && n.stage != Stage::In {
                    n.stage = Stage::None;
                    n.pending.push(not_joined(&format!("{code}: {message}")));
                } else if let Ok(eng) = engine_of(engine)
                    && let Ok(mut st) = eng.state.try_borrow_mut()
                {
                    st.log.push(json!({ "tick": tick, "warning": true, "text": format!("room {op}: {code}: {message}") }));
                }
            }
            Event::Message {
                from,
                channel,
                payload,
            } => {
                if !channel.as_deref().is_some_and(|c| c.starts_with("og.")) {
                    n.next_message = n.next_message.wrapping_add(1).max(1);
                    let id = n.next_message;
                    let binary = matches!(payload, Payload::Bytes(_));
                    n.messages.push_back(Message {
                        id,
                        from,
                        tick: None,
                        payload,
                    });
                    while n.messages.len() > KEEP_MESSAGES {
                        n.messages.pop_front();
                    }
                    n.pending.push((
                        MESSAGE,
                        json!({ "from": from, "message": id, "binary": binary }),
                    ));
                }
            }
        }
        flush(engine, n, tick);
    });
    Ok(())
}
