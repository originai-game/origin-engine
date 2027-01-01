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
pub(crate) enum Pack {
    Late,
    Here,
    Broken,
}

/// Files read at once, but for the packs named: each as it is set.
#[derive(Clone, Default)]
pub(crate) struct Files(pub(crate) Rc<RefCell<HashMap<&'static str, Pack>>>);
impl Hooks for Files {
    fn now_ms(&self) -> f64 {
        let epoch = std::time::SystemTime::UNIX_EPOCH;
        epoch.elapsed().unwrap().as_secs_f64() * 1000.0
    }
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

/// A model of no streaming group is hidden while its textures decode, and only
/// they say that it is still to come.
#[test]
fn the_loading_screen_waits_for_the_textures_of_a_hidden_model() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("opening-textures-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    // Enough of them to decode for longer than the screen's last frames take.
    crate::mip_tail::write_model(&root, "hall", 24, "");
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    set_hooks(Rc::new(Files::default()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(Cell::new(0));
    set_render_backend(engine, Some(Box::new(Drawn(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/hall".into(), None).unwrap() as f64;
    og_world_instantiate(engine, model, None).unwrap();
    assert!(og_engine_advance(engine, 1).ok);
    let mut hidden = false;
    let lifted = (0..4000).any(|_| {
        assert!(og_engine_frame(engine, 0.0).ok);
        hidden |= drawn.get() == 0;
        std::thread::sleep(std::time::Duration::from_millis(1));
        og_present_opening(engine).whole
    });
    assert!(lifted, "{:?}", og_present_opening(engine));
    assert!(hidden, "no frame was drawn before the textures came");
    assert_eq!(drawn.get(), 24, "the screen lifted without the hall");
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// The first tick answers all the ground it asks for, whatever the budget and
/// the delay, and is the only one behind the screen. A run without a screen
/// is the same world at every tick after it.
#[test]
fn the_opening_has_its_streamed_ground_after_one_tick() {
    set_hooks(Rc::new(Files::default()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let run = |delay: u32, budget: u32, screen: bool| {
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode(json!({"seed": 5}))));
        let engine = og_engine_create(game, &encode(json!({}))).unwrap();
        let drawn = Rc::new(Cell::new(0));
        set_render_backend(engine, Some(Box::new(Drawn(drawn)))).unwrap();
        let stream = og_terrain_stream(engine, Some(&encode(json!({
            "terrain": {"columns": 17, "rows": 17, "size": {"x": 64, "y": 48},
                "noise": {"minHeight": -5, "maxHeight": 8},
                "detail": {"tilesX": 4, "tilesZ": 3, "firstX": -1, "firstZ": -1, "samples": 33}},
            "halo": 3, "radius": 1, "delayTicks": delay,
        }))))
        .unwrap();
        // The game's own system, as it runs in the tick at `x`.
        let mut mounted: Vec<Value> = Vec::new();
        let mut ask = |x: i32| {
            let centre = encode(json!([{"x": x, "z": 0}]));
            let resident = encode(json!(mounted));
            let got = og_terrain_stream_tiles(engine, stream as f64, &resident, &centre, budget);
            let got = got.unwrap();
            for t in &got.loaded {
                mounted.push(json!({"x": t.x, "z": t.z}));
            }
            (got.loaded.len(), got.pending)
        };
        assert_eq!(ask(0), (9, 0), "delay {delay}, budget {budget}");
        assert!(og_engine_advance(engine, 1).ok);
        if screen {
            let mut frames = 0;
            while !og_present_opening(engine).whole {
                assert_eq!(og_engine_frame(engine, 0.0).tick, Some(1.0));
                frames += 1;
                assert!(frames < 4000, "the screen never lifted");
            }
        }
        // A script's ticks wait for what is due; the display's take a late
        // tile at a later tick, which is the machine's load and no fault.
        set_frame_kind(engine, FrameKind::Scripted);
        // Later requests keep their delay and budget.
        assert_eq!(ask(1), (0, 3));
        let hashes: Vec<String> = (0..delay + 3)
            .map(|_| {
                assert!(og_engine_advance(engine, 1).ok);
                og_net_hash(engine)
            })
            .collect();
        assert_eq!(ask(1).0, budget.min(3) as usize);
        assert!(og_engine_destroy(engine));
        hashes
    };
    for (delay, budget) in [(4, 2), (30, 1), (200, 1)] {
        assert_eq!(run(delay, budget, true), run(delay, budget, false));
    }
}

/// A cell an anchor of the first tick wants is there when the screen lifts,
/// all of it, as the tick after would have brought it.
#[test]
fn the_opening_has_the_cells_the_first_tick_left_wanted() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("opening-cells-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/yard.ts"),
        "import {file} from '@origingame/engine/author';export default file.scene({entities:['a','b','c'].map(name=>({name,components:{'og.Transform':{position:[1,0,0]}}}))});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Files::default()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    // `early`: the anchor stands before the first tick, else its systems put it there.
    let run = |early: bool, screen: bool| {
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode(json!({"seed": 5}))));
        let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
        set_render_backend(engine, Some(Box::new(Drawn(Rc::default())))).unwrap();
        let scene = og_load_scene(engine, "base/yard".into()).unwrap();
        let spawn = |x: f64, component: &str, value: Value| {
            let at = json!({"position": {"x": x, "y": 0, "z": 0}});
            let e = og_world_spawn(engine, Some(&encode(at))).unwrap() as f64;
            og_world_insert(engine, e, component.into(), Some(&encode(value))).unwrap();
        };
        let cell = json!({"scene": scene, "load": 10.0, "budget": 1});
        spawn(0.0, "og.StreamCell", cell);
        // (Without any anchor the camera is one.)
        let at = if early { 0.0 } else { 1e3 };
        spawn(at, "og.StreamAnchor", json!({}));
        let here = || ["a", "b", "c"].map(|n| og_world_find(engine, n.into()).is_some());
        assert!(og_engine_advance(engine, 1).ok);
        assert_eq!(here(), [early; 3]);
        spawn(0.0, "og.StreamAnchor", json!({}));
        if screen {
            for _ in 0..100 {
                if og_present_opening(engine).whole {
                    break;
                }
                assert_eq!(og_engine_frame(engine, 0.0).tick, Some(1.0));
            }
            assert!(og_present_opening(engine).whole);
            assert_eq!(here(), [true; 3], "early {early}");
        }
        let hashes = [1, 1, 5].map(|n| {
            assert!(og_engine_advance(engine, n).ok);
            og_net_hash(engine)
        });
        assert_eq!(here(), [true; 3]);
        assert!(og_engine_destroy(engine));
        hashes
    };
    for early in [true, false] {
        assert_eq!(run(early, true), run(early, false));
    }
    std::fs::remove_dir_all(root).unwrap();
}
