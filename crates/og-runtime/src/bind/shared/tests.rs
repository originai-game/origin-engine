//! og.shared against a server that simulates: every proposal carries the
//! input the avatar's own movement amounts to, a correction is eased in
//! without becoming input, and one too far off to ease is applied at once.

use super::*;
use crate::host::wire::{WireValue, encode_value};
use crate::{
    Dispatch, Fetch, Hooks, component_read_typed, og_engine_advance, og_engine_create,
    og_game_game, og_host_begin_bundle, og_world_insert, og_world_spawn, set_hooks,
};
use og_shared::protocol::{Propose, SECTION_INPUT, Welcome};
use std::rc::Rc;

struct NoHooks;
impl Hooks for NoHooks {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

fn tick(world: u32) {
    let answer = og_engine_advance(world, 1);
    assert!(answer.ok, "{answer:?}");
}

fn message(world: u32, m: ServerMsg) {
    og_shared_deliver(
        world,
        &wire(json!({ "type": "message", "bytes": m.to_bytes() })),
    )
    .unwrap();
}

/// What the engine sent since the last call: its hello, and its proposals
/// (`sent` holds each one's state, the next's base).
fn taken(world: u32, sent: &mut Vec<Propose>) -> Option<Hello> {
    let mut hello = None;
    for op in og_shared_take(world) {
        let SharedHostOp::Send(m) = op else { continue };
        let base = |seq: u32| sent.iter().find(|p| p.seq == seq).map(|p| p.state);
        match ClientMsg::decode(&m.bytes, base).unwrap() {
            ClientMsg::Hello(h) => hello = Some(h),
            ClientMsg::Propose(p) => sent.push(p),
            _ => {}
        }
    }
    hello
}

fn input(p: &Propose) -> Input {
    let (_, bytes) = (p.sections.iter())
        .find(|(tag, _)| *tag == SECTION_INPUT)
        .expect("an input section");
    Input::from_bytes(bytes).expect("16 bytes of input")
}

fn x_of(world: u32, e: u64) -> f64 {
    let t: record::Transform = component_read_typed(world, e as f64, "og.Transform").unwrap();
    f64::from(t.position.x)
}

fn put(world: u32, e: u64, x: f64) {
    og_world_insert(
        world,
        e as f64,
        "og.Transform".into(),
        Some(&wire(json!({ "position": { "x": x, "y": 0, "z": 0 } }))),
    )
    .unwrap();
}

#[test]
fn a_simulating_server_gets_input_and_its_corrections_are_eased_in() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let world = og_engine_create(game, &wire(json!({}))).unwrap();
    let e = og_world_spawn(world, Some(&wire(json!({ "name": "me" })))).unwrap();
    og_world_insert(
        world,
        e as f64,
        "og.SharedAvatar".into(),
        Some(&wire(json!({ "kind": 0, "buttons": 3 }))),
    )
    .unwrap();
    put(world, e, 0.0);
    og_shared_join(world, Some(&wire(json!({})))).unwrap();
    og_shared_deliver(world, &wire(json!({ "type": "host", "host": "static" }))).unwrap();
    og_shared_deliver(
        world,
        &wire(json!({ "type": "open", "transport": "ws", "token": "" })),
    )
    .unwrap();
    tick(world);
    let mut sent = Vec::new();
    // The client is built for either authority; the server says which.
    let hello = taken(world, &mut sent).expect("a hello");
    assert_eq!(hello.authority, Authority::Simulate);
    assert_eq!(og_shared_status(world).authority, "");
    let cs = 128.0;
    message(
        world,
        ServerMsg::Welcome(Welcome {
            session: 9,
            player: "p".into(),
            name: "p".into(),
            tick: 1,
            tick_hz: 20,
            cell_size: cs as f32,
            max_visible: 64,
            max_event: 1024,
            authority: Authority::Simulate,
            resumed: false,
        }),
    );
    tick(world);
    assert_eq!(og_shared_status(world).authority, "simulate");

    // It walks 6 m/s along x (0.1 m a tick at 60 Hz) for a second.
    let mut x = 0.0;
    for _ in 0..60 {
        x += 0.1;
        put(world, e, x);
        tick(world);
    }
    taken(world, &mut sent);
    assert!(sent.len() > 10, "{} proposals", sent.len());
    for p in &sent[2..] {
        let i = input(p);
        assert!((i.move_x - 6.0).abs() < 0.01 && i.move_z == 0.0, "{i:?}");
        assert_eq!(i.buttons, 3);
    }

    // The server has it 1 m short of where the last proposal said: it
    // gets there over the next ticks, a sixth of what is left each.
    let last = sent.last().unwrap().clone();
    let at = last.state.position(cs);
    let short = AvatarState::from_world(cs, [at[0] - 1.0, at[1], at[2]], [0.0; 3], 0.0);
    let before = x_of(world, e);
    message(
        world,
        ServerMsg::Correct {
            seq: last.seq,
            state: short,
        },
    );
    tick(world);
    let first = before - x_of(world, e);
    assert!((first - 1.0 / 6.0).abs() < 0.005, "{first}");
    for _ in 0..90 {
        tick(world);
    }
    let eased = before - x_of(world, e);
    assert!((eased - 1.0).abs() < 0.005, "{eased}");
    assert_eq!(og_shared_status(world).corrections, 1);
    // Standing still while eased, it asked for no movement.
    let from = sent.len();
    taken(world, &mut sent);
    assert!(sent.len() > from + 10);
    for p in &sent[from + 1..] {
        assert!(input(p).move_x.abs() < 0.01, "{:?}", input(p));
    }

    // 50 m off is no prediction to ease: it is put there at once.
    let last = sent.last().unwrap().clone();
    let at = last.state.position(cs);
    let far = AvatarState::from_world(cs, [at[0] + 50.0, at[1], at[2]], [0.0; 3], 0.0);
    let before = x_of(world, e);
    message(
        world,
        ServerMsg::Correct {
            seq: last.seq,
            state: far,
        },
    );
    tick(world);
    assert!((x_of(world, e) - before - 50.0).abs() < 0.005);

    // It teleports. A correction of a proposal from before the jump, still
    // on its way, is of a place it has left: it stays where it jumped to.
    for _ in 0..10 {
        tick(world);
    }
    taken(world, &mut sent);
    let old = sent.last().unwrap().clone();
    let at = old.state.position(cs);
    let stale = AvatarState::from_world(cs, [at[0] - 1.0, at[1], at[2]], [0.0; 3], 0.0);
    og_shared_teleport(world, &wire(json!({ "x": 500, "y": 0, "z": 0 }))).unwrap();
    for when in ["before the jump is proposed", "after it"] {
        message(
            world,
            ServerMsg::Correct {
                seq: old.seq,
                state: stale,
            },
        );
        for _ in 0..10 {
            tick(world);
        }
        assert!((x_of(world, e) - 500.0).abs() < 0.005, "{when}");
    }
    assert_eq!(og_shared_status(world).corrections, 2);

    // It leaves while a correction is still easing in: the avatar is the
    // game's own again, and no server decides for it.
    taken(world, &mut sent);
    let last = sent.last().unwrap().clone();
    let at = last.state.position(cs);
    let short = AvatarState::from_world(cs, [at[0] - 1.0, at[1], at[2]], [0.0; 3], 0.0);
    message(
        world,
        ServerMsg::Correct {
            seq: last.seq,
            state: short,
        },
    );
    tick(world);
    og_shared_leave(world).unwrap();
    tick(world);
    let left = x_of(world, e);
    assert!(left < 500.0 - 0.1, "{left}");
    for _ in 0..30 {
        tick(world);
    }
    assert_eq!(x_of(world, e), left);
    assert_eq!(og_shared_status(world).authority, "");
}
