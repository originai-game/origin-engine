//! Engine calls a system, a deferred command or a probe callback reaches
//! while the tick holds the world.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const PLACE: u32 = 1;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct Place {
    asset: Cell<u64>,
    root: Cell<u64>,
    refused: RefCell<Option<String>>,
}

impl Hooks for Place {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != 0 || call.id != PLACE || call.tick != 1.0 {
            return Ok(Value::Null);
        }
        let desc = wire(json!({ "name": "plank", "position": { "x": 0, "y": 1, "z": 0 } }));
        match og_world_instantiate(call.engine, self.asset.get() as f64, Some(&desc)) {
            Ok(root) => self.root.set(root),
            Err(e) => *self.refused.borrow_mut() = Some(e),
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(e.to_string()),
        }
    }
}

#[test]
fn world_instantiate_inside_a_system_puts_the_model_on_its_root_as_the_system_returns() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("instantiate-in-system-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/plank.ts"),
        r#"import {file} from '@origingame/engine/author';
export default file.model({kind:'geometry',desc:{conform:'off',items:[
 {name:'plank',input:{kind:'part',desc:{geometry:{kind:'boxGeometry',desc:{width:2,height:0.2,depth:0.5}}}}}
]}});"#,
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let hooks = Rc::new(Place {
        asset: Cell::new(0),
        root: Cell::new(0),
        refused: RefCell::new(None),
    });
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let token = |name: &str| json!({ "kind": "component", "name": name });
    let access = wire(json!({
        "writes": [token("og.Transform"), token("og.Model"), token("og.Parent")],
    }));
    let place = og_system_define_system("Place".into(), &access, PLACE);
    let game = og_game_game(Some(&wire(json!({ "seed": 1, "systems": [place] }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    hooks
        .asset
        .set(og_load_gltf(engine, "base/plank".into(), None).unwrap());

    let adv = og_engine_advance(engine, 3);
    assert!(adv.ok, "advance failed: {adv:?}");
    assert_eq!(*hooks.refused.borrow(), None);
    let placed = hooks.root.get();
    assert_ne!(placed, 0, "the system never ran at tick 1");
    assert!(
        og_world_alive(engine, placed as f64),
        "the root was despawned"
    );
    let model = og_world_get(engine, placed as f64, "og.Model".into());
    assert!(model.is_ok(), "the root has no og.Model: {model:?}");
    let warnings: Vec<String> = og_engine_take_log(engine)
        .into_iter()
        .filter(|l| l.warning)
        .map(|l| l.text)
        .collect();
    assert!(
        warnings.iter().all(|w| !w.contains("world.instantiate")),
        "{warnings:?}"
    );
}

const FACTS: u32 = 7;

#[derive(Default)]
struct Facts {
    graph: Cell<f64>,
    answer: RefCell<Option<Result<Option<String>, String>>>,
}

impl Hooks for Facts {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == og_api::host::DISPATCH_FACTS && call.id == FACTS {
            *self.answer.borrow_mut() = Some(og_anim_state_name(call.engine, self.graph.get()));
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

#[test]
fn og_anim_state_name_answers_inside_the_read_only_facts_callback() {
    let hooks = Rc::new(Facts::default());
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1, "facts": FACTS }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let e = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        e,
        "og.AnimationGraph".into(),
        Some(&wire(json!({}))),
    )
    .unwrap();
    hooks.graph.set(e);
    let state = og_engine_call(
        engine,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "state", "params": {} }).to_string(),
    );
    assert!(state.contains("\"result\""), "{state}");
    // No graph asset: no state name, and not a refusal.
    assert_eq!(*hooks.answer.borrow(), Some(Ok(None)));
}

#[derive(Default)]
struct MotionFacts {
    agent: Cell<f64>,
    answer: RefCell<Option<Result<u32, String>>>,
}

impl Hooks for MotionFacts {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == og_api::host::DISPATCH_FACTS && call.id == FACTS {
            let status = og_motion_status(call.engine, self.agent.get());
            *self.answer.borrow_mut() = Some(status.map(|s| s.queued));
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

#[test]
fn og_motion_status_answers_inside_the_read_only_facts_callback() {
    let hooks = Rc::new(MotionFacts::default());
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1, "facts": FACTS }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let e = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(engine, e, "og.MotionAgent".into(), Some(&wire(json!({})))).unwrap();
    hooks.agent.set(e);
    let state = og_engine_call(
        engine,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "state", "params": {} }).to_string(),
    );
    assert!(state.contains("\"result\""), "{state}");
    assert_eq!(*hooks.answer.borrow(), Some(Ok(0)));
}
