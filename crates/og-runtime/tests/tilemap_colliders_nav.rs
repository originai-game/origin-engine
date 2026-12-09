//! Runtime contract tests for tilemap `cellColliders` (2D & 3D) and
//! `og.nav.gridFromTilemap` live edits + custom polygon blocking.

use super::temp;

use og_runtime::wire::WireValue;
use og_runtime::{
    Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_engine_destroy, og_game_game,
    og_host_begin_bundle, og_load_tilemap, og_nav_find_path, og_nav_grid_from_tilemap,
    og_tilemap_set_tile, og_world_children, og_world_get, og_world_insert, og_world_spawn,
    set_hooks,
};
use serde_json::{Value, json};
use std::rc::Rc;

fn encode(value: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(value))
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

fn write_png(path: &std::path::Path, w: u32, h: u32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 180, 140, 255]));
    img.save(path).unwrap();
}

#[test]
fn cell_colliders_spawns_per_cell_colliders_in_2d_and_3d_and_rebuilds_on_edit() {
    let root = temp::TempDir::new("tilemap-cell-colliders");
    crate::init_project(&root);
    write_png(&root.join("assets/tiles/atlas.png"), 64, 32);
    std::fs::create_dir_all(root.join("content/tiles")).unwrap();
    std::fs::write(
        root.join("content/tiles/atlas.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/tiles/atlas.png',usage:'pixel'});",
    )
    .unwrap();
    // Tile 0: full collision; Tile 1: custom triangle polygon; Tile 2: no collision.
    std::fs::write(
        root.join("content/tiles/set.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.tileset({texture:ref('base/tiles/atlas'),tileWidth:32,tileHeight:16,columns:2,rows:2,filter:'nearest',tiles:{0:{collision:{kind:'full'}},1:{polygons:[[[0,0],[32,0],[0,16]]]}}});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/tiles/iso.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.tilemap({orientation:'isometric',width:4,height:4,tileWidth:32,tileHeight:16,unit:1,tilesets:[ref('base/tiles/set')],layers:[{name:'ground',tileset:0,collision:true,cellColliders:true,cells:[1,1,0,0, 0,2,0,0, 0,0,0,0, 0,0,0,0]}]});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/tiles/hex.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.tilemap({orientation:'hex',width:4,height:4,tileWidth:32,tileHeight:16,unit:1,tilesets:[ref('base/tiles/set')],layers:[{name:'ground',tileset:0,collision:true,cellColliders:true,cells:[1,0,0,0, 0,2,0,0, 0,0,0,0, 0,0,0,0]}]});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/tiles/hex_flat.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.tilemap({orientation:'hexFlat',width:4,height:4,tileWidth:32,tileHeight:16,unit:1,tilesets:[ref('base/tiles/set')],layers:[{name:'ground',tileset:0,collision:true,cellColliders:true,cells:[1,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0]}]});",
    )
    .unwrap();

    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Files));
    for (profile_name, expected_custom_shape) in [
        ("2d", og_physics::SHAPE_POLYLINE),
        ("3d", og_physics::SHAPE_TRIMESH),
    ] {
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
        let engine = og_engine_create(
            game,
            &encode(json!({
                "root": root.to_str().unwrap(),
                "project": { "profile": profile_name },
            })),
        )
        .unwrap();

        // 1. Isometric map: 2 full cells (SHAPE_DIAMOND) + 1 custom polygon cell (polyline/trimesh).
        let iso = og_load_tilemap(engine, "base/tiles/iso".into()).unwrap();
        let iso_entity = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(
            engine,
            iso_entity,
            "og.Transform".into(),
            Some(&encode(json!({}))),
        )
        .unwrap();
        og_world_insert(
            engine,
            iso_entity,
            "og.Tilemap".into(),
            Some(&encode(json!({ "map": iso.map as f64, "collision": true }))),
        )
        .unwrap();

        // 2. Hexagonal map: 1 full cell (SHAPE_HEXAGON) + 1 custom polygon cell (polyline/trimesh).
        let hex = og_load_tilemap(engine, "base/tiles/hex".into()).unwrap();
        let hex_entity = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(
            engine,
            hex_entity,
            "og.Transform".into(),
            Some(&encode(json!({}))),
        )
        .unwrap();
        og_world_insert(
            engine,
            hex_entity,
            "og.Tilemap".into(),
            Some(&encode(json!({ "map": hex.map as f64, "collision": true }))),
        )
        .unwrap();

        // 3. Flat-top hexagonal map: 1 full cell (SHAPE_HEXAGON rotated a quarter-turn).
        let hex_flat = og_load_tilemap(engine, "base/tiles/hex_flat".into()).unwrap();
        let hex_flat_entity = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(
            engine,
            hex_flat_entity,
            "og.Transform".into(),
            Some(&encode(json!({}))),
        )
        .unwrap();
        og_world_insert(
            engine,
            hex_flat_entity,
            "og.Tilemap".into(),
            Some(&encode(
                json!({ "map": hex_flat.map as f64, "collision": true }),
            )),
        )
        .unwrap();

        assert!(og_engine_advance(engine, 1).ok);

        let collider_shapes = |parent: f64| -> Vec<u32> {
            og_world_children(engine, parent)
                .into_iter()
                .map(|c| {
                    let v = og_world_get(engine, c as f64, "og.Collider".into()).unwrap();
                    let j = og_runtime::wire::ToJson::to_json(&v);
                    match j["shape"].as_str() {
                        Some("diamond") => og_physics::SHAPE_DIAMOND,
                        Some("hexagon") => og_physics::SHAPE_HEXAGON,
                        Some("polyline") => og_physics::SHAPE_POLYLINE,
                        Some("trimesh") => og_physics::SHAPE_TRIMESH,
                        _ => j["shape"].as_u64().unwrap() as u32,
                    }
                })
                .collect()
        };

        let iso_shapes = collider_shapes(iso_entity);
        assert_eq!(
            iso_shapes.len(),
            3,
            "profile={profile_name}: expected 3 per-cell colliders for iso, got {iso_shapes:?}"
        );
        assert_eq!(
            iso_shapes
                .iter()
                .filter(|&&s| s == og_physics::SHAPE_DIAMOND)
                .count(),
            2
        );
        assert_eq!(
            iso_shapes
                .iter()
                .filter(|&&s| s == expected_custom_shape)
                .count(),
            1
        );

        let hex_shapes = collider_shapes(hex_entity);
        assert_eq!(
            hex_shapes.len(),
            2,
            "profile={profile_name}: expected 2 per-cell colliders for hex, got {hex_shapes:?}"
        );
        assert_eq!(
            hex_shapes
                .iter()
                .filter(|&&s| s == og_physics::SHAPE_HEXAGON)
                .count(),
            1
        );
        assert_eq!(
            hex_shapes
                .iter()
                .filter(|&&s| s == expected_custom_shape)
                .count(),
            1
        );

        let hex_flat_shapes = collider_shapes(hex_flat_entity);
        assert_eq!(
            hex_flat_shapes,
            vec![og_physics::SHAPE_HEXAGON],
            "profile={profile_name}: expected 1 SHAPE_HEXAGON collider for hexFlat"
        );

        // Incremental edit: clear one full tile on iso -> chunk rebuilds cleanly to 2 colliders.
        og_tilemap_set_tile(
            engine,
            Some(&encode(json!({
                "entity": iso_entity,
                "layer": "ground",
                "x": 0,
                "y": 0,
                "tile": -1,
            }))),
        )
        .unwrap();
        assert!(og_engine_advance(engine, 1).ok);
        let after = collider_shapes(iso_entity);
        assert_eq!(
            after.len(),
            2,
            "profile={profile_name}: clearing 1 cell must despawn its collider cleanly"
        );
        assert_eq!(
            after
                .iter()
                .filter(|&&s| s == og_physics::SHAPE_DIAMOND)
                .count(),
            1
        );
        assert_eq!(
            after
                .iter()
                .filter(|&&s| s == expected_custom_shape)
                .count(),
            1
        );

        assert!(og_engine_destroy(engine));
    }
}

#[test]
fn nav_grid_from_tilemap_reflects_live_edits_and_custom_polygons() {
    let root = temp::TempDir::new("tilemap-nav-live-edits");
    crate::init_project(&root);
    write_png(&root.join("assets/tiles/atlas.png"), 32, 16);
    std::fs::create_dir_all(root.join("content/tiles")).unwrap();
    std::fs::write(
        root.join("content/tiles/atlas.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/tiles/atlas.png',usage:'pixel'});",
    )
    .unwrap();
    // Tile 0: full wall; Tile 1: custom diagonal triangle polygon (no Collision::Full/Rect).
    std::fs::write(
        root.join("content/tiles/set.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.tileset({texture:ref('base/tiles/atlas'),tileWidth:16,tileHeight:16,columns:2,rows:1,filter:'nearest',tiles:{0:{collision:{kind:'full'}},1:{polygons:[[[0,16],[16,16],[16,0]]]}}});",
    )
    .unwrap();
    // 3x3 orthogonal corridor:
    // row 0: [open, wall(0), open]
    // row 1: [open, custom_poly(1), open]
    // row 2: [open, wall(0), open]
    // Initially column 1 is completely blocked (row 1 blocked by custom polygon!), so no path from (0,1) to (2,1).
    std::fs::write(
        root.join("content/tiles/map.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.tilemap({width:3,height:3,tileWidth:16,tileHeight:16,unit:1,tilesets:[ref('base/tiles/set')],layers:[{name:'walls',tileset:0,collision:true,cells:[0,1,0, 0,2,0, 0,1,0]}]});",
    )
    .unwrap();

    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
    let engine = og_engine_create(
        game,
        &encode(json!({
            "root": root.to_str().unwrap(),
            "project": { "profile": "2d" },
        })),
    )
    .unwrap();

    let tm = og_load_tilemap(engine, "base/tiles/map".into()).unwrap();
    let entity = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        entity,
        "og.Transform".into(),
        Some(&encode(json!({}))),
    )
    .unwrap();
    og_world_insert(
        engine,
        entity,
        "og.Tilemap".into(),
        Some(&encode(json!({ "map": tm.map as f64, "collision": true }))),
    )
    .unwrap();
    // Advance 1 tick so og.tilemap adopts the map into tiles.live.
    assert!(og_engine_advance(engine, 1).ok);

    let find = |grid: u64| -> bool {
        og_nav_find_path(
            engine,
            Some(&encode(json!({
                "nav": grid as f64,
                "from": { "x": 0.5, "y": -1.5, "z": 0.0 },
                "to": { "x": 2.5, "y": -1.5, "z": 0.0 },
            }))),
        )
        .unwrap()
        .complete
    };

    // 1. Custom polygon at (1, 1) blocks the only middle cell -> no path across.
    let grid1 =
        og_nav_grid_from_tilemap(engine, Some(&encode(json!({ "entity": entity })))).unwrap();
    assert!(
        !find(grid1),
        "custom d.polygons triangle at (1,1) must block nav cell"
    );

    // 2. Live edit: clear cell (1, 0) on the adopted map -> path now exists through row 0!
    og_tilemap_set_tile(
        engine,
        Some(&encode(json!({
            "entity": entity,
            "layer": "walls",
            "x": 1,
            "y": 0,
            "tile": -1,
        }))),
    )
    .unwrap();
    let grid2 =
        og_nav_grid_from_tilemap(engine, Some(&encode(json!({ "entity": entity })))).unwrap();
    assert!(
        find(grid2),
        "live tile edit clearing (1,0) must open a path in gridFromTilemap"
    );

    // 3. Live edit: put the custom polygon tile back at (1, 0) -> path blocked again!
    og_tilemap_set_tile(
        engine,
        Some(&encode(json!({
            "entity": entity,
            "layer": "walls",
            "x": 1,
            "y": 0,
            "tile": 1,
        }))),
    )
    .unwrap();
    let grid3 =
        og_nav_grid_from_tilemap(engine, Some(&encode(json!({ "entity": entity })))).unwrap();
    assert!(
        !find(grid3),
        "live tile edit placing custom polygon at (1,0) must block path again"
    );

    assert!(og_engine_destroy(engine));
}

/// og.PixelTerrain's chunk colliders are its children, as a piece's
/// colliders are the piece's: a ray down onto the ground names one of them,
/// at the ground's top in the world.
#[test]
fn pixel_terrain_chunk_colliders_are_children_of_their_terrain() {
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
    let engine =
        og_engine_create(game, &encode(json!({ "project": { "profile": "2d" } }))).unwrap();
    let terrain = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        terrain,
        "og.Transform".into(),
        Some(&encode(
            json!({ "position": { "x": 10.0, "y": -4.0, "z": 0.0 } }),
        )),
    )
    .unwrap();
    og_world_insert(
        engine,
        terrain,
        "og.PixelTerrain".into(),
        Some(&encode(json!({
            "width": 32, "height": 16, "cellSize": 0.25, "chunk": 8, "ground": 0.5
        }))),
    )
    .unwrap();
    assert!(og_engine_advance(engine, 2).ok);
    let children = og_world_children(engine, terrain);
    // 4 blocks across, the lower of 2 rows of blocks solid.
    assert_eq!(
        children.len(),
        4,
        "a collider per solid block, each a child"
    );
    let hit = og_runtime::og_physics_raycast(
        engine,
        Some(&encode(json!({
            "origin": { "x": 13.0, "y": 5.0, "z": 0.0 },
            "direction": { "x": 0.0, "y": -1.0, "z": 0.0 },
            "maxDistance": 100.0
        }))),
    )
    .unwrap()
    .expect("the ray hits the ground");
    assert!(
        children.contains(&hit.entity),
        "the hit names a chunk of the terrain"
    );
    assert!(
        (hit.point.y - -2.0).abs() < 1e-3,
        "the ground's top: {:?}",
        hit.point
    );
    let _ = og_engine_destroy(engine);
}
