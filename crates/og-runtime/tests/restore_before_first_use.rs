//! A restore makes the world the snapshot's world: a state block its module
//! added on first use after the snapshot (og.stream's requests, og.mind's
//! memories) is gone after restoring it, so the world hashes as a fresh run
//! that never used it, and the next use adds it again as a first use does.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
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

/// A project whose scene declares one manual group, `near`.
fn project() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("restore-first-use-{}", std::process::id()));
    crate::init_project(&root);
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/bell.ts",
        "import {file} from '@origingame/engine/author';export default file.sound({rate:8000,channels:1,samples:[0,0.25,-0.5]});",
    );
    write(
        "content/yard.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{near:{assets:[ref('base/bell')]}}});",
    );
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    root
}

/// A world with one entity, one tick in.
fn start(root: &PathBuf) -> (u32, f64) {
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 4 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    let entity = og_world_spawn(engine, None).unwrap() as f64;
    assert!(og_engine_advance(engine, 1).ok);
    (engine, entity)
}

fn hash(engine: u32) -> String {
    let reply = call_rpc(
        engine,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "snapshot", "params": {} }).to_string(),
    );
    let parsed: Value = serde_json::from_str(&reply).unwrap();
    parsed["result"]["hash"].as_str().unwrap().to_owned()
}

/// The first use of both lazily added blocks.
fn use_blocks(engine: u32, entity: f64) {
    og_stream_request(engine, "near".into()).unwrap();
    og_mind_remember(engine, entity, "seen".into(), "a bell".into(), 1.0).unwrap();
}

#[test]
fn a_world_restored_to_before_a_first_use_hashes_as_one_that_never_used_it() {
    let root = project();
    let (restored, entity) = start(&root);
    let save = og_world_snapshot(restored, None).unwrap();
    use_blocks(restored, entity);
    og_stream_release(restored, "near".into()).unwrap();
    og_mind_forget(restored, entity);
    assert!(og_engine_advance(restored, 2).ok);
    og_world_restore(restored, save, None).unwrap();
    let (fresh, other) = start(&root);
    assert_eq!(entity, other);
    assert_eq!(hash(restored), hash(fresh), "right after the restore");
    assert!(og_engine_advance(restored, 2).ok);
    assert!(og_engine_advance(fresh, 2).ok);
    assert_eq!(hash(restored), hash(fresh), "two ticks on");

    // Used again, each block comes back as on a first use: held and saved.
    use_blocks(restored, entity);
    use_blocks(fresh, entity);
    assert!(og_engine_advance(restored, 1).ok);
    assert!(og_engine_advance(fresh, 1).ok);
    assert_eq!(hash(restored), hash(fresh), "used again");
    let save = og_world_snapshot(restored, None).unwrap();
    og_stream_release(restored, "near".into()).unwrap();
    og_mind_forget(restored, entity);
    og_world_restore(restored, save, None).unwrap();
    assert!(og_stream_status(restored, "near".into()).unwrap().requested);
    assert_eq!(og_mind_recall(restored, entity, 4).len(), 1);
    assert_eq!(hash(restored), hash(fresh), "restored after the second use");
    let _ = og_engine_destroy(restored);
    let _ = og_engine_destroy(fresh);
    std::fs::remove_dir_all(root).unwrap();
}

/// What the engine gives a world for want of its game naming it, it gives in
/// the tick that first needs it: a save from before then restores to the world
/// it was taken in, which plays on tick by tick as it did.
#[test]
fn a_save_from_before_a_default_first_acts_plays_on_as_it_did() {
    set_hooks(Rc::new(Files));
    let weather = |kind: &str| ("og.Weather", json!({ "kind": kind, "change": 0 }));
    let still = || ("og.Wind", json!({ "speed": 0 }));
    let blows = ("og.Wind", json!({ "speed": 6 }));
    let story = ("og.Story", json!({}));
    let breaks = ("og.Destruction", json!({}));
    // On an entity: one with a state block, one with a resource beside it.
    let flow = ("og.Flow", json!({}));
    let group = ("og.TimeGroup", json!({}));
    let cases = [
        ("rain from the start", vec![weather("rain")], 0, None),
        (
            "clear, then rain",
            vec![still(), weather("clear")],
            2,
            Some(weather("rain")),
        ),
        ("still, then wind", vec![still()], 2, Some(blows)),
        ("no story, then one", vec![], 2, Some(story)),
        ("whole, then destruction", vec![], 2, Some(breaks)),
        ("no flow, then one", vec![], 2, Some(flow)),
        ("one time, then a group's", vec![], 2, Some(group)),
    ];
    for (case, first, ticks, then) in cases {
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 4 }))));
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        let write = |(name, fields): (&str, Value)| {
            if let "og.Flow" | "og.TimeGroup" = name {
                let entity = og_world_spawn(engine, None).unwrap() as f64;
                og_world_insert(engine, entity, name.into(), Some(&wire(fields))).unwrap();
            } else {
                og_engine_write_resource(engine, name.into(), &wire(fields)).unwrap();
            }
        };
        first.into_iter().for_each(write);
        let advance = || {
            let answer = og_engine_advance(engine, 1);
            assert!(answer.ok, "{case}: {answer:?}");
            hash(engine)
        };
        for _ in 0..ticks {
            advance();
        }
        let (taken, save) = (hash(engine), og_world_snapshot(engine, None).unwrap());
        let play = || {
            then.clone().into_iter().for_each(write);
            [(); 5].map(|()| advance())
        };
        let played = play();
        assert_ne!(played[0], taken);
        og_world_restore(engine, save, None).unwrap();
        assert_eq!(hash(engine), taken, "{case}: restored");
        assert_eq!(play(), played, "{case}: played again");
        let _ = og_engine_destroy(engine);
    }
}

/// A system that restores the save it is handed.
struct Loads(Rc<RefCell<Option<String>>>);

impl Hooks for Loads {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if let Some(save) = self.0.borrow_mut().take() {
            og_world_restore(call.engine, save, None)?;
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

/// A system restores a save whose state block the world has lost to a restore
/// before it: the block is added as the tick ends, and the world plays on as
/// it did from that save.
#[test]
fn a_system_restores_a_save_whose_state_block_the_world_lacks() {
    let load = Rc::new(RefCell::new(None));
    set_hooks(Rc::new(Loads(load.clone())));
    // One block that comes with a record, one a call adds.
    let flow: fn(u32, f64) = |engine, entity| {
        og_world_insert(engine, entity, "og.Flow".into(), None).unwrap();
    };
    let mind: fn(u32, f64) = |engine, entity| {
        og_mind_remember(engine, entity, "seen".into(), "a bell".into(), 1.0).unwrap();
    };
    for (case, first_use) in [("og.Flow", flow), ("og.mind", mind)] {
        og_host_begin_bundle();
        let system = og_system_define_system("Load".into(), &wire(json!({})), 1);
        let game = og_game_game(Some(&wire(json!({ "seed": 4, "systems": [system] }))));
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        let entity = og_world_spawn(engine, None).unwrap() as f64;
        let advance = || {
            let answer = og_engine_advance(engine, 1);
            assert!(answer.ok, "{case}: {answer:?}");
            hash(engine)
        };
        advance();
        let before = og_world_snapshot(engine, None).unwrap();
        first_use(engine, entity);
        advance();
        let (taken, save) = (hash(engine), og_world_snapshot(engine, None).unwrap());
        let played = [(); 3].map(|()| advance());

        og_world_restore(engine, before, None).unwrap();
        *load.borrow_mut() = Some(save);
        assert_eq!(advance(), taken, "{case}: restored in the system");
        assert_eq!([(); 3].map(|()| advance()), played, "{case}: played again");
        let _ = og_engine_destroy(engine);
    }
}
