//! A host's loading screen lifts on the whole opening scene, and always
//! lifts (`og_present_opening`): a model that comes late keeps it up for as
//! long as that takes, one that fails does not, and neither does what the
//! opening does not show. The clock stands meanwhile.
use og_render::{RenderScene, RgbaImage};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Pack {
    Late,
    Here,
    Broken,
}

/// Files read at once, but for the packs named: each as it is set.
#[derive(Clone, Default)]
struct Files(Rc<RefCell<HashMap<&'static str, Pack>>>);
impl Hooks for Files {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        let packs = self.0.borrow();
        let pack = packs.iter().find(|(name, _)| path.contains(**name));
        match pack.map(|(_, p)| *p) {
            Some(Pack::Late) => Fetch::Pending,
            Some(Pack::Broken) => Fetch::Failed(format!("{path}: lost on the way")),
            _ => std::fs::read(path).map_or_else(|e| Fetch::Failed(e.to_string()), Fetch::Ready),
        }
    }
}

/// How many parts the last frame drew whole.
struct Drawn(Rc<Cell<usize>>);
impl RenderBackend for Drawn {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let whole = scene
            .objects
            .instances
            .iter()
            .filter(|i| i.fx.reveal == 1.0);
        self.0.set(whole.count());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn the_loading_screen_waits_for_the_opening_and_for_nothing_else() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("opening-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    for name in ["house", "broken", "faraway"] {
        crate::mip_tail::write_model(&root, name, 1, "");
    }
    std::fs::write(
        root.join("content/yard.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{housepack:{assets:[ref('base/house')]},brokenpack:{assets:[ref('base/broken')]},farawaypack:{assets:[ref('base/faraway')]}}});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    let files = Files::default();
    let set = |name, pack| files.0.borrow_mut().insert(name, pack);
    for name in ["housepack", "brokenpack", "farawaypack"] {
        set(name, Pack::Late);
    }
    set_hooks(Rc::new(files.clone()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(Cell::new(0));
    set_render_backend(engine, Some(Box::new(Drawn(drawn.clone())))).unwrap();
    for name in ["house", "broken"] {
        let model = og_load_gltf(engine, format!("base/{name}"), None).unwrap() as f64;
        og_world_instantiate(engine, model, None).unwrap();
    }
    for group in ["housepack", "brokenpack", "farawaypack"] {
        og_stream_request(engine, group.into()).unwrap();
    }

    // A screen's frames, until it may lift.
    let frames = |most: u32| {
        let mut last = og_present_opening(engine);
        for _ in 0..most {
            let answer = og_engine_frame(engine, 0.0);
            assert!(answer.ok, "{answer:?}");
            let now = og_present_opening(engine);
            assert!(now.made >= last.made, "what is ready went back");
            last = now;
            if last.whole {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        last
    };
    assert!(frames(5).tick, "the first tick has not run");
    assert!(og_engine_advance(engine, 1).ok);
    let waits = frames(200);
    assert!(!waits.whole && !waits.tick && waits.left > 0, "{waits:?}");
    assert_eq!(drawn.get(), 0);

    set("brokenpack", Pack::Broken);
    assert!(!frames(200).whole, "the house is still to come");
    set("housepack", Pack::Here);
    // The third pack never comes, and no model the world shows is in it.
    assert!(frames(2000).whole, "{:?}", og_present_opening(engine));
    assert_eq!(drawn.get(), 1, "the screen lifted without the house");
    let tick = og_engine_frame(engine, 0.0).tick;
    assert_eq!(tick, Some(1.0), "the clock went on");
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}
