//! An image the models of one streaming group each embed is in the group's
//! pack once, and the group's models draw from one copy of it, however often
//! the group loads.
use og_render::{RenderScene, RgbaImage};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::Cell;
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

/// The textures of the last frame's scene.
struct Textures(Rc<Cell<usize>>);
impl RenderBackend for Textures {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.0.set(scene.texture_count());
        Ok(())
    }
    fn texture_uploaded(&self, _: &RenderScene, _: og_render::TextureHandle) -> bool {
        true
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn a_groups_models_that_embed_one_image_share_one_texture() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("stream-shared-textures-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    // A textured triangle: three positions, then three texture coordinates.
    let bytes: Vec<u8> = [
        0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
    ]
    .iter()
    .flat_map(|f| f.to_le_bytes())
    .collect();
    let stone = image::RgbaImage::from_fn(64, 64, |x, y| {
        image::Rgba([(x * 4) as u8, (y * 4) as u8, 90, 255])
    });
    // Each kit piece carries its own copy of the atlas, as an exported kit's do.
    for piece in ["wall", "tower"] {
        let source = json!({
            "asset":{"version":"2.0"},
            "buffers":[{"uri":format!("{piece}.bin"),"byteLength":bytes.len()}],
            "bufferViews":[
                {"buffer":0,"byteOffset":0,"byteLength":36},
                {"buffer":0,"byteOffset":36,"byteLength":24}
            ],
            "accessors":[
                {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}
            ],
            "images":[{"uri":format!("{piece}.png")}],
            "textures":[{"source":0}],
            "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0}]}],
            "nodes":[{"mesh":0}], "scenes":[{"nodes":[0]}], "scene":0
        });
        std::fs::write(root.join(format!("assets/{piece}.bin")), &bytes).unwrap();
        stone
            .save(root.join(format!("assets/{piece}.png")))
            .unwrap();
        std::fs::write(
            root.join(format!("assets/{piece}.gltf")),
            source.to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join(format!("content/{piece}.ts")),
            format!("import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/{piece}.gltf'}});"),
        )
        .unwrap();
    }
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{keep:{assets:[ref('base/wall'),ref('base/tower')]}}});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let packed: std::collections::BTreeSet<_> = cooked
        .assets
        .iter()
        .filter(|a| a.kind == "model")
        .flat_map(|a| &a.outputs)
        .filter(|o| o.ty == "og.Texture")
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(packed.len(), 1, "one texture for both models: {packed:?}");

    set_hooks(Rc::new(Assets));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let textures = Rc::new(Cell::new(0));
    set_render_backend(engine, Some(Box::new(Textures(textures.clone())))).unwrap();
    for piece in ["base/wall", "base/tower"] {
        let model = og_load_gltf(engine, piece.into(), None).unwrap();
        og_world_instantiate(engine, model as f64, None).unwrap();
    }
    let frames = |n: usize| {
        for _ in 0..n {
            assert!(og_engine_advance(engine, 1).ok);
            assert!(og_engine_frame(engine, 0.0).ok);
        }
        textures.get()
    };
    let state = || og_stream_status(engine, "keep".into()).unwrap().state;
    let before = frames(3);
    for load in 0..2 {
        og_stream_request(engine, "keep".into()).unwrap();
        let placed = (0..400).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            frames(1) > before && matches!(state(), wire::StreamState::Resident)
        });
        assert!(placed, "load {load}: the group's texture is put in place");
        assert_eq!(
            frames(20),
            before + 1,
            "load {load}: both models draw from one texture"
        );
        og_stream_release(engine, "keep".into()).unwrap();
        frames(3);
        assert!(matches!(state(), wire::StreamState::Unloaded));
    }
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}
