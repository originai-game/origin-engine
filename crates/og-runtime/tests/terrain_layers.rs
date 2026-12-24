//! og.terrain.sample's layer is the terrain's control map as it is now:
//! the same before the field is first decoded as after, and back to the
//! snapshot's after a restore.

use super::temp;

use og_runtime::wire::{WireValue, encode_value};
use og_runtime::{
    Dispatch, Fetch, Hooks, dev_refresh, og_engine_advance, og_engine_create, og_engine_destroy,
    og_engine_probe_reload, og_game_game, og_host_begin_bundle, og_physics_raycast,
    og_terrain_edit, og_terrain_layer, og_terrain_load, og_terrain_sample, og_world_insert,
    og_world_restore, og_world_snapshot, og_world_spawn, set_hooks,
};
use serde_json::{Value, json};
use std::rc::Rc;

fn encode(value: Value) -> Vec<u8> {
    encode_value(&WireValue::from(value))
}

struct Files;

impl Hooks for Files {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(format!("{path}: {e}")),
        }
    }
}

#[test]
fn a_terrain_s_sampled_layers_are_its_control_map_whatever_its_edits_history() {
    let root = temp::TempDir::new("terrain-layers");
    crate::init_project(&root);
    // Layer 1 painted on the low ground, 0 on the high: the layers' own
    // altitude and slope rules (none) would say 0 everywhere.
    let desc = json!({
        "size": {"x": 64, "y": 64}, "columns": 33, "rows": 33, "seed": 7,
        "noise": {"maxHeight": 12, "frequency": 1.5, "octaves": 3},
        "stages": [{"kind": "materials", "rules": [
            {"layer": 0, "bands": [{"input": "height", "min": 6, "max": 100, "fade": 0}]},
            {"layer": 1, "bands": [{"input": "height", "min": -100, "max": 6, "fade": 0}]}
        ]}]
    });
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/land.ts"),
        format!("import {{file}} from '@origingame/engine/author';export default file.terrain({{generate:{desc},tile:16,layers:[{{color:[0.3,0.6,0.2]}},{{color:[0.6,0.5,0.3],surfaceTag:4}}]}});"),
    )
    .unwrap();
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
    let engine =
        og_engine_create(game, &encode(json!({ "root": root.to_str().unwrap() }))).unwrap();
    let data = og_terrain_load(engine, "base/land".into()).unwrap().data as f64;
    let named = |i| og_terrain_layer(engine, data, i).unwrap().surface_tag;
    assert_eq!((named(0), named(1)), (0, 4), "the file's surface tags");
    let layers = || -> Vec<u32> {
        (0..=16)
            .flat_map(|j| (0..=16).map(move |i| (i as f32 * 3.75 - 30.0, j as f32 * 3.75 - 30.0)))
            .map(|(x, z)| {
                og_terrain_sample(
                    engine,
                    Some(&encode(json!({ "data": data, "x": x, "z": z }))),
                )
                .unwrap()
                .layer
            })
            .collect()
    };
    let tick = || assert!(og_engine_advance(engine, 1).ok);
    let cooked = layers();
    assert!(
        cooked.contains(&0) && cooked.contains(&1),
        "the painted layers: {cooked:?}"
    );
    tick();
    let save = og_world_snapshot(engine, None).unwrap();

    // Heights raised (the field decoded whole): the paint is as it was.
    let raise =
        json!({"mode": "raise", "center": {"x": 20, "y": 0, "z": 20}, "radius": 6, "strength": 1});
    og_terrain_edit(engine, data, Some(&encode(raise))).unwrap();
    assert_eq!(layers(), cooked, "a raise changed the sampled paint");

    // Painted over, then restored to before either edit.
    let paint = json!({"mode": "paint", "center": {"x": 0, "y": 0, "z": 0}, "radius": 40, "strength": 1, "layer": 1});
    og_terrain_edit(engine, data, Some(&encode(paint))).unwrap();
    assert_ne!(layers(), cooked, "the paint shows in the samples");
    og_world_restore(engine, save, None).unwrap();
    tick();
    assert_eq!(layers(), cooked, "a restore left the run-time paint");

    // The file's tags edited while the game runs: first as an asset edit
    // alone, then through a reload into a fresh world and physics.
    let info = og_terrain_load(engine, "base/land".into()).unwrap();
    let spawn = encode(json!({ "bare": true }));
    let ground = og_world_spawn(engine, Some(&spawn)).unwrap() as f64;
    let shape = json!({ "shape": "heightfield", "mesh": info.geometry, "surfaceTag": 9 });
    for (name, value) in [("og.Transform", json!({})), ("og.Collider", shape)] {
        og_world_insert(engine, ground, name.into(), Some(&encode(value))).unwrap();
    }
    tick();
    let touched = |layer: u32| {
        let k = cooked.iter().position(|&l| l == layer).unwrap();
        let (x, z) = ((k % 17) as f32 * 3.75 - 30.0, (k / 17) as f32 * 3.75 - 30.0);
        let ray = json!({
            "origin": { "x": x, "y": 50, "z": z }, "direction": { "x": 0, "y": -1, "z": 0 },
        });
        let hit = og_physics_raycast(engine, Some(&encode(ray))).unwrap();
        hit.expect("the ground").surface_tag
    };
    assert_eq!((touched(0), touched(1)), (9, 4));
    let recook = |from: &str, to: &str| {
        let path = root.join("content/land.ts");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from));
        std::fs::write(&path, text.replace(from, to)).unwrap();
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
    };
    recook("surfaceTag:4", "surfaceTag:6");
    let refreshed = dev_refresh(engine).unwrap();
    assert!(refreshed.warnings.is_empty(), "{refreshed:?}");
    assert_eq!((touched(0), touched(1)), (9, 6), "an asset edit");
    og_engine_probe_reload(engine).expect("a reload");
    assert_eq!((touched(0), touched(1)), (9, 6), "a reload keeps it");
    recook("surfaceTag:6", "surfaceTag:7");
    og_engine_probe_reload(engine).expect("a reload");
    tick();
    assert_eq!((touched(0), touched(1)), (9, 7), "a reload reads the edit");
    // New heights wait for a restart, and say so; the layers do not.
    recook("\"maxHeight\":12", "\"maxHeight\":11");
    let refreshed = dev_refresh(engine).unwrap();
    assert!(
        format!("{refreshed:?}").contains("its ground changed"),
        "{refreshed:?}"
    );
    assert_eq!(layers(), cooked, "the ground stands");
    assert!(og_engine_destroy(engine));
}
