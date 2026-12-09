//! Shared worlds (IDL `shared`) on the runtime, over
//! og-shared's protocol and client view.
//!
//! The engine opens no socket. It queues ops for its host (`og_shared_take`:
//! connect, send, close) and takes the host's events back
//! (`og_shared_deliver`: what carries sessions, open, message, closed,
//! refused): natively the napi addon's client (`og run --shared`), on the
//! web the engine Worker's WebSocket, both given their endpoint and token by
//! a session provider. Every event is journaled with the tick it was handed
//! at (og.platform.journal, kind `shared`, without the token) and applied
//! by the `og.shared` system as the next tick starts, so a session is host
//! input like a key press and replays without the server.
//!
//! The system, each tick: it applies what arrived (the welcome, remote
//! avatars entering and leaving as og.RemoteAvatar entities, snapshots,
//! corrections, events), reconnects a lost connection, draws every remote
//! avatar `interpDelayMs` behind the newest server time between the two
//! states around it (extrapolated briefly past the newest), and proposes
//! this client's og.SharedAvatar at og.SharedWorld.sendRateHz. To a server
//! that simulates (the welcome says), each proposal also carries the input
//! the avatar's own movement amounts to (its velocity since the last, its
//! yaw, og.SharedAvatar.buttons), and a correction is eased in instead of
//! applied at once. Nothing reads
//! the wall clock: the playout clock moves with the tick and is pulled
//! toward the snapshots' ticks.
//!
//! The records are lazy (crate::engine::lazy): a game that names none, or
//! never joins, keeps its schedule and its hash.

use crate::engine::{Engine, engine, running};
use crate::host::codec::{Layout, RecordKind};
use crate::host::wire::{
    self, SharedHostConnect, SharedHostEvent, SharedHostMessage, SharedHostOp, SharedObjectInfo,
    SharedRemote, SharedState, SharedStatus, ToJson, record,
};
use og_ecs::{Entity, QueryDesc, SystemContext, SystemDesc, World};
use og_shared::protocol::{
    ACK_WINDOW, Authority, AvatarState, ClientMsg, Hello, Input, MAX_EVENT, MAX_FIELDS, MAX_OBJECT,
    ObjectOp, Place, ServerMsg, SharedObject,
};
use og_shared::view::{Proposer, View};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[cfg(test)]
mod tests;
mod tick;
pub(crate) use tick::enable;

pub(crate) const SYSTEM: &str = "og.shared";
const WORLD: &str = "og.SharedWorld";
const AVATAR: &str = "og.SharedAvatar";
const REMOTE: &str = "og.RemoteAvatar";
const JOINED: &str = "og.SharedJoined";
const LEFT: &str = "og.SharedLeft";
const ENTERED: &str = "og.PresenceEntered";
const PRESENCE_LEFT: &str = "og.PresenceLeft";
const CORRECTED: &str = "og.SharedCorrected";
const OBJECT: &str = "og.SharedObject";
const OBJECT_CHANGED: &str = "og.SharedObjectChanged";
const OBJECT_GONE: &str = "og.SharedObjectGone";
const OP_ANSWERED: &str = "og.SharedOpAnswered";
/// Registered together (crate::engine::lazy).
pub(crate) const RECORDS: [&str; 12] = [
    WORLD,
    AVATAR,
    REMOTE,
    JOINED,
    LEFT,
    ENTERED,
    PRESENCE_LEFT,
    CORRECTED,
    OBJECT,
    OBJECT_CHANGED,
    OBJECT_GONE,
    OP_ANSWERED,
];
const TRANSFORM: &str = "og.Transform";
const ORIGIN: &str = "og.WorldOrigin";

/// Reconnecting: the first wait, the longest, and when to give up (ms).
const BACKOFF_FIRST_MS: f64 = 250.0;
const BACKOFF_MAX_MS: f64 = 4000.0;
const RECONNECT_FOR_MS: f64 = 30_000.0;
/// Ops kept for a host that never takes them (a replay): the newest.
const KEEP_OPS: usize = 1024;
/// A remote avatar's states kept for interpolation, in server ticks.
const KEEP_SAMPLES: u32 = 40;
/// The playout clock snaps (rather than eases) when this far off, in server ticks.
const SNAP_TICKS: f64 = 10.0;
/// A simulating server's correction: the share of what is left that a
/// second eases in, and the distance past which it is applied at once, m.
const EASE_PER_SECOND: f64 = 10.0;
const EASE_BELOW_M: f64 = 5.0;

/// One remote avatar this client holds.
struct Remote {
    entity: Entity,
    player: String,
    name: String,
    kind: u32,
    since: u64,
    /// Its states by server tick, oldest first, and whether each jumped.
    samples: VecDeque<(u32, AvatarState, bool)>,
    /// The server tick of the newest jump drawn (og.RemoteAvatar.jumpedTick's).
    drawn_jump: Option<u32>,
}

/// Host input and engine-local session termination share the next-tick queue.
enum SessionInput {
    Host(SharedHostEvent),
    Left,
    GaveUp,
}

#[derive(Default)]
pub(crate) struct Session {
    /// What carries sessions here (the provider's name); empty: none said.
    host: String,
    state: SharedState,
    world: String,
    // The shape (og.shared.shape).
    avatar: String,
    avatar_bytes: usize,
    /// The game's object component (og.shared.shape's `object`).
    object: String,
    event: String,
    fingerprint: u64,
    /// Delivered events waiting for the next tick, and ops for the host.
    inbox: Vec<SessionInput>,
    outbox: VecDeque<SharedHostOp>,
    open: bool,
    transport: String,
    view: View,
    proposer: Proposer,
    session: Option<u64>,
    player: String,
    name: String,
    cell_size: f64,
    server_hz: u32,
    /// og.SharedWorld.sendRateHz as of this tick (hello carries it).
    send_hz: u32,
    /// Reconnecting: the tick to ask again at, the next wait, when it was lost.
    retry_at: Option<u64>,
    backoff_ms: f64,
    lost_at: Option<u64>,
    /// After a welcome: the avatars held before, by player, until the
    /// server enters them again (the same entity carries on) or a second
    /// of server ticks passes without (`resumed_until`): they have left.
    /// Not the first snapshot: over WebTransport it is a datagram and can
    /// overtake the enters on the stream.
    resumed: BTreeMap<String, Remote>,
    resumed_until: u32,
    /// The shared objects held, by key: their entity and version.
    objects: BTreeMap<String, (Entity, u32)>,
    /// After a welcome: the keys the server sent again; at `resumed_until`
    /// the held objects not among them have left.
    objects_fresh: Option<BTreeSet<String>>,
    /// og.shared.put and og.shared.remove's last op number.
    ops: u32,
    /// Asked for a connection and not answered yet.
    asking: bool,
    remotes: BTreeMap<u16, Remote>,
    /// The playout clock, in server ticks; the newest server tick received.
    clock: Option<f64>,
    newest: u32,
    others: u32,
    /// The local avatar when last proposed: the tick and where it was.
    last_sent: Option<(u64, [f64; 3])>,
    /// A snapshot arrived since the last proposal (see `propose`).
    snapshot_since: bool,
    /// og.shared.teleport's place, applied as the next tick starts.
    teleport: Option<[f64; 3]>,
    jump_next: bool,
    /// The sequence number of the proposal that carried the last teleport:
    /// a correction of one before it is of a place the avatar has left.
    jumped_at: Option<u32>,
    proposals: u64,
    corrections: u32,
    /// The server simulates this avatar (the welcome's authority).
    simulated: bool,
    /// A simulating server's correction still to ease in, metres.
    easing: [f64; 3],
    /// All the corrections applied so far, and what that was as each of
    /// the last proposals left (by its number): a correction answers a
    /// proposal, and what was applied since is not owed again.
    eased: [f64; 3],
    eased_at: VecDeque<(u32, [f64; 3])>,
    bytes_in: u64,
    bytes_out: u64,
    reason: String,
    /// Events delivered this tick: the sender's set id and the bytes.
    events: Vec<(u16, Vec<u8>)>,
}

/// og.shared on one engine.
pub(crate) type ModuleState = RefCell<Session>;

fn with<T>(engine: u32, f: impl FnOnce(&mut Session) -> T) -> T {
    match crate::engine::engine(engine) {
        Ok(eng) => f(&mut eng.modules.shared.borrow_mut()),
        Err(_) => f(&mut Session::default()),
    }
}

fn tick_of(engine: u32) -> u64 {
    if let Some(f) = running(engine) {
        // SAFETY: the frame is published while its system runs.
        return unsafe { f.ctx() }.time().tick;
    }
    crate::engine::engine(engine)
        .and_then(|e| e.world_ref().map(|w| w.time().tick))
        .unwrap_or(0)
}

impl Session {
    fn send(&mut self, bytes: Vec<u8>) {
        self.bytes_out += bytes.len() as u64;
        self.push(SharedHostOp::Send(SharedHostMessage { bytes }));
    }

    fn push(&mut self, op: SharedHostOp) {
        self.outbox.push_back(op);
        while self.outbox.len() > KEEP_OPS {
            self.outbox.pop_front();
        }
    }

    fn connect(&mut self, reconnect: bool) {
        self.asking = true;
        self.open = false;
        let world = self.world.clone();
        self.push(SharedHostOp::Connect(SharedHostConnect {
            world,
            reconnect,
        }));
    }

    fn ended(&self) -> bool {
        matches!(self.state, SharedState::Off | SharedState::Refused)
    }
}

// ── the host's side ──────────────────────────────────────────────────────

pub(crate) fn has_outbox(engine: u32) -> bool {
    with(engine, |s| !s.outbox.is_empty())
}

/// `og_shared_take`: the ops since the last call, oldest first.
pub fn og_shared_take(engine: u32) -> Vec<SharedHostOp> {
    with(engine, |s| std::mem::take(&mut s.outbox).into())
}

/// Converts a decoded `SharedHostEvent` into its credential-free journal `WireValue`
/// without decoding the input wire buffer a second time.
fn shared_event_journal_value(event: &SharedHostEvent) -> wire::WireValue {
    let mut map = std::collections::BTreeMap::new();
    map.insert(
        "type".to_string(),
        wire::WireValue::String(event.tag().to_string()),
    );
    match event {
        SharedHostEvent::Host(info) => {
            map.insert(
                "host".to_string(),
                wire::WireValue::String(info.host.clone()),
            );
        }
        SharedHostEvent::Open(open) => {
            // The token is the provider's credential: never kept in journals.
            map.insert(
                "transport".to_string(),
                wire::WireValue::String(open.transport.clone()),
            );
        }
        SharedHostEvent::Message(msg) => {
            map.insert("bytes".to_string(), wire::WireValue::U8(msg.bytes.clone()));
        }
        SharedHostEvent::Closed(closed) => {
            map.insert(
                "reason".to_string(),
                wire::WireValue::String(closed.reason.clone()),
            );
        }
        SharedHostEvent::Refused(refused) => {
            map.insert(
                "code".to_string(),
                wire::WireValue::String(refused.code.clone()),
            );
            map.insert(
                "message".to_string(),
                wire::WireValue::String(refused.message.clone()),
            );
        }
    }
    wire::WireValue::Object(map)
}

/// `og_shared_deliver`: one event from the host, applied as the next tick
/// starts and journaled now with the tick it was handed at.
pub fn og_shared_deliver(engine: u32, event: &[u8]) -> Result<(), String> {
    let decoded: SharedHostEvent = wire::decode(Some(event), "event")?;
    let kept = shared_event_journal_value(&decoded);
    crate::host::platform::journal_handed(engine, tick_of(engine), "shared", 0, &kept);
    with(engine, |s| s.inbox.push(SessionInput::Host(decoded)));
    Ok(())
}

// ── the game's calls ─────────────────────────────────────────────────────

fn engine_of(id: u32) -> Result<std::rc::Rc<Engine>, String> {
    engine(id)
}

fn token_name(component: &str) -> String {
    match serde_json::from_str::<Value>(component) {
        Ok(Value::String(s)) => s,
        Ok(Value::Object(o)) => o
            .get("name")
            .and_then(Value::as_str)
            .map_or_else(|| component.to_string(), str::to_string),
        _ => component.to_string(),
    }
}

/// A game's own component og.shared.shape may name, at most `max` bytes packed.
fn game_component(eng: &Engine, name: &str, what: &str, max: usize) -> Result<Layout, String> {
    let layout = eng
        .state
        .borrow()
        .layouts
        .get(name)
        .cloned()
        .filter(|l| l.kind == RecordKind::Component)
        .ok_or_else(|| {
            format!("og.shared.shape's {what}: '{name}' is not a registered component")
        })?;
    if name.starts_with("og.") {
        return Err(format!(
            "og.shared.shape's {what}: '{name}' is the engine's; name a component of the game's own (defineComponent)"
        ));
    }
    if layout.size() > max {
        return Err(format!(
            "og.shared.shape's {what}: '{name}' packs to {} bytes; at most {max}",
            layout.size()
        ));
    }
    Ok(layout)
}

/// The shape's fingerprint: its components' names, fields and types.
fn fingerprint(parts: &[&Layout]) -> u64 {
    let mut h = og_core::hash::StableHasher::new();
    for l in parts {
        h.write(l.schema.as_bytes());
        for f in l.fields.iter() {
            h.write(f.name.as_bytes());
            h.write(format!("{:?}", f.ty).as_bytes());
        }
        h.write(b";");
    }
    h.finish().max(1)
}

/// Registers og.shared's records (and so its system) on the engine's world.
fn ensure_records(eng: &Engine, world: &mut World) -> Result<(), String> {
    for r in RECORDS {
        crate::engine::lazy::ensure(eng, world, r)?;
    }
    Ok(())
}

/// og.WorldOrigin, when the world names it, is read for absolute places.
fn grant_origin(w: &mut World) -> Result<(), String> {
    if w.id_by_name(ORIGIN).is_ok() {
        w.grant(SYSTEM, &[ORIGIN])
            .map_err(|e| e.reason().to_string())?;
    }
    Ok(())
}

pub fn og_shared_shape(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let d: wire::SharedShapeDesc = wire::decode(desc, "desc")?;
    let eng = engine_of(world)?;
    if eng.stepping.get() {
        return Err(
            "og.shared.shape is called outside a system (setup or start), before og.shared.join"
                .to_string(),
        );
    }
    if !with(world, |s| s.ended()) {
        return Err("og.shared.shape: a session is on; set the shape before og.shared.join".into());
    }
    let name = |v: &Option<wire::ReflectedToken>, what: &str| -> Result<String, String> {
        match v {
            None => Ok(String::new()),
            Some(v) => {
                let n = v.name.clone();
                if n.is_empty() {
                    Err(format!(
                        "og.shared.shape's {what} is a component token, got {v:?}"
                    ))
                } else {
                    Ok(n)
                }
            }
        }
    };
    let (avatar, object, event) = (
        name(&d.avatar, "avatar")?,
        name(&d.object, "object")?,
        name(&d.event, "event")?,
    );
    let avatar_layout = if avatar.is_empty() {
        None
    } else {
        Some(game_component(&eng, &avatar, "avatar", MAX_FIELDS)?)
    };
    let object_layout = if object.is_empty() {
        None
    } else {
        Some(game_component(&eng, &object, "object", MAX_OBJECT)?)
    };
    let event_layout = if event.is_empty() {
        None
    } else {
        Some(game_component(&eng, &event, "event", MAX_EVENT)?)
    };
    let mut w = eng.world().map_err(|_| {
        "og.shared.shape is called outside a system (setup or start), before og.shared.join"
            .to_string()
    })?;
    ensure_records(&eng, &mut w)?;
    grant_origin(&mut w)?;
    for c in [&avatar, &object] {
        if !c.is_empty() {
            w.grant(SYSTEM, &[c.as_str()])
                .map_err(|e| e.reason().to_string())?;
        }
    }
    let parts: Vec<&Layout> = avatar_layout
        .iter()
        .chain(object_layout.iter())
        .chain(event_layout.iter())
        .collect();
    with(world, |s| {
        s.fingerprint = if parts.is_empty() {
            0
        } else {
            fingerprint(&parts)
        };
        s.avatar_bytes = avatar_layout.as_ref().map_or(0, Layout::size);
        s.avatar = avatar;
        s.object = object;
        s.event = event;
    });
    Ok(())
}

pub fn og_shared_join(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let d: wire::SharedJoinDesc = wire::decode(desc, "desc")?;
    let name = if d.world.is_empty() {
        "main".to_string()
    } else {
        d.world
    };
    if name.len() > 64
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!(
            "og.shared.join: '{name}' is not a world name: 1 to 64 of letters, digits, '.', '_' and '-'"
        ));
    }
    if crate::bind::net::session_running(world) {
        return Err("og.shared.join: lockstep runs on this world; a shared world is each client's own simulation".into());
    }
    let eng = engine_of(world)?;
    if !with(world, |s| s.ended()) {
        return Err("og.shared.join: a session is on already; og.shared.leave first".into());
    }
    match eng.world() {
        Ok(mut w) => {
            ensure_records(&eng, &mut w)?;
            grant_origin(&mut w)?;
        }
        Err(_) => {
            if !RECORDS
                .iter()
                .all(|r| eng.state.borrow().layouts.contains_key(*r))
            {
                return Err("og.shared.join: call it outside a system the first time (setup or start), so its records register".into());
            }
        }
    }
    with(world, |s| {
        s.world = name;
        s.state = SharedState::Connecting;
        s.reason.clear();
        s.proposer = Proposer::default();
        s.last_sent = None;
        s.lost_at = None;
        s.retry_at = None;
        s.backoff_ms = BACKOFF_FIRST_MS;
        s.session = None;
        s.bytes_in = 0;
        s.bytes_out = 0;
        s.proposals = 0;
        s.corrections = 0;
        s.connect(false);
    });
    Ok(())
}

pub fn og_shared_leave(world: u32) -> Result<(), String> {
    with(world, |s| {
        if s.ended() {
            return Err("og.shared.leave: no session".to_string());
        }
        if s.open {
            s.send(ClientMsg::Leave.to_bytes());
        }
        s.push(SharedHostOp::Close);
        s.open = false;
        s.asking = false;
        // The system says og.SharedLeft and despawns the others next tick.
        s.inbox.push(SessionInput::Left);
        Ok(())
    })
}

pub fn og_shared_teleport(world: u32, position: &[u8]) -> Result<(), String> {
    let p: glam::Vec3 = wire::decode(Some(position), "position")?;
    let at = p.to_array().map(f64::from);
    if !at.iter().all(|v| v.is_finite()) {
        return Err(format!(
            "og.shared.teleport: the position is not finite: {p:?}"
        ));
    }
    with(world, |s| s.teleport = Some(at));
    Ok(())
}

pub fn og_shared_send(world: u32, component: String, value: &[u8]) -> Result<(), String> {
    let eng = engine_of(world)?;
    let name = token_name(&component);
    let (event, joined) = with(world, |s| {
        (s.event.clone(), s.state == SharedState::Joined && s.open)
    });
    if event.is_empty() {
        return Err(
            "og.shared.send needs an event component: og.shared.shape(world, { event: MyEvent })"
                .into(),
        );
    }
    if name != event {
        return Err(format!(
            "og.shared.send takes '{event}', og.shared.shape's event; not '{name}'"
        ));
    }
    if !joined {
        return Err("og.shared.send: not joined (og.SharedJoined has not arrived)".into());
    }
    // The component layout remains an internal serde-based schema.
    let v = wire::decode::<wire::WireValue>(Some(value), "value")?.to_json();
    if v.get("from").is_some() {
        return Err("og.shared.send: `from` is the engine's (the sender)".into());
    }
    let Some(layout) = eng.state.borrow().layouts.get(&name).cloned() else {
        return Err(format!("'{name}' is not registered in this world"));
    };
    let bytes = layout.encode(None, Some(&v))?;
    with(world, |s| {
        s.send(
            ClientMsg::Event {
                channel: 0,
                data: bytes,
            }
            .to_bytes(),
        )
    });
    Ok(())
}

pub fn og_shared_events(world: u32, component: String) -> Result<Vec<wire::WireValue>, String> {
    let eng = engine_of(world)?;
    let name = token_name(&component);
    let (event, list, entities) = with(world, |s| {
        let entities: BTreeMap<u16, u64> = s
            .remotes
            .iter()
            .map(|(id, r)| (*id, r.entity.to_bits()))
            .collect();
        (s.event.clone(), s.events.clone(), entities)
    });
    if event.is_empty() {
        return Ok(Vec::new());
    }
    if name != event {
        return Err(format!(
            "og.shared.events reads '{event}', og.shared.shape's event; not '{name}'"
        ));
    }
    let Some(layout) = eng.state.borrow().layouts.get(&name).cloned() else {
        return Err(format!("'{name}' is not registered in this world"));
    };
    let has_from = layout.field("from").is_some();
    let mut out = Vec::new();
    for (from, data) in list {
        let mut base = data;
        base.resize(layout.size(), 0);
        let b = if has_from {
            let e = entities.get(&from).copied().unwrap_or(0);
            layout.encode(Some(&base), Some(&json!({ "from": e })))?
        } else {
            base
        };
        out.push(layout.decode(&b).into());
    }
    Ok(out)
}

/// A joined session's next op number, after the checks put and remove share.
fn op_ready(world: u32, key: &str, what: &str) -> Result<(), String> {
    if !og_shared::protocol::object_key(key) {
        return Err(format!(
            "og.shared.{what}: '{key}' is not a key: 1 to 64 of letters, digits, `.`, `_`, `-`, `:` and `/`"
        ));
    }
    if !with(world, |s| s.state == SharedState::Joined && s.open) {
        return Err(format!(
            "og.shared.{what}: not joined (og.SharedJoined has not arrived)"
        ));
    }
    Ok(())
}

fn send_op(world: u32, key: String, expect: Option<u32>, set: Option<(Place, Vec<u8>)>) -> u32 {
    with(world, |s| {
        s.ops += 1;
        let seq = s.ops;
        s.send(
            ClientMsg::Object(ObjectOp {
                seq,
                key,
                expect,
                set,
            })
            .to_bytes(),
        );
        seq
    })
}

pub fn og_shared_put(
    world: u32,
    key: String,
    component: String,
    value: &[u8],
    desc: Option<&[u8]>,
) -> Result<u32, String> {
    let eng = engine_of(world)?;
    let name = token_name(&component);
    let (object, cs) = with(world, |s| (s.object.clone(), s.cell_size));
    if object.is_empty() {
        return Err(
            "og.shared.put needs an object component: og.shared.shape(world, { object: MyObject })"
                .into(),
        );
    }
    if name != object {
        return Err(format!(
            "og.shared.put takes '{object}', og.shared.shape's object; not '{name}'"
        ));
    }
    op_ready(world, &key, "put")?;
    let d: wire::SharedPutDesc = wire::decode(desc, "desc")?;
    let at = d.position.to_array().map(f64::from);
    let yaw = d.yaw;
    if !at.iter().all(|v| v.is_finite()) || !yaw.is_finite() {
        return Err(format!("og.shared.put: the place is not finite: {d:?}"));
    }
    let expect = d.expect;
    // Only the native component-layout boundary uses serde values.
    let v = wire::decode::<wire::WireValue>(Some(value), "value")?.to_json();
    let Some(layout) = eng.state.borrow().layouts.get(&name).cloned() else {
        return Err(format!("'{name}' is not registered in this world"));
    };
    let bytes = layout.encode(None, Some(&v))?;
    let place = Place::from_world(cs, at, yaw);
    Ok(send_op(world, key, expect, Some((place, bytes))))
}

pub fn og_shared_remove(world: u32, key: String, expect: &[u8]) -> Result<u32, String> {
    op_ready(world, &key, "remove")?;
    let expect = match wire::decode::<wire::WireValue>(Some(expect), "expect")?.to_json() {
        Value::Null => None,
        v => Some(
            v.as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| format!("og.shared.remove: expect is a version, got {v}"))?,
        ),
    };
    Ok(send_op(world, key, expect, None))
}

pub fn og_shared_object(world: u32, entity: f64) -> Option<SharedObjectInfo> {
    let bits = entity as u64;
    with(world, |s| {
        s.objects
            .iter()
            .find(|(_, (e, _))| e.to_bits() == bits)
            .map(|(k, (_, v))| SharedObjectInfo {
                key: k.clone(),
                version: *v,
            })
    })
}

pub fn og_shared_remote(world: u32, entity: f64) -> Option<SharedRemote> {
    let bits = entity as u64;
    with(world, |s| {
        s.remotes
            .values()
            .find(|r| r.entity.to_bits() == bits)
            .map(|r| SharedRemote {
                player: r.player.clone(),
                name: r.name.clone(),
                kind: r.kind,
                since_tick: r.since as f64,
            })
    })
}

pub fn og_shared_status(world: u32) -> SharedStatus {
    with(world, |s| SharedStatus {
        state: s.state.as_str().to_string(),
        host: if s.host.is_empty() {
            "none".into()
        } else {
            s.host.clone()
        },
        transport: if s.open {
            s.transport.clone()
        } else {
            String::new()
        },
        world: s.world.clone(),
        player: s.player.clone(),
        name: s.name.clone(),
        in_sight: s.remotes.len() as u32,
        others: s.others,
        server_tick: f64::from(s.newest),
        server_hz: s.server_hz,
        authority: match (s.session, s.simulated) {
            (None, _) => String::new(),
            (Some(_), false) => "validate".into(),
            (Some(_), true) => "simulate".into(),
        },
        proposals: s.proposals as f64,
        corrections: s.corrections,
        bytes_in: s.bytes_in as f64,
        bytes_out: s.bytes_out as f64,
        reason: s.reason.clone(),
    })
}

// ── the system ───────────────────────────────────────────────────────────
