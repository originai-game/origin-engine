//! A game's streaming-group requests are the world's: a snapshot holds
//! them and a restore puts them back.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct Files;

impl Hooks for Files {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(e.to_string()),
        }
    }
}

/// A project whose scene declares two manual groups, `near` and `far`.
fn project(name: &str) -> PathBuf {
    let root =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    crate::init_project(&root);
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for sound in ["bell", "horn"] {
        write(
            &format!("content/{sound}.ts"),
            "import {file} from '@origingame/engine/author';export default file.sound({rate:8000,channels:1,samples:[0,0.25,-0.5]});",
        );
    }
    write(
        "content/yard.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{near:{assets:[ref('base/bell')]},far:{assets:[ref('base/horn')]}}});",
    );
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    root
}

fn start(root: &PathBuf) -> u32 {
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 4 }))));
    og_engine_create(game, &wire(json!({ "root": root }))).unwrap()
}

fn hash(engine: u32) -> String {
    let reply = call_rpc(
        engine,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "snapshot", "params": {} }).to_string(),
    );
    let parsed: Value = serde_json::from_str(&reply).unwrap();
    parsed["result"]["hash"].as_str().unwrap().to_owned()
}

/// `(requested, wanted, state)` of a group.
fn status(engine: u32, group: &str) -> (bool, bool, og_runtime::wire::StreamState) {
    let s = og_stream_status(engine, group.into()).unwrap();
    (s.requested, s.wanted, s.state)
}

#[test]
fn a_request_made_after_a_snapshot_is_gone_after_restoring_it() {
    use og_runtime::wire::StreamState::{Resident, Unloaded};
    let root = project("stream-request-restore");
    let e = start(&root);
    assert!(og_engine_advance(e, 1).ok);
    let save = og_world_snapshot(e, None).unwrap();
    og_stream_request(e, "near".into()).unwrap();
    assert!(og_engine_advance(e, 2).ok);
    assert_eq!(status(e, "near"), (true, true, Resident));
    og_world_restore(e, save, None).unwrap();
    assert!(!status(e, "near").0, "the snapshot did not ask for it");
    assert!(og_engine_advance(e, 2).ok);
    assert_eq!(status(e, "near"), (false, false, Unloaded));
    let _ = og_engine_destroy(e);
}

#[test]
fn a_restored_world_and_a_fresh_one_that_reached_it_ask_and_hash_alike() {
    let root = project("stream-request-fresh");
    // Asks for `near`, is saved, then lets it go for `far` and is restored.
    let restored = start(&root);
    assert!(og_engine_advance(restored, 1).ok);
    og_stream_request(restored, "near".into()).unwrap();
    assert!(og_engine_advance(restored, 1).ok);
    let save = og_world_snapshot(restored, None).unwrap();
    og_stream_release(restored, "near".into()).unwrap();
    og_stream_request(restored, "far".into()).unwrap();
    assert!(og_engine_advance(restored, 3).ok);
    og_world_restore(restored, save, None).unwrap();
    // Asks for `near` on the same tick and stops there.
    let fresh = start(&root);
    assert!(og_engine_advance(fresh, 1).ok);
    og_stream_request(fresh, "near".into()).unwrap();
    assert!(og_engine_advance(fresh, 1).ok);

    assert_eq!(hash(restored), hash(fresh));
    assert!(og_engine_advance(restored, 1).ok);
    assert!(og_engine_advance(fresh, 1).ok);
    for group in ["near", "far"] {
        let (r, f) = (status(restored, group), status(fresh, group));
        assert_eq!((r.0, r.1), (f.0, f.1), "{group}");
    }
    assert!(status(fresh, "near").0);
    assert!(!status(fresh, "far").0);
    assert_eq!(hash(restored), hash(fresh));
    let _ = og_engine_destroy(restored);
    let _ = og_engine_destroy(fresh);
}
