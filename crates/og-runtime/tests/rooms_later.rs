//! A game that asks for a room in its first tick, before the page knows what
//! carries its rooms (CreateOptions.roomsLater): the request waits for
//! og_room_set_host, and og.RoomJoined always answers it.

use og_runtime::wire::{RoomHostOp, WireValue};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

/// Asks for a match in the first tick, and keeps each og.RoomJoined's
/// `reason` (the room's id when it is ok).
#[derive(Default)]
struct Game {
    asked: RefCell<Option<Result<(), String>>>,
    joined: RefCell<Vec<String>>,
}

impl Hooks for Game {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != og_api::host::DISPATCH_SYSTEM {
            return Ok(Value::Null);
        }
        self.asked
            .borrow_mut()
            .get_or_insert_with(|| quick(call.engine));
        for e in og_world_events(call.engine, "og.RoomJoined".into()) {
            let WireValue::Object(e) = e else {
                panic!("expected RoomJoined fields");
            };
            let field = if e["ok"] == WireValue::Bool(true) {
                "room"
            } else {
                "reason"
            };
            let WireValue::String(text) = &e[field] else {
                panic!("{field} is text");
            };
            self.joined.borrow_mut().push(text.to_string());
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        std::fs::read(path).map_or_else(|e| Fetch::Failed(format!("{path}: {e}")), Fetch::Ready)
    }
}

fn quick(engine: u32) -> Result<(), String> {
    og_platform_quick_play(engine, Some(&wire(json!({ "mode": "duel", "players": 2 }))))
}

/// An engine after its first tick, in which the game asked for a match.
fn started(later: bool) -> (Rc<Game>, u32) {
    let hooks = Rc::new(Game::default());
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let desc = json!({ "reads": [{ "kind": "event", "name": "og.RoomJoined" }], "writes": [] });
    let ask = og_system_define_system("Ask".into(), &wire(desc), 1);
    let game = og_game_game(Some(&wire(json!({ "systems": [ask] }))));
    let options = if later {
        json!({ "roomsLater": true })
    } else {
        json!({})
    };
    let engine = og_engine_create(game, &wire(options)).unwrap();
    tick(engine);
    (hooks, engine)
}

fn tick(engine: u32) {
    let answer = og_engine_advance(engine, 1);
    assert!(answer.ok, "{answer:?}");
}

/// The engine sends an answer in one tick; the game's system reads it in the next.
fn hear(engine: u32) {
    tick(engine);
    tick(engine);
}

fn host(engine: u32, host: &str, join: &str) {
    og_room_set_host(engine, &wire(json!({ "host": host, "join": join }))).unwrap();
}

fn ops(engine: u32) -> Vec<String> {
    let name = |op| match op {
        RoomHostOp::Quick(q) => format!("quick {}", q.mode),
        RoomHostOp::Join(j) => format!("join {}", j.room),
        RoomHostOp::Leave => "leave".into(),
        _ => "other".into(),
    };
    og_room_take(engine).into_iter().map(name).collect()
}

fn state(engine: u32) -> String {
    og_platform_room_info(engine).state
}

#[test]
fn a_room_asked_for_in_the_first_tick_waits_for_the_host_and_goes_once() {
    let (game, engine) = started(true);
    assert_eq!(*game.asked.borrow(), Some(Ok(())));
    assert_eq!(state(engine), "joining");
    assert!(quick(engine).unwrap_err().contains("joined already"));
    assert!(ops(engine).is_empty(), "no host to take it yet");
    host(engine, "player", "");
    assert_eq!(ops(engine), ["quick duel"]);
    host(engine, "player", "");
    assert!(ops(engine).is_empty(), "a second hello asks nothing again");
    let peers = json!([{ "peer": 0, "name": "" }]);
    let joined = json!({ "type": "joined", "room": "r1", "peer": 0, "peers": peers });
    og_room_deliver(engine, &wire(joined)).unwrap();
    hear(engine);
    assert_eq!(*game.joined.borrow(), ["r1"]);
}

#[test]
fn a_page_without_rooms_answers_the_waiting_request() {
    let (game, engine) = started(true);
    host(engine, "none", "");
    assert_eq!(state(engine), "none");
    assert!(ops(engine).is_empty());
    hear(engine);
    assert_eq!(
        *game.joined.borrow(),
        ["unavailable: this page carries no rooms"]
    );
    // From here on it refuses at once.
    assert!(quick(engine).unwrap_err().contains("no rooms here"));
}

#[test]
fn a_play_link_takes_the_place_of_the_waiting_request() {
    let (game, engine) = started(true);
    host(engine, "player", "friends");
    assert_eq!(ops(engine), ["join friends"]);
    assert_eq!(state(engine), "joining");
    hear(engine);
    assert!(game.joined.borrow().is_empty(), "{:?}", game.joined);

    // No Player at first: one answer, then the link's room once a host carries rooms.
    let (game, engine) = started(true);
    host(engine, "none", "friends");
    hear(engine);
    assert_eq!(game.joined.borrow().len(), 1, "{:?}", game.joined);
    assert!(game.joined.borrow()[0].contains("'friends'"));
    host(engine, "player", "friends");
    assert_eq!(ops(engine), ["join friends"]);
}

#[test]
fn leaving_ends_the_waiting_request() {
    let (game, engine) = started(true);
    og_platform_room_leave(engine).unwrap();
    assert_eq!(state(engine), "none");
    hear(engine);
    assert_eq!(
        *game.joined.borrow(),
        ["cancelled: roomLeave while joining"]
    );
    host(engine, "player", "");
    assert!(ops(engine).is_empty(), "nothing is left to ask");
    quick(engine).unwrap();
    assert_eq!(ops(engine), ["quick duel"]);
}

#[test]
fn a_host_that_promised_nothing_refuses_at_once() {
    let (game, engine) = started(false);
    let asked = game.asked.take().unwrap().unwrap_err();
    assert!(asked.contains("no rooms here"), "{asked}");
    assert_eq!(state(engine), "none");
}
