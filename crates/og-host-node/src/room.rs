//! Rooms on the native host: `og run --room ws://127.0.0.1:P/<room>`
//! connects an engine to `og relay` (og-net's client on a thread of its
//! own). Between frames the run pumps the link: the engine's room ops go to
//! the relay, the relay's events to the engine (og_room_deliver), in order.

// napi exports, called from JS only (as render.rs): unused in the lib test build.
#![cfg_attr(test, allow(dead_code))]

use crate::wire::EnvScope;
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use og_api::wire::{
    self, RoomHostError, RoomHostEvent, RoomHostInfo, RoomHostJoined, RoomHostLeft,
    RoomHostMessage, RoomHostOp, RoomHostPeer, RoomHostPeerJoined, RoomHostPeerLeft, ToJson,
};
use og_net::client::RelayClient;
use og_net::protocol::{self, Event, Payload};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static LINKS: RefCell<BTreeMap<u32, RelayClient>> = const { RefCell::new(BTreeMap::new()) };
}

/// Connect an engine's rooms to a relay (`ws://host:port/<room>` joins that
/// room at once; `wss://` reaches one behind TLS). A Result.
#[napi(js_name = "og_node_room_connect")]
pub fn og_node_room_connect(env: Env, engine: u32, url: String) -> Buffer {
    let _env = EnvScope::enter(&env);
    let result = RelayClient::connect(&url).and_then(|client| {
        og_runtime::og_room_set_host(
            engine,
            &wire::encode_value(&RoomHostInfo {
                host: "relay".into(),
                join: String::new(),
            }),
        )?;
        LINKS.with(|l| l.borrow_mut().insert(engine, client));
        Ok(())
    });
    wire::encode_result(result).into()
}

/// External relay JSON is constructed only at the network client's edge.
fn relay_op(op: RoomHostOp) -> Value {
    match op {
        RoomHostOp::Create(o) => protocol::create(&o.name, o.capacity),
        RoomHostOp::Join(o) => protocol::join(&o.room, &o.name),
        RoomHostOp::Quick(o) => protocol::quick(&o.mode, o.players, o.timeout_ms, &o.name),
        RoomHostOp::Leave => protocol::leave(),
        RoomHostOp::Send(o) => {
            let payload = o
                .bytes
                .map_or_else(|| Payload::Json(o.data.to_json()), Payload::Bytes);
            let mut op = protocol::send(o.to, o.channel.as_deref(), &payload);
            if o.unreliable {
                op["unreliable"] = json!(true);
            }
            op
        }
    }
}

fn relay_event(event: Value) -> Result<RoomHostEvent, String> {
    Ok(match Event::parse(&event)? {
        Event::Joined { room, peer, peers } => RoomHostEvent::Joined(RoomHostJoined {
            room,
            peer,
            peers: peers
                .into_iter()
                .map(|(peer, name)| RoomHostPeer { peer, name })
                .collect(),
        }),
        Event::PeerJoined { peer, name, was } => {
            RoomHostEvent::PeerJoined(RoomHostPeerJoined { peer, name, was })
        }
        Event::PeerLeft { peer } => RoomHostEvent::PeerLeft(RoomHostPeerLeft { peer }),
        Event::Message {
            from,
            channel,
            payload,
        } => {
            let (data, bytes) = match payload {
                Payload::Json(data) => (data, None),
                Payload::Bytes(bytes) => (Value::Null, Some(bytes)),
            };
            RoomHostEvent::Message(RoomHostMessage {
                from,
                channel,
                data: data.into(),
                bytes,
            })
        }
        Event::Left { reason } => RoomHostEvent::Left(RoomHostLeft { reason }),
        Event::Error { op, code, message } => {
            RoomHostEvent::Error(RoomHostError { op, code, message })
        }
    })
}

fn carry(engine: u32, client: &RelayClient) {
    for op in og_runtime::og_room_take(engine) {
        client.send(&relay_op(op));
    }
}

fn pump_room(engine: u32) -> u32 {
    LINKS.with(|l| {
        let links = l.borrow();
        let Some(client) = links.get(&engine) else {
            return 0;
        };
        carry(engine, client);
        let mut n = 0;
        for event in client.poll() {
            if let Ok(event) = relay_event(event)
                && og_runtime::og_room_deliver(engine, &wire::encode_value(&event)).is_ok()
            {
                n += 1;
            }
        }
        // What the events made lockstep send goes now, not a frame later.
        carry(engine, client);
        n
    })
}

/// Carry the engine's room ops to the relay and the relay's events to the
/// engine. Returns the events delivered (0 without a link).
#[napi(js_name = "og_node_room_pump")]
pub fn og_node_room_pump(env: Env, engine: u32) -> u32 {
    let _env = EnvScope::enter(&env);
    pump_room(engine)
}

/// Close an engine's relay link (its last ops are sent first).
#[napi(js_name = "og_node_room_close")]
pub fn og_node_room_close(env: Env, engine: u32) -> bool {
    let _env = EnvScope::enter(&env);
    pump_room(engine);
    LINKS.with(|l| l.borrow_mut().remove(&engine).is_some())
}

/// The engine is destroyed: its link closes with what it already sent.
pub(crate) fn forget_engine(engine: u32) {
    LINKS.with(|l| l.borrow_mut().remove(&engine));
}

thread_local! {
    static RELAYS: RefCell<Vec<og_net::relay::Relay>> = const { RefCell::new(Vec::new()) };
}

/// Start an `og relay` inside this process, on 127.0.0.1 (0 picks a free
/// port), for as long as the process lives: a playtest's room (PlaytestDesc.room)
/// runs its peers through one. A Result with the port.
#[napi(js_name = "og_node_relay_start")]
pub fn og_node_relay_start(port: u32) -> Buffer {
    let Ok(port) = u16::try_from(port) else {
        return wire::encode_result::<u32>(Err("the port is 0 (a free port) to 65535".into()))
            .into();
    };
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let result = match og_net::relay::Relay::bind(addr) {
        Ok(relay) => {
            let port = relay.port();
            RELAYS.with(|r| r.borrow_mut().push(relay));
            Ok(u32::from(port))
        }
        Err(e) => Err(format!("cannot listen on {addr}: {e}")),
    };
    wire::encode_result(result).into()
}
