//! The changes and events a probe can ask for are recorded from its first
//! call on, with the world it called on as the first state to compare with.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct Quiet;

impl Hooks for Quiet {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
}

fn call(engine: u32, method: &str, params: Value) -> Value {
    let frame = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let mut reply: Value = serde_json::from_str(&call_rpc(engine, &frame.to_string())).unwrap();
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].take()
}

#[test]
fn a_probe_that_called_once_is_told_what_changed_since() {
    set_hooks(Rc::new(Quiet));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 4 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let gone = og_world_spawn(engine, None).unwrap();
    assert!(og_engine_advance(engine, 3).ok);

    let tick = call(engine, "state", json!({}))["tick"].as_u64().unwrap();
    let named = |bits: u64| format!("#{}.{}", bits as u32, bits >> 32);
    og_world_despawn(engine, gone as f64).unwrap();
    let came = og_world_spawn(engine, None).unwrap();
    assert!(og_engine_advance(engine, 2).ok);

    let diff = call(engine, "diff", json!({ "sinceTick": tick }));
    assert_eq!(diff["fromTick"], json!(tick), "{diff}");
    assert_eq!(diff["spawned"], json!([named(came)]), "{diff}");
    assert_eq!(diff["despawned"], json!([named(gone)]), "{diff}");
    let _ = og_engine_destroy(engine);
}
