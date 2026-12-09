//! og.scene.preload asked by a system.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

const ASK: u32 = 1;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

#[derive(Default)]
struct Ask {
    refused: RefCell<Option<String>>,
}

impl Hooks for Ask {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == og_api::host::DISPATCH_SYSTEM
            && call.id == ASK
            && call.tick == 1.0
            && let Err(e) = og_scene_preload(call.engine, "base/hall".into())
        {
            *self.refused.borrow_mut() = Some(e);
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
fn a_scene_a_system_preloads_is_prepared_with_what_it_spawns_with() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("preload-in-system-{}", std::process::id()));
    crate::init_project(&root);
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/hall.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.scene({entities:[{name:'bell',components:{'og.AudioSource':{sound:ref('base/chime'),playing:false}}}]});",
    );
    write(
        "content/chime.ts",
        "import {file} from '@origingame/engine/author';export default file.sound({rate:8000,channels:1,samples:[0,0.25,-0.5]});",
    );
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let hooks = Rc::new(Ask::default());
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let ask = og_system_define_system("Ask".into(), &wire(json!({})), ASK);
    let game = og_game_game(Some(&wire(json!({ "seed": 1, "systems": [ask] }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    let adv = og_engine_advance(engine, 3);
    assert!(adv.ok, "advance failed: {adv:?}");
    assert_eq!(*hooks.refused.borrow(), None);
    let progress = og_scene_progress(engine, "base/hall".into()).unwrap();
    assert!(progress.prepared, "{progress:?}");
    let _ = og_engine_destroy(engine);
}
