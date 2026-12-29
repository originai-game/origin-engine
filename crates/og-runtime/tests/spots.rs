//! A town's spots are a table of the engine's own record, read with no
//! scene loaded.
use og_runtime::wire::{ToJson, WireValue};
use og_runtime::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::rc::Rc;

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

#[test]
fn a_table_of_spots_loads_without_its_scene() {
    let wire = |v: Value| og_runtime::wire::encode_value(&WireValue::from(v));
    let root =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("spots-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/spots.ts"),
        "import {file} from '@origingame/engine/author';export default file.table({record:'og.Spot',rows:[{id:'smithy/anvil',values:{kind:'work',role:'smith',position:[3,0.5,-7],yaw:1.5,size:[4,3,2],door:'base/town/building-12/door-0',link:4,sheltered:true}}]});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 2 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    let info = og_table_load(engine, "base/spots".into(), "og.Spot".into()).unwrap();
    assert_eq!(info.rows, ["smithy/anvil"]);
    let row = og_table_row(engine, "base/spots".into(), "smithy/anvil".into()).unwrap();
    let spot = og_table_get(engine, row, "og.Spot".into())
        .unwrap()
        .to_json();
    assert_eq!(spot["kind"], "work");
    assert_eq!(spot["role"], "smith");
    assert_eq!(spot["position"], json!({ "x": 3, "y": 0.5, "z": -7 }));
    assert_eq!(spot["size"], json!({ "x": 4, "y": 3, "z": 2 }));
    assert_eq!(spot["door"], "base/town/building-12/door-0");
    assert_eq!(spot["link"].as_f64(), Some(4.0));
    assert_eq!(spot["capacity"].as_f64(), Some(1.0), "its default");
    let _ = og_engine_destroy(engine);
    std::fs::remove_dir_all(root).unwrap();
}
