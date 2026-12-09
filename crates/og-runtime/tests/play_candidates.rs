//! og.play.candidates judges each entity by one point.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct NoAssets;

impl Hooks for NoAssets {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

fn spawn(engine: u32, position: [f32; 3], collider: Value) -> f64 {
    let e = og_world_spawn(engine, None).unwrap() as f64;
    let [x, y, z] = position;
    let at = json!({ "position": { "x": x, "y": y, "z": z } });
    og_world_insert(engine, e, "og.Transform".into(), Some(&wire(at))).unwrap();
    og_world_insert(engine, e, "og.Collider".into(), Some(&wire(collider))).unwrap();
    e
}

#[test]
fn a_candidate_is_judged_by_its_colliders_centre_for_range_cone_and_sight() {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let fields = json!([{ "name": "n", "kind": "f64", "default": 0, "options": {} }]);
    og_reflect_define_component("Usable".into(), &wire(fields)).unwrap();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    // A door leaf whose origin is its hinge foot: its collider stands
    // beside and above it.
    let box_at = |size: [f32; 3], offset: [f32; 3]| {
        json!({
            "shape": "box",
            "size": { "x": size[0], "y": size[1], "z": size[2] },
            "offset": { "x": offset[0], "y": offset[1], "z": offset[2] },
        })
    };
    let door = spawn(
        engine,
        [0.0, 0.0, 0.0],
        box_at([1.0, 2.0, 0.1], [0.5, 1.0, 0.0]),
    );
    og_world_insert(engine, door, "Usable".into(), Some(&wire(json!({})))).unwrap();
    // A stoop between the looker and the hinge foot, below the leaf's middle.
    spawn(
        engine,
        [0.5, 0.2, 1.0],
        box_at([3.0, 0.4, 0.6], [0.0, 0.0, 0.0]),
    );
    let adv = og_engine_advance(engine, 1);
    assert!(adv.ok, "advance failed: {adv:?}");

    // Looking straight at the leaf's middle in a narrow cone: the hinge foot
    // is outside the cone and behind the stoop, the middle is neither.
    let desc = json!({
        "from": { "x": 0.5, "y": 1.0, "z": 3.0 },
        "forward": { "x": 0.0, "y": 0.0, "z": -1.0 },
        "range": 3.1,
        "cone": 0.2,
        "with": "Usable",
        "sight": true,
        "filter": { "mask": 0 },
        "limit": 0,
    });
    let found = og_play_candidates(engine, Some(&wire(desc))).unwrap();
    assert_eq!(
        found.len(),
        1,
        "the door is in range, in the cone and in sight: {found:?}"
    );
    let c = &found[0];
    assert_eq!(c.entity as f64, door);
    assert!(
        (c.distance - 3.0).abs() < 1e-3,
        "distance to the leaf's middle: {}",
        c.distance
    );
    assert!(c.angle < 1e-3, "angle to the leaf's middle: {}", c.angle);
    assert!(c.visible);
    og_engine_destroy(engine);
}
