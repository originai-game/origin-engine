//! A system's named queries (SystemDesc.queries) all reach its `q`.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;

const RUN: u32 = 1;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

#[derive(Default)]
struct Count(Cell<Option<u32>>);

impl Hooks for Count {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == 0 && call.id == RUN {
            self.0.set(Some(og_query_count(call.query)));
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

#[test]
fn a_system_q_holds_the_archetypes_of_every_named_query() {
    let seen = Rc::new(Count::default());
    set_hooks(seen.clone());
    og_host_begin_bundle();
    let fields = json!([{ "name": "n", "kind": "f64", "default": 0, "options": {} }]);
    og_reflect_define_component("SqInput".into(), &wire(fields.clone())).unwrap();
    og_reflect_define_component("SqRunner".into(), &wire(fields)).unwrap();
    let token = |name: &str| json!({ "kind": "component", "name": name });
    let desc = json!({
        "queries": {
            "inputs": { "all": [token("SqInput")] },
            "runners": { "all": [token("SqRunner")] },
        },
    });
    let sys = og_system_define_system("Both".into(), &wire(desc), RUN);
    let game = og_game_game(Some(&wire(json!({ "seed": 1, "systems": [sys] }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    for name in ["SqInput", "SqRunner"] {
        let e = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(engine, e, name.into(), Some(&wire(json!({})))).unwrap();
    }
    let adv = og_engine_advance(engine, 1);
    assert!(adv.ok, "advance failed: {adv:?}");
    assert_eq!(seen.0.get(), Some(2), "one entity from each named query");
}
