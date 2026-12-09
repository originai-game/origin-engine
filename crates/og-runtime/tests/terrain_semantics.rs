//! A cooked generated terrain's settlement (`<id>#semantics`) is what
//! og.terrain.sites, roads, plots and their queries answer once the terrain
//! loads, as og.procgen.heightmap laid it for the same desc.

use super::temp;

use og_runtime::wire::{WireValue, encode_value};
use og_runtime::{
    Dispatch, Fetch, Hooks, og_engine_create, og_engine_destroy, og_game_game,
    og_host_begin_bundle, og_terrain_biome_at, og_terrain_load, og_terrain_nearest_site,
    og_terrain_plot_at, og_terrain_plots, og_terrain_roads, og_terrain_sites, set_hooks,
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
fn a_loaded_terrain_answers_its_cooked_settlement() {
    let root = temp::TempDir::new("terrain-semantics");
    crate::init_project(&root);
    let desc = json!({
        "size": {"x": 240, "y": 240}, "columns": 61, "rows": 61, "seed": 7,
        "noise": {"maxHeight": 12, "frequency": 1.2, "octaves": 3},
        "stages": [
            {"kind": "roads",
             "points": [{"x": -100, "y": -80}, {"x": 90, "y": 100}],
             "sites": {"count": 2, "spacing": 90, "least": 0.05, "flatness": 20,
                 "slope": {"min": 0, "max": 20, "fade": 8},
                 "height": {"min": -100, "max": 100, "fade": 0},
                 "water": {"min": 0, "max": 1e9, "fade": 0}},
             "section": {"parts": [{"name": "deck", "width": 3}]}},
            {"kind": "plots", "seed": 3, "radius": 90, "minWidth": 8, "maxWidth": 12,
             "minDepth": 10, "maxDepth": 14, "setback": 5, "gap": 2, "slope": 30}
        ]
    });
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/land.ts"),
        format!("import {{file}} from '@origingame/engine/author';export default file.terrain({{generate:{desc},tile:32}});"),
    )
    .unwrap();
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let want = og_generation::og_procgen_heightmap(Some(&encode(desc)), None, None)
        .unwrap()
        .settlement;
    assert!(!want.sites.is_empty() && !want.roads.is_empty() && !want.plots.is_empty());

    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
    let engine =
        og_engine_create(game, &encode(json!({ "root": root.to_str().unwrap() }))).unwrap();
    let data = og_terrain_load(engine, "base/land".into()).unwrap().data as f64;

    let sites = og_terrain_sites(engine, data, None).unwrap();
    assert_eq!(sites.len(), want.sites.len());
    for (got, site) in sites.iter().zip(&want.sites) {
        assert_eq!(got.kind, "settlement");
        assert_eq!(
            [got.position.x, got.position.z],
            [site.position.x, site.position.y]
        );
        assert_eq!(got.score, site.score);
    }
    let first = &want.sites[0].position;
    let near = og_terrain_nearest_site(engine, data, first.x + 1.0, first.y)
        .unwrap()
        .expect("a nearest site");
    assert_eq!(near.id, 0);
    assert!((near.distance - 1.0).abs() < 1e-3, "{}", near.distance);

    let roads = og_terrain_roads(engine, data, None).unwrap();
    assert_eq!(roads.len(), want.roads.len());
    for (got, road) in roads.iter().zip(&want.roads) {
        let at: Vec<[f32; 3]> = got.stations.iter().map(|s| s.position.to_array()).collect();
        let laid: Vec<[f32; 3]> = road.stations.iter().map(|p| p.to_array()).collect();
        assert_eq!(at, laid);
    }

    let plots = og_terrain_plots(engine, data, None).unwrap();
    assert_eq!(plots.len(), want.plots.len());
    for (got, plot) in plots.iter().zip(&want.plots) {
        assert_eq!(got.corners, plot.footprint);
        assert_eq!([got.site_id, got.road_id], [plot.site, plot.road]);
        let centre = got.corners.iter().copied().sum::<og_core::glam::Vec2>() / 4.0;
        let found = og_terrain_plot_at(engine, data, centre.x, centre.y)
            .unwrap()
            .expect("the plot under its centre");
        assert_eq!(found.id, got.id);
    }
    // The generation lays no biome grid.
    assert!(
        og_terrain_biome_at(engine, data, 0.0, 0.0)
            .unwrap()
            .is_none()
    );
    assert!(og_engine_destroy(engine));
}
