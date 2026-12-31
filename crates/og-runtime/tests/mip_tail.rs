//! A model's streamed texture put back to its mip tail draws the texture
//! small, never the grey stand-in the model held while the tail was decoded.
//! Nor does a display whose uploads are paced show a model's stand-ins: the
//! model waits unseen until its textures are on the GPU.
use og_render::{RenderScene, RgbaImage, TextureHandle};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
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

/// The width of the last material's colour texture in the last frame (0: a
/// stand-in).
struct Width(Rc<Cell<u32>>);
impl RenderBackend for Width {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let map = scene
            .material_handles()
            .filter_map(|m| scene.standard_material(m))
            .filter_map(|m| TextureHandle::from_slot(m.map))
            .last();
        self.0.set(
            map.and_then(|t| scene.texture_upload(t))
                .map_or(0, |u| u.desc.width),
        );
        Ok(())
    }
    fn texture_uploaded(&self, _: &RenderScene, _: TextureHandle) -> bool {
        false
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// A model of one triangle for each of `count` textures of its own.
pub(crate) fn write_model(root: &std::path::Path, name: &str, count: u32, options: &str) {
    let bytes: Vec<u8> = [
        0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
    ]
    .iter()
    .flat_map(|f| f.to_le_bytes())
    .collect();
    std::fs::write(root.join(format!("assets/{name}.bin")), &bytes).unwrap();
    for i in 0..count {
        image::RgbaImage::from_fn(1024, 1024, |x, y| {
            image::Rgba([(x / 4) as u8, (y / 4) as u8, (i * 20) as u8, 255])
        })
        .save(root.join(format!("assets/{name}{i}.png")))
        .unwrap();
    }
    let each = |f: &dyn Fn(u32) -> Value| (0..count).map(f).collect::<Vec<_>>();
    let source = json!({
        "asset":{"version":"2.0"},
        "buffers":[{"uri":format!("{name}.bin"),"byteLength":bytes.len()}],
        "bufferViews":[
            {"buffer":0,"byteOffset":0,"byteLength":36},
            {"buffer":0,"byteOffset":36,"byteLength":24}
        ],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}
        ],
        "images":each(&|i| json!({"uri":format!("{name}{i}.png")})),
        "textures":each(&|i| json!({"source":i})),
        "materials":each(&|i| json!({"pbrMetallicRoughness":{"baseColorTexture":{"index":i}}})),
        "meshes":[{"primitives":each(&|i| json!({"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":i}))}],
        "nodes":[{"mesh":0}], "scenes":[{"nodes":[0]}], "scene":0
    });
    std::fs::write(root.join(format!("assets/{name}.gltf")), source.to_string()).unwrap();
    std::fs::write(
        root.join(format!("content/{name}.ts")),
        format!("import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/{name}.gltf'{options}}});"),
    )
    .unwrap();
}

#[test]
fn an_evicted_texture_draws_its_tail_not_the_stand_in_it_loaded_behind() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("mip-tail-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    // The crowd's textures keep the decoders busy while the coat's waits.
    write_model(&root, "crowd", 12, "");
    write_model(&root, "coat", 1, ",streamTextures:true");
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    set_hooks(Rc::new(Assets));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let width = Rc::new(Cell::new(u32::MAX));
    set_render_backend(engine, Some(Box::new(Width(width.clone())))).unwrap();
    for name in ["base/crowd", "base/coat"] {
        let model = og_load_gltf(engine, name.into(), None).unwrap();
        og_world_instantiate(engine, model as f64, None).unwrap();
    }
    assert!(og_engine_frame(engine, 0.0).ok);
    assert_eq!(width.get(), 0, "the first frame is drawn before the decode");
    // Frames until the texture is drawn this wide.
    let drawn = |wide: u32| {
        (0..2000).any(|_| {
            assert!(og_engine_advance(engine, 1).ok);
            assert!(og_engine_frame(engine, 0.0).ok);
            std::thread::sleep(std::time::Duration::from_millis(2));
            width.get() == wide
        })
    };
    assert!(drawn(256), "its tail once decoded, not {}", width.get());
    og_commands_schedule(engine, "mip_stream:resident".into()).unwrap();
    assert!(drawn(1024), "whole in resident mode, not {}", width.get());
    og_commands_schedule(engine, "mip_stream:stream:0".into()).unwrap();
    assert!(drawn(256), "the tail within no budget, not {}", width.get());
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// A display of paced uploads: `behind`, none of the scene's textures is on
/// its GPU; `None`, models do not wait for them. `shown`: how much the last
/// frame drew of each instance. `busy`: it passes frames over, its last still
/// being read back. `compiling`: the pipelines of what it holds are not made.
#[derive(Clone, Default)]
struct Paced {
    behind: Rc<Cell<Option<bool>>>,
    shown: Rc<RefCell<Vec<f32>>>,
    busy: Rc<Cell<bool>>,
    compiling: Rc<Cell<bool>>,
    drawn: u64,
}
impl RenderBackend for Paced {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn history(&self) -> Option<(u64, u64)> {
        Some((self.drawn, 0))
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        if self.busy.get() {
            return Ok(());
        }
        self.drawn += 1;
        let reveals = scene.objects.instances.iter().map(|i| i.fx.reveal);
        self.shown.replace(reveals.collect());
        Ok(())
    }
    fn frame_stats(&self) -> og_render::FrameStats {
        og_render::FrameStats {
            compiling_ahead: self.compiling.get(),
            ..Default::default()
        }
    }
    fn textures_awaited(&self, scene: &RenderScene) -> Option<HashSet<TextureHandle>> {
        let all = || {
            (scene.material_handles())
                .flat_map(|m| scene.material_textures(m))
                .collect()
        };
        self.behind
            .get()
            .map(|b| if b { all() } else { HashSet::new() })
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn a_model_waits_unseen_for_its_textures_uploads() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("paced-uploads-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let names = ["native", "late", "quick", "never"];
    for name in names {
        write_model(&root, name, 1, "");
    }
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    set_hooks(Rc::new(Assets));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let display = Paced::default();
    set_render_backend(engine, Some(Box::new(display.clone()))).unwrap();
    let now = Cell::new(1000.0);
    // The seconds of frames at 50 Hz, and what the last drew of the newest.
    let frames = |count: u32| {
        for _ in 0..count {
            now.set(now.get() + 20.0);
            let answer = og_present_frame(engine, now.get());
            assert!(answer.ok, "{answer:?}");
        }
        display.shown.borrow().last().copied()
    };
    let load = |name: &str| {
        let model = og_load_gltf(engine, format!("base/{name}"), None).unwrap() as f64;
        // Decoded, which hides a model on its own account.
        for _ in 0..2000 {
            frames(1);
            if og_loading_idle(engine) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(og_loading_idle(engine), "{name} is never decoded");
        model
    };
    let place = |model: f64| og_world_instantiate(engine, model, None).unwrap();

    place(load("native"));
    assert_eq!(frames(1), Some(1.0), "waits where models do not");

    display.behind.set(Some(true));
    let late = load("late");
    // Not drawn, it has not waited yet, however long it was loaded.
    frames(150);
    place(late);
    for _ in 0..50 {
        assert_eq!(frames(1), Some(0.0), "drawn with its stand-ins");
        assert_eq!(display.shown.borrow().len(), 2, "not in the scene");
        assert!(og_loading_idle(engine), "loading waits for the upload");
    }
    display.compiling.set(true);
    frames(1);
    display.behind.set(Some(false));
    assert_eq!(frames(20), Some(0.0), "fades in before it can be drawn");
    display.compiling.set(false);
    frames(1);
    let part = frames(10).unwrap();
    assert!(
        (0.2..0.8).contains(&part),
        "fades in over 0.4 s, not {part}"
    );
    assert_eq!(frames(15), Some(1.0));
    // Its material's textures behind again (one it was given in play).
    display.behind.set(Some(true));
    frames(5);
    assert_eq!(*display.shown.borrow(), [1.0, 1.0], "a shown model left");

    let quick = load("quick");
    place(quick);
    assert_eq!(frames(1), Some(0.0));
    display.behind.set(Some(false));
    assert_eq!(frames(1), Some(1.0), "fades in for a wait of one frame");

    display.behind.set(Some(true));
    let never = load("never");
    place(never);
    assert_eq!(frames(1), Some(0.0));
    // Nothing is uploaded while no frame is drawn, so none of it is waiting.
    display.busy.set(true);
    frames(150);
    display.busy.set(false);
    assert_eq!(frames(90), Some(0.0), "gave up before 2 s");
    assert_eq!(frames(35), Some(1.0), "never drawn");

    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}
