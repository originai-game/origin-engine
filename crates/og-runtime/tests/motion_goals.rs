//! og.motion goals from a game system: queued by one that reads
//! og.MotionAgent, refused to one that does not.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

const READS: u32 = 1;
const BLIND: u32 = 2;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

#[derive(Default)]
struct Cheer {
    agent: RefCell<f64>,
    answers: RefCell<Vec<(u32, Result<(), String>)>>,
}

impl Hooks for Cheer {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != 0 || call.tick != 1.0 || !matches!(call.id, READS | BLIND) {
            return Ok(Value::Null);
        }
        let desc = wire(json!({ "pose": "cheer", "duration": 1 }));
        let r = og_motion_pose(call.engine, *self.agent.borrow(), Some(&desc));
        self.answers.borrow_mut().push((call.id, r));
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

#[test]
fn a_system_that_reads_og_motion_agent_queues_goals_and_one_that_does_not_is_refused() {
    let hooks = Rc::new(Cheer::default());
    set_hooks(hooks.clone());
    og_host_begin_bundle();
    let agent = json!({ "kind": "component", "name": "og.MotionAgent" });
    let reads = og_system_define_system(
        "Cheers".into(),
        &wire(json!({ "reads": [agent], "writes": [] })),
        READS,
    );
    let blind = og_system_define_system(
        "Blind".into(),
        &wire(json!({ "reads": [], "writes": [] })),
        BLIND,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 1, "systems": [reads, blind] }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let knight = og_world_spawn(engine, Some(&wire(json!({ "name": "knight" })))).unwrap() as f64;
    og_world_insert(
        engine,
        knight,
        "og.MotionAgent".into(),
        Some(&wire(json!({}))),
    )
    .unwrap();
    *hooks.agent.borrow_mut() = knight;

    let adv = og_engine_advance(engine, 2);
    assert!(adv.ok, "advance failed: {adv:?}");
    let answers = hooks.answers.borrow();
    let of = |id: u32| {
        answers
            .iter()
            .find(|(s, _)| *s == id)
            .map(|(_, r)| r.clone())
    };
    assert_eq!(of(READS), Some(Ok(())));
    let refused = of(BLIND).expect("the blind system ran").unwrap_err();
    assert!(refused.contains("og.MotionAgent"), "{refused}");
    let status = og_motion_status(engine, knight).unwrap();
    assert_eq!(
        status.queued + u32::from(status.goal != wire::MotionGoalKind::None) + status.completed,
        1,
        "{status:?}"
    );
}
