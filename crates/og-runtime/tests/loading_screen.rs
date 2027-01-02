//! The loading screen over a scene change (og.loading): how long loading took,
//! and what was pressed under the screen, is in no tick. It goes up for a scene
//! that comes late, stays down for one that is there, says what failed, and
//! comes off on the whole scene.
use crate::opening::{Files, Pack};
use og_render::{RenderScene, RgbaImage};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;

/// A window's backend: what it draws covers the game and can be covered. Its
/// GPU is free for one frame in `every`; the others draw nothing.
struct Display {
    every: u64,
    asked: u64,
    drawn: Rc<Cell<u64>>,
}
impl RenderBackend for Display {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn presents(&self) -> bool {
        true
    }
    fn history(&self) -> Option<(u64, u64)> {
        Some((self.drawn.get(), 0))
    }
    fn render(&mut self, _: &RenderScene) -> Result<(), String> {
        self.asked += 1;
        if self.asked.is_multiple_of(self.every) {
            self.drawn.set(self.drawn.get() + 1);
        }
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
    /// It always has a pipeline left that only play needs.
    fn warm(&mut self, _: &RenderScene, full: bool) -> bool {
        full
    }
}

fn encode(v: Value) -> Vec<u8> {
    wire::encode_value(&wire::WireValue::from(v))
}

/// The world's hash at each tick of a run that changes scene at tick 20.
/// `late`: frames until the next scene's files come; `every`: [`Display`]'s.
fn run(root: &std::path::Path, late: u32, pressed: bool, every: u64) -> (Vec<String>, u32) {
    let files = Files::default();
    let first = if late == 0 { Pack::Here } else { Pack::Late };
    files.0.borrow_mut().insert("hallpack", first);
    set_hooks(Rc::new(files.clone()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({
        "seed": 5, "scene": "yard", "scenes": {"yard": "base/yard", "hall": "base/hall"},
    }))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(Cell::new(0));
    let display = Display {
        every,
        asked: 0,
        drawn: drawn.clone(),
    };
    set_render_backend(engine, Some(Box::new(display))).unwrap();
    let key = |action: &str| {
        let event = json!({"kind": "key", "key": "KeyW", "action": action});
        og_runtime_probe_input(engine, &encode(event))
    };
    let (mut hashes, mut covered, mut waited) = (Vec::new(), 0, 0);
    let mut behind = 0;
    for _ in 0..4000 {
        let status = og_loading_status(engine);
        let changing = hashes.len() >= 20;
        if changing && status.covered {
            if covered == 0 {
                behind = drawn.get();
            }
            covered += 1;
            assert_eq!(status.to, "hall");
            if pressed {
                assert!(key("down") && key("up"));
            }
        }
        if changing {
            waited += 1;
        }
        if waited == late && late > 0 {
            files.0.borrow_mut().insert("hallpack", Pack::Here);
        }
        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
        // One tick a frame at most, so each is seen.
        if answer.ticks.unwrap() > 0 {
            // (The tick before placed the scene, under the screen.)
            if covered > 0 && hashes.len() == 21 {
                let drawn = drawn.get() - behind;
                assert!(drawn > 1, "lifted on a scene drawn {drawn} times, {every}");
            }
            hashes.push(og_net_hash(engine));
            if hashes.len() == 20 {
                og_scene_change(engine, "hall".into()).unwrap();
            }
        }
        if hashes.len() == 60 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let status = og_loading_status(engine);
    assert_eq!(hashes.len(), 60, "covered for ever: {status:?}");
    assert!(!og_loading_status(engine).covered);
    assert!(og_engine_destroy(engine));
    (hashes, covered)
}

#[test]
fn a_slow_scene_is_covered_and_changes_no_tick() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("loading-screen-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    crate::mip_tail::write_model(&root, "house", 1, "");
    for (file, body) in [
        ("yard", "entities:[{name:'gate'}]"),
        (
            "hall",
            "streams:{hallpack:{assets:[ref('base/house')]}},entities:[{name:'house',components:{'og.Transform':{},'og.Model':{asset:ref('base/house')}}}]",
        ),
    ] {
        std::fs::write(
            root.join(format!("content/{file}.ts")),
            format!("import {{file,ref}} from '@origingame/engine/author';export default file.scene({{{body}}});"),
        )
        .unwrap();
    }
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    let (fast, _) = run(&root, 0, false, 1);
    let (slow, covered) = run(&root, 200, false, 1);
    assert!(covered > 0, "a scene 200 frames late was not covered");
    assert_eq!(fast, slow, "how long loading took reached a tick");
    let (pressed, _) = run(&root, 200, true, 1);
    assert_eq!(
        slow, pressed,
        "a key pressed under the screen reached the game"
    );
    let (busy, _) = run(&root, 200, false, 600);
    assert_eq!(slow, busy, "how long a frame took reached a tick");
    std::fs::remove_dir_all(root).unwrap();
}

/// Asks for a level at some ticks, and hears at each next one whether the
/// screen covers it.
struct Asks(Files, std::cell::RefCell<Vec<bool>>);
const ASKED: [f64; 3] = [20.0, 41.0, 63.0];
impl Hooks for Asks {
    fn now_ms(&self) -> f64 {
        self.0.now_ms()
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        self.0.read_asset(path)
    }
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == og_api::host::DISPATCH_SYSTEM && ASKED.contains(&call.tick) {
            og_loading_cover(call.engine, Some(&encode(json!({"to": "cellar"}))))?;
        }
        if call.kind == og_api::host::DISPATCH_SYSTEM && ASKED.contains(&(call.tick - 1.0)) {
            let covered = og_loading_status(call.engine).covered;
            self.1.borrow_mut().push(covered);
        }
        Ok(Value::Null)
    }
}

/// A frame that catches up on several ticks stops at the one that asks.
#[test]
fn a_level_is_built_under_the_screen_at_any_frame_rate() {
    let hooks = Rc::new(Asks(Files::default(), Default::default()));
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let ask = og_system_define_system("Ask".into(), &encode(json!({})), 1);
    let game = og_game_game(Some(&encode(json!({"seed": 5, "systems": [ask]}))));
    let engine = og_engine_create(game, &encode(json!({}))).unwrap();
    let display = Display {
        every: 1,
        asked: 0,
        drawn: Rc::default(),
    };
    set_render_backend(engine, Some(Box::new(display))).unwrap();
    for _ in 0..4000 {
        let answer = og_engine_frame(engine, 4000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
        if answer.tick.unwrap() > 70.0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(*hooks.1.borrow(), [true; 3]);
    assert!(og_engine_destroy(engine));
}

/// A harness's page draws the world where its script left it: no tick is taken
/// for it, and nothing stands before it.
#[test]
fn a_harness_has_no_screen_and_keeps_its_clock() {
    set_hooks(Rc::new(Files::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    for harness in [true, false] {
        let engine = og_engine_create(game, &encode(json!({}))).unwrap();
        let display = Display {
            every: 1,
            asked: 0,
            drawn: Rc::default(),
        };
        set_render_backend(engine, Some(Box::new(display))).unwrap();
        if harness {
            set_loading_gate(engine, None);
        }
        for _ in 0..3 {
            let answer = og_engine_frame(engine, 0.0);
            assert_eq!(answer.loading, Some(!harness), "{answer:?}");
            assert_eq!(answer.tick == Some(0.0), harness, "{answer:?}");
        }
        assert!(og_engine_destroy(engine));
    }
}

/// Once the screen only waits for the player's press, the page has time to make
/// what play draws with; before that it would hold up the scene's own.
#[test]
fn what_play_needs_is_made_while_the_press_is_waited_for() {
    set_hooks(Rc::new(Files::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({}))).unwrap();
    let display = Display {
        every: 1,
        asked: 0,
        drawn: Rc::default(),
    };
    set_render_backend(engine, Some(Box::new(display))).unwrap();
    set_loading_gate(engine, Some(0.5));
    let mut before = 0;
    for _ in 0..200 {
        assert!(og_engine_frame(engine, 1000.0 / 60.0).ok);
        let status = og_loading_status(engine);
        assert!(status.covered, "{status:?}");
        if status.waiting {
            break;
        }
        before += 1;
        assert!(!warm_renderer(engine), "{status:?}");
    }
    assert!(before > 0 && warm_renderer(engine));
    assert!(og_engine_destroy(engine));
}
