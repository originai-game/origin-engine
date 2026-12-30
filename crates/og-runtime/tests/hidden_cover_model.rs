//! A model hidden while its streaming group is not resident is hidden in
//! every path that draws it: og.CoverModel's copies as og.Model's.
use og_render::{RenderScene, RgbaImage};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Assets;
impl Hooks for Assets {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(e.to_string()),
        }
    }
}

/// The scattered copies of the last frame drawn.
struct Scatters(Rc<Cell<usize>>);
impl RenderBackend for Scatters {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.0.set(scene.world.scatters.len());
        Ok(())
    }
    fn texture_uploaded(&self, _: &RenderScene, _: og_render::TextureHandle) -> bool {
        true
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// A scatter's mesh and which individual of how many it is.
type Drawn = (og_render::MeshHandle, [u32; 2]);

/// Every plant of the last frame drawn.
struct Plants(Rc<RefCell<Vec<Drawn>>>);
impl RenderBackend for Plants {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let drawn = scene.world.scatters.iter().filter(|d| d.with.is_none());
        *self.0.borrow_mut() = drawn.map(|d| (d.mesh, d.scatter.individual)).collect();
        Ok(())
    }
    fn texture_uploaded(&self, _: &RenderScene, _: og_render::TextureHandle) -> bool {
        true
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// One instance at (x, 0, z), unturned, of scale 1 and kind 0.
fn instance(x: f32, z: f32) -> Vec<u8> {
    let mut b = Vec::with_capacity(32);
    for p in [x, 0.0, z] {
        b.extend_from_slice(&p.to_le_bytes());
    }
    for q in [0i16, 0, 0, 32767] {
        b.extend_from_slice(&q.to_le_bytes());
    }
    for _ in 0..3 {
        b.extend_from_slice(&og_core::half::f32_to_f16(1.0).to_le_bytes());
    }
    b.extend_from_slice(&[0; 6]);
    b
}

#[test]
fn a_cover_model_whose_group_is_not_resident_draws_no_copies() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("hidden-cover-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let bytes: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let source = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"tree.bin","byteLength":bytes.len()}],
        "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":bytes.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0}], "scenes":[{"nodes":[0]}], "scene":0
    });
    std::fs::write(root.join("assets/tree.bin"), &bytes).unwrap();
    std::fs::write(root.join("assets/tree.gltf"), source.to_string()).unwrap();
    std::fs::write(
        root.join("content/tree.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/tree.gltf'});",
    )
    .unwrap();
    // The renderer uploads the ground's stand-in while the tree waits for
    // the same pack. Repeated uploads must not restart its transcode.
    image::RgbaImage::from_pixel(512, 512, image::Rgba([20, 90, 40, 255]))
        .save(root.join("assets/ground.png"))
        .unwrap();
    std::fs::write(
        root.join("content/ground.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/ground.png'});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{wood:{assets:[ref('base/tree'),ref('base/ground')]}}});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Assets));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(Cell::new(0));
    set_render_backend(engine, Some(Box::new(Scatters(drawn.clone())))).unwrap();
    og_load_texture(engine, "base/ground".into()).unwrap();
    let model = og_load_gltf(engine, "base/tree".into(), None).unwrap();
    let set = og_terrain_create_instances(
        engine,
        &encode(json!([instance(0.0, 0.0), instance(4.0, 0.0)].concat())),
    )
    .unwrap();
    let wood = og_world_spawn(engine, None).unwrap() as f64;
    for (component, fields) in [
        ("og.GroundCover", json!({"instances": set})),
        ("og.CoverModel", json!({"model": model})),
    ] {
        og_world_insert(engine, wood, component.into(), Some(&encode(fields))).unwrap();
    }
    let frames = |n: usize| {
        for _ in 0..n {
            assert!(og_engine_advance(engine, 1).ok);
            assert!(og_engine_frame(engine, 0.0).ok);
        }
        drawn.get()
    };
    assert_eq!(frames(3), 0, "copies drawn with their group not resident");
    assert!(matches!(
        og_stream_status(engine, "wood".into()).unwrap().state,
        wire::StreamState::Unloaded
    ));

    og_stream_request(engine, "wood".into()).unwrap();
    let resident = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        frames(1) > 0
    });
    assert!(resident, "the copies draw once their group is resident");
    for visible in [false, true] {
        og_world_set(
            engine,
            wood,
            "og.GroundCover".into(),
            &encode(json!({"visible": visible})),
        )
        .unwrap();
        assert_eq!(frames(1) > 0, visible, "toggle without reloading the set");
    }
    // The world has no terrain: its last cover to go leaves the picture too.
    og_world_despawn(engine, wood).unwrap();
    assert_eq!(frames(1), 0, "copies drawn of a cover despawned");
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// Ways this could fail: a cover grows only its set's first plant, two of the
/// set draw one mesh, or a copy an instance set placed is dealt another
/// plant than the one the set names.
#[test]
fn a_cover_grows_its_plants_whole_set_and_an_instance_set_its_own_plant() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cover-set-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    for (file, declaration) in [
        (
            "land",
            "terrain({generate:{size:{x:32,y:32},columns:17,rows:17,seed:7,noise:{maxHeight:1,frequency:1}},tile:16,layers:[{color:[0.3,0.6,0.2]}]})",
        ),
        (
            "fern",
            "model({kind:'geometry',desc:{items:[{name:'fern',input:{kind:'plant',desc:{kind:'fern',variants:3}}}]}})",
        ),
    ] {
        std::fs::write(
            root.join(format!("content/{file}.ts")),
            format!("import {{file}} from '@origingame/engine/author';export default file.{declaration};"),
        )
        .unwrap();
    }
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Assets));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(RefCell::new(Vec::new()));
    set_render_backend(engine, Some(Box::new(Plants(drawn.clone())))).unwrap();
    let land = og_terrain_load(engine, "base/land".into()).unwrap().data;
    let fern = og_load_gltf(engine, "base/fern".into(), None).unwrap();
    let set = og_terrain_create_instances(engine, &encode(json!(instance(0.0, 0.0)))).unwrap();
    let spawn = |components: &[(&str, Value)]| {
        let e = og_world_spawn(engine, None).unwrap() as f64;
        for (name, fields) in components {
            og_world_insert(engine, e, (*name).into(), Some(&encode(fields.clone()))).unwrap();
        }
        e
    };
    let model = ("og.CoverModel", json!({"model": fern}));
    spawn(&[("og.Terrain", json!({"data": land}))]);
    let grown = spawn(&[("og.GroundCover", json!({"data": land})), model.clone()]);
    let frame = || {
        for _ in 0..3 {
            assert!(og_engine_advance(engine, 1).ok);
            assert!(og_engine_frame(engine, 0.0).ok);
        }
        drawn.borrow().clone()
    };
    // (A model draws once its textures are prepared, on another thread.)
    let all = (0..1000)
        .map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            frame()
        })
        .find(|drawn| !drawn.is_empty())
        .expect("the cover's plants draw");
    let which: Vec<_> = all.iter().map(|d| d.1).collect();
    assert_eq!(which, [[0, 3], [1, 3], [2, 3]]);
    assert!(all[0].0 != all[1].0 && all[1].0 != all[2].0 && all[0].0 != all[2].0);
    og_world_set(
        engine,
        grown,
        "og.GroundCover".into(),
        &encode(json!({"visible": false})),
    )
    .unwrap();
    spawn(&[("og.GroundCover", json!({"instances": set})), model]);
    assert_eq!(frame(), [(all[0].0, [0, 1])]);
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}
