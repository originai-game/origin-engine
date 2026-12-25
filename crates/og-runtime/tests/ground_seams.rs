//! What og.Mesh.seam and og.Model.seam blend into the ground: what stands, and nothing that
//! moves by itself or has moved, unless the game says otherwise; and which of them run into each
//! other where they touch.

use super::temp;

use og_render::{FrameStats, RenderScene, RgbaImage};
use og_runtime::wire::{WireValue, encode_value};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame, og_game_game,
    og_host_begin_bundle, og_load_gltf, og_render_box_geometry, og_render_buffer_geometry,
    og_render_rock_geometry, og_render_standard_material, og_terrain_load, og_world_despawn,
    og_world_get_tick, og_world_insert, og_world_set, og_world_spawn, set_hooks,
    set_render_backend,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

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

/// The last frame's seam (or join) of each instance, by the metre of x it stands at.
type Drawn = Rc<RefCell<BTreeMap<i32, u8>>>;

struct Seen(Drawn, Drawn, FrameStats);

impl RenderBackend for Seen {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.2.frame += 1;
        let at = |i: &og_render::Instance| i.transform.w_axis.x.round() as i32;
        let all = &scene.objects.instances;
        *self.0.borrow_mut() = all.iter().map(|i| (at(i), i.fx.seam)).collect();
        *self.1.borrow_mut() = all.iter().map(|i| (at(i), i.fx.join)).collect();
        Ok(())
    }
    fn frame_stats(&self) -> FrameStats {
        self.2
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

fn frames(engine: u32, ticks: u32) {
    let goal = og_world_get_tick(engine) + ticks;
    while og_world_get_tick(engine) < goal {
        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
    }
}

#[test]
fn what_stands_blends_into_the_ground_and_what_moves_does_not() {
    let root = temp::TempDir::new("ground-seams");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/land.ts"),
        "import {file} from '@origingame/engine/author';export default file.terrain({generate:{size:{x:64,y:64},columns:33,rows:33,seed:7,noise:{maxHeight:0.01,frequency:1,octaves:1}},tile:16,layers:[{color:[0.3,0.6,0.2]}]});",
    )
    .unwrap();
    let corners: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let sail = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"sail.bin","byteLength":corners.len()}],
        "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":corners.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0}], "scenes":[{"nodes":[0]}], "scene":0
    });
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("assets/sail.bin"), &corners).unwrap();
    std::fs::write(root.join("assets/sail.gltf"), sail.to_string()).unwrap();
    std::fs::write(
        root.join("content/sail.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/sail.gltf'});",
    )
    .unwrap();
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root.to_str().unwrap() }))).unwrap();
    let (drawn, joined) = (Drawn::default(), Drawn::default());
    let seen = Seen(drawn.clone(), joined.clone(), FrameStats::default());
    set_render_backend(engine, Some(Box::new(seen))).unwrap();

    let data = og_terrain_load(engine, "base/land".into()).unwrap().data as f64;
    let geometry = |d: Value| og_render_box_geometry(engine, Some(&wire(d))).unwrap() as f64;
    let (wall, kerb) = (
        geometry(json!({ "width": 1, "height": 2, "depth": 1 })),
        geometry(json!({ "width": 1, "height": 0.2, "depth": 1 })),
    );
    let material = |d: Value| og_render_standard_material(engine, Some(&wire(d))).unwrap() as f64;
    let (stone, glass) = (
        material(json!({ "seamWidth": 0.2 })),
        material(json!({ "seamWidth": 0.2, "transparent": true })),
    );
    let put = |x: f64, y: f64, parts: &[(&str, Value)]| {
        let at = json!({ "position": { "x": x, "y": y, "z": 0 } });
        let e = og_world_spawn(engine, Some(&wire(at))).unwrap() as f64;
        for (name, v) in parts {
            og_world_insert(engine, e, name.to_string(), Some(&wire(v.clone()))).unwrap();
        }
        e
    };
    let spawn = |x: f64, parts: &[(&str, Value)]| put(x, 0.0, parts);
    let mesh = |seam: &str| {
        (
            "og.Mesh",
            json!({ "geometry": wall, "material": stone, "seam": seam }),
        )
    };
    let body = |kind: &str| ("og.RigidBody", json!({ "kind": kind, "gravityScale": 0 }));
    // Without a ground: what the game says joins does, and a rock that keeps still.
    let size = json!({ "size": { "x": 3, "y": 3, "z": 3 } });
    let rock = og_render_rock_geometry(engine, Some(&wire(size))).unwrap() as f64;
    let rock = |seam: &str| {
        (
            "og.Mesh",
            json!({ "geometry": rock, "material": stone, "seam": seam }),
        )
    };
    // Triangles the game says are rock (a slab of og.procgen.landscape says so itself).
    let block = |joins: bool| {
        let d = json!({
            "positions": [0, 0, 0, 0, 2, 0, 2, 0, 0], "indices": [0, 1, 2], "physics": false,
            "joins": joins,
        });
        let geometry = og_render_buffer_geometry(engine, Some(wire(d))).unwrap() as f64;
        (
            "og.Mesh",
            json!({ "geometry": geometry, "material": stone }),
        )
    };
    let loose = [
        spawn(20.0, &[mesh("join")]),
        spawn(21.0, &[rock("auto")]),
        spawn(22.0, &[rock("off")]),
        spawn(23.0, &[rock("auto"), body("kinematic")]),
        spawn(24.0, &[mesh("auto")]),
        spawn(25.0, &[block(true)]),
        spawn(26.0, &[block(false)]),
    ];
    frames(engine, 1);
    let joins = BTreeMap::from([
        (20, 7),
        (21, 7),
        (22, 0),
        (23, 0),
        (24, 0),
        (25, 7),
        (26, 0),
    ]);
    assert_eq!(*joined.borrow(), joins);
    assert!(drawn.borrow().values().all(|&s| s == 0));
    let at = json!({ "position": { "x": 20, "y": 0, "z": 1 } });
    og_world_set(engine, loose[0], "og.Transform".into(), &wire(at)).unwrap();
    frames(engine, 40);
    assert_eq!(joined.borrow()[&20], 0, "it moved");
    for e in loose {
        og_world_despawn(engine, e).unwrap();
    }

    spawn(0.0, &[("og.Terrain", json!({ "data": data }))]);
    spawn(1.0, &[mesh("auto")]);
    spawn(2.0, &[mesh("off")]);
    let cut = |g: f64, m: f64| ("og.Mesh", json!({ "geometry": g, "material": m }));
    spawn(3.0, &[cut(kerb, stone)]);
    spawn(4.0, &[cut(wall, glass)]);
    // On a body that moves by itself, itself and what it carries.
    let cart = spawn(5.0, &[mesh("auto"), body("kinematic")]);
    spawn(
        1.0,
        &[mesh("auto"), ("og.Parent", json!({ "entity": cart }))],
    );
    spawn(7.0, &[mesh("auto"), body("fixed")]);
    // A door and a boulder the game moves later.
    let door = spawn(8.0, &[mesh("auto")]);
    let boulder = spawn(9.0, &[mesh("on")]);
    // Models of the default seam width, 0.15 m, a metre tall.
    let sail = og_load_gltf(engine, "base/sail".into(), None).unwrap() as f64;
    spawn(10.0, &[("og.Model", json!({ "asset": sail }))]);
    spawn(
        11.0,
        &[("og.Model", json!({ "asset": sail, "seam": "off" }))],
    );
    // Sunk to 2 cm of its 2 m, as gravel over a slope is: it lies on the ground, unless the
    // game says it blends.
    put(12.0, -0.98, &[mesh("auto")]);
    put(13.0, -0.98, &[mesh("on")]);
    // The first frame drawn has them: looks that change under every instance are drawn afresh.
    frames(engine, 1);
    // The kerb rises 0.1 m: a quarter of that is an eighth of its material's width.
    let still = [
        (1, 15),
        (2, 0),
        (3, 2),
        (4, 0),
        (5, 0),
        (6, 0),
        (7, 15),
        (8, 15),
        (9, 15),
        (10, 15),
        (11, 0),
        (12, 0),
        (13, 15),
    ];
    assert_eq!(*drawn.borrow(), BTreeMap::from(still));
    frames(engine, 20);
    assert_eq!(*drawn.borrow(), BTreeMap::from(still));

    let place = |e: f64, z: f64| {
        let x = if e == door { 8.0 } else { 9.0 };
        let at = json!({ "position": { "x": x, "y": 0, "z": z } });
        og_world_set(engine, e, "og.Transform".into(), &wire(at)).unwrap();
    };
    place(door, 1.0);
    place(boulder, 1.0);
    frames(engine, 10);
    let fading = drawn.borrow()[&8];
    assert!(
        (1..15).contains(&fading),
        "it fades, it does not pop: {fading}"
    );
    frames(engine, 30);
    assert_eq!((drawn.borrow()[&8], drawn.borrow()[&9]), (0, 15));
    place(door, 0.0);
    frames(engine, 40);
    assert_eq!(drawn.borrow()[&8], 0, "back where it stood, it stays hard");
    assert_eq!(drawn.borrow()[&1], 15);
}
