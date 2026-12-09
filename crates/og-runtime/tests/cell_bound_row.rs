//! A stream cell's entity whose record binds a game table's row spawns as
//! the cell loads, from the tick's start while the world is lent.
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

/// A game record `Relic`, its table, and a cache scene whose relic is an
/// og.ItemStack of the table's `ember` row.
fn project() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cell-bound-row-{}", std::process::id()));
    crate::init_project(&root);
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'cells',id:'cells',entry:'src/main.ts',schemas:['src/schema/relic.ts']});",
    );
    write(
        "src/schema/relic.ts",
        "import * as s from '@origingame/engine/schema';export const Relic=s.defineComponent('Relic',{maxStack:s.u32(1)});",
    );
    write(
        "content/relics.ts",
        "import {file} from '@origingame/engine/author';export default file.table({record:'Relic',rows:[{id:'ember',values:{maxStack:1}}]});",
    );
    write(
        "content/cache.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.scene({entities:[{name:'relic',components:{'og.Transform':{position:[0,0,0]},'og.ItemStack':{item:{table:ref('base/relics'),row:'ember'},count:1}}}]});",
    );
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    root
}

#[test]
fn a_cell_entity_binding_a_game_table_row_spawns_as_the_cell_loads() {
    let root = project();
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    og_reflect_define_component(
        "Relic".into(),
        &wire(json!([{ "name": "maxStack", "kind": "u32", "default": 1, "options": {} }])),
    )
    .unwrap();
    let game = og_game_game(Some(&wire(json!({ "seed": 2 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    og_table_load(engine, "base/relics".into(), "Relic".into()).unwrap();
    let scene = og_load_scene(engine, "base/cache".into()).unwrap();
    let cache = og_world_spawn(engine, Some(&wire(json!({ "name": "cache" })))).unwrap() as f64;
    og_world_insert(
        engine,
        cache,
        "og.StreamCell".into(),
        Some(&wire(
            json!({ "scene": scene, "load": 10.0, "unload": 20.0 }),
        )),
    )
    .unwrap();
    let anchor = og_world_spawn(engine, Some(&wire(json!({ "name": "explorer" })))).unwrap() as f64;
    og_world_insert(
        engine,
        anchor,
        "og.StreamAnchor".into(),
        Some(&wire(json!({}))),
    )
    .unwrap();
    for _ in 0..10 {
        assert!(og_engine_advance(engine, 1).ok);
    }
    let log: Vec<_> = og_engine_take_log(engine)
        .into_iter()
        .map(|l| l.text)
        .filter(|t| t.contains("borrowed") || t.contains("cache") || t.contains("Relic"))
        .collect();
    assert!(log.is_empty(), "{log:?}");
    assert!(
        og_world_find(engine, "relic".into()).is_some(),
        "the cell's relic spawned"
    );
    let _ = og_engine_destroy(engine);
    std::fs::remove_dir_all(root).unwrap();
}
