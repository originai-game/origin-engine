//! og.ui.scope stores across a world.restore that waits for the tick.
use og_api::wire::{UiPatch, UiPatchReply, UiStoreCheckpoint, UiStoreValue, WireValue};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

const WATCH: u32 = 1;
const BACK: u32 = 2;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

/// The game's side of a store exchange, as the TypeScript reactor does it.
fn exchange(engine: u32, checkpoint: Option<&str>) -> Option<String> {
    let checkpoint = checkpoint.map(|v| {
        og_runtime::wire::encode_value(&UiStoreCheckpoint {
            values: vec![UiStoreValue {
                scope: "saves".into(),
                id: "fresh".into(),
                value: WireValue::from(json!(v)),
            }],
        })
    });
    let patch = UiPatch {
        ops: Vec::new(),
        checkpoint,
        stores: true,
    };
    let reply = og_engine_ui_patch(engine, &og_runtime::wire::encode_value(&patch));
    let reply: UiPatchReply = og_runtime::wire::decode(Some(&reply), "reply").unwrap();
    assert!(reply.refusal.is_empty(), "{}", reply.refusal);
    let restored: UiStoreCheckpoint =
        og_runtime::wire::decode(Some(&reply.checkpoint?), "checkpoint").unwrap();
    restored
        .values
        .iter()
        .find(|v| v.scope == "saves" && v.id == "fresh")
        .and_then(|v| match &v.value {
            WireValue::String(s) => Some(s.clone()),
            _ => None,
        })
}

#[derive(Default)]
struct Game {
    store: RefCell<String>,
    save: RefCell<String>,
    seen: RefCell<Vec<(u64, String)>>,
}

impl Hooks for Game {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        match call.kind {
            og_api::host::DISPATCH_UI_CHECKPOINT_CAPTURE => {
                if let Some(v) = exchange(call.engine, None) {
                    *self.store.borrow_mut() = v;
                }
            }
            og_api::host::DISPATCH_COMMAND if call.id == BACK => {
                og_world_restore(call.engine, self.save.borrow().clone(), None)?;
            }
            og_api::host::DISPATCH_SYSTEM if call.id == WATCH => {
                let store = self.store.borrow().clone();
                self.seen.borrow_mut().push((call.tick as u64, store));
            }
            _ => {}
        }
        Ok(Value::Null)
    }
    // As every host does: the pump is a dispatch.
    fn pump_platform(&self, pump: &Dispatch) -> Result<(), String> {
        self.dispatch(pump).map(|_| ())
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

#[test]
fn a_system_in_the_tick_a_command_restore_lands_reads_the_restored_scope_store() {
    let game = Rc::new(Game::default());
    set_hooks(game.clone());
    og_host_begin_bundle();
    og_commands_register("back".into(), BACK, Some(&wire(json!({})))).unwrap();
    let access = wire(json!({ "reads": [], "writes": [] }));
    let watch = og_system_define_system("Watch".into(), &access, WATCH);
    let desc = og_game_game(Some(&wire(json!({ "seed": 1, "systems": [watch] }))));
    let e = og_engine_create(desc, &wire(json!({}))).unwrap();
    // The store holds "kept" when the snapshot is taken, "later" after.
    exchange(e, Some("kept"));
    *game.store.borrow_mut() = "kept".into();
    *game.save.borrow_mut() = og_world_snapshot(e, None).unwrap();
    exchange(e, Some("later"));
    *game.store.borrow_mut() = "later".into();
    assert!(og_engine_advance(e, 2).ok);
    call_rpc(
        e,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "commands", "params": { "script": "0:back" } })
            .to_string(),
    );
    assert!(og_engine_advance(e, 1).ok);
    // The one tick that advance ran: the command's restore landed as it
    // started.
    let seen = game.seen.borrow();
    let (_, store) = seen.last().expect("the system ran");
    assert_eq!(
        store, "kept",
        "the system read the store the restore replaced: {seen:?}"
    );
    let _ = og_engine_destroy(e);
}
