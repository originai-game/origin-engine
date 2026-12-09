//! Physics queries in the tick after a world.restore a system asked for.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

const KEEP: u32 = 1;
const LOOK: u32 = 2;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

#[derive(Default)]
struct Game {
    save: RefCell<String>,
    restore_at: RefCell<Option<u64>>,
    save_at: RefCell<Option<u64>>,
    answers: RefCell<Vec<(u64, Result<usize, String>)>>,
}

impl Hooks for Game {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != og_api::host::DISPATCH_SYSTEM {
            return Ok(Value::Null);
        }
        let now = |at: &RefCell<Option<u64>>| {
            at.borrow_mut()
                .take_if(|t| *t == call.tick as u64)
                .is_some()
        };
        if call.id == KEEP {
            if now(&self.save_at) {
                *self.save.borrow_mut() = og_world_snapshot(call.engine, None)?;
            }
            if now(&self.restore_at) {
                og_world_restore(call.engine, self.save.borrow().clone(), None)?;
            }
        }
        if call.id == LOOK {
            let desc = json!({
                "from": { "x": 0.0, "y": 0.0, "z": 0.0 },
                "forward": { "x": 0.0, "y": 0.0, "z": -1.0 },
                "range": 5.0,
                "cone": 0.0,
                "with": "Usable",
                "sight": false,
                "filter": { "mask": 0 },
                "limit": 0,
            });
            let found = og_play_candidates(call.engine, Some(&wire(desc))).map(|f| f.len());
            self.answers.borrow_mut().push((call.tick as u64, found));
        }
        Ok(Value::Null)
    }
    fn pump_platform(&self, pump: &Dispatch) -> Result<(), String> {
        self.dispatch(pump).map(|_| ())
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

/// A world with nothing to simulate, and one with a collider, in each
/// profile: og.play.candidates answers a system in every tick around a
/// restore, of this run's save or of an earlier launch's. The save is taken
/// by a system, so the restored world resumes after that system: the system
/// that readies the queries at a tick's start does not run in that tick.
#[test]
fn a_system_finds_candidates_in_the_tick_a_restored_world_resumes() {
    let launch = |game: &Rc<Game>, profile: &str, collider: bool| -> u32 {
        set_hooks(game.clone());
        og_host_begin_bundle();
        let fields = json!([{ "name": "n", "kind": "f64", "default": 0, "options": {} }]);
        og_reflect_define_component("Usable".into(), &wire(fields)).unwrap();
        let access = wire(json!({
            "reads": [
                { "kind": "component", "name": "Usable" },
                { "kind": "component", "name": "og.Transform" }
            ],
            "writes": []
        }));
        let none = wire(json!({ "reads": [], "writes": [] }));
        let keep = og_system_define_system("Keep".into(), &none, KEEP);
        let look = og_system_define_system("Look".into(), &access, LOOK);
        let desc = og_game_game(Some(&wire(json!({ "seed": 1, "systems": [keep, look] }))));
        let e =
            og_engine_create(desc, &wire(json!({ "project": { "profile": profile } }))).unwrap();
        let thing = og_world_spawn(e, None).unwrap() as f64;
        let at = json!({ "position": { "x": 0.0, "y": 0.0, "z": -2.0 } });
        og_world_insert(e, thing, "og.Transform".into(), Some(&wire(at))).unwrap();
        og_world_insert(e, thing, "Usable".into(), Some(&wire(json!({})))).unwrap();
        if collider {
            let ball = json!({ "shape": "sphere", "radius": 0.5 });
            og_world_insert(e, thing, "og.Collider".into(), Some(&wire(ball))).unwrap();
        }
        e
    };
    for (profile, collider, relaunch) in [
        ("3d", false, false),
        ("3d", true, false),
        ("2d", false, false),
        ("2d", true, false),
        ("2d", false, true),
        ("2d", true, true),
        ("3d", true, true),
    ] {
        let case = format!("profile {profile}, collider {collider}, relaunch {relaunch}");
        let game = Rc::new(Game::default());
        let mut e = launch(&game, profile, collider);
        // Saved by the system, as a game saves at dawn.
        *game.save_at.borrow_mut() = Some(2);
        assert!(og_engine_advance(e, 3).ok);
        assert!(!game.save.borrow().is_empty());
        let at = if relaunch {
            // A new launch takes the earlier one's save up on its second tick.
            let _ = og_engine_destroy(e);
            game.answers.borrow_mut().clear();
            e = launch(&game, profile, collider);
            1
        } else {
            assert!(og_engine_advance(e, 2).ok);
            5
        };
        *game.restore_at.borrow_mut() = Some(at);
        let adv = og_engine_advance(e, 6);
        assert!(adv.ok, "{case}: {adv:?}");
        let answers = game.answers.borrow();
        assert!(answers.len() >= 6, "{case}: {answers:?}");
        for (tick, found) in answers.iter() {
            assert_eq!(found, &Ok(1), "{case}, tick {tick}: {answers:?}");
        }
        let _ = og_engine_destroy(e);
    }
}
