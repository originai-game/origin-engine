//! Contract tests for full runtime bundle ownership, live-reference blocking,
//! unified teardown across `og.load.texture` + sibling loaders, fresh handles
//! on bundle reopen, and deferred terrain layer-texture protection.

use super::{fetched::Fetched, temp};

use og_runtime::wire::WireValue;
use og_runtime::{
    og_engine_advance, og_engine_create, og_engine_destroy, og_engine_write_resource, og_game_game,
    og_host_begin_bundle, og_load_bundle, og_load_error, og_load_font, og_load_look, og_load_lut,
    og_load_palette, og_load_post, og_load_release, og_load_shader, og_load_sound, og_load_status,
    og_load_texture, og_load_texture_array, og_terrain_load, og_world_despawn, og_world_insert,
    og_world_spawn, set_hooks,
};
use serde_json::{Value, json};
use std::path::Path;
use std::rc::Rc;

fn encode(value: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(value))
}

fn write_png(path: &Path, rgba: [u8; 4]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba(rgba));
    img.save(path).unwrap();
}

fn write_cube_lut(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = "\
LUT_3D_SIZE 2
0.0 0.0 0.0
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 1.0 1.0
";
    std::fs::write(path, text).unwrap();
}

#[test]
fn library_clip_shares_retarget_cache_until_its_source_pack_unloads() {
    use og_runtime::{
        og_anim_library_clip, og_anim_mirror, og_anim_retarget, og_load_animation, og_load_rig,
    };

    let root = temp::TempDir::new("library-clip");
    crate::init_project(&root);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/motion/assets");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content/pack")).unwrap();
    for (name, source) in [
        ("hero", "models/strider"),
        ("library", "anims/humanoid-clips"),
    ] {
        std::fs::copy(
            fixtures.join(format!("{source}.glb")),
            root.join(format!("assets/{name}.glb")),
        )
        .unwrap();
    }
    std::fs::write(root.join("project.ts"), "import {defineProject,ref} from '@origingame/engine/author';export default defineProject({name:'library',id:'library',entry:'src/main.ts',packs:[{id:'pack',include:['base/pack/**'],roots:[ref('base/pack/library')]}]});").unwrap();
    let write = |name: &str, body: &str| {
        std::fs::write(
            root.join(format!("content/{name}.ts")),
            format!("import {{file,ref}} from '@origingame/engine/author';export default {body};"),
        )
        .unwrap()
    };
    write(
        "hero",
        "file.import({kind:'model',source:'assets/hero.glb',animation:{rig:ref('base/rig')}})",
    );
    write("rig", "file.rig({scheme:'mixamo'})");
    write(
        "pack/library",
        "file.import({kind:'model',source:'assets/library.glb'})",
    );
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed":1}))));
    let engine = og_engine_create(game, &encode(json!({"root":root.to_str().unwrap()}))).unwrap();
    // The foot rig reads the model's soles again after the model loaded.
    og_runtime::og_load_gltf(engine, "base/hero".into(), None).unwrap();
    let target = og_load_animation(engine, "base/hero".into())
        .unwrap()
        .skeleton;
    let open = || og_load_bundle(engine, "cooked/delivery/pack".into()).unwrap() as f64;
    let pack = open();
    let select =
        |id: &str| og_anim_library_clip(engine, Some(&encode(json!({"target":target,"id":id}))));
    assert!(select("walk").is_err());
    assert!(select("base/pack/library#missing").is_err());
    let walk = || select("base/pack/library#walk").unwrap();
    let first = walk();
    let src = og_load_animation(engine, "base/pack/library".into()).unwrap();
    let rig = og_load_rig(engine, "base/rig".into()).unwrap();
    let adapt = |source, clip, foot_ik| {
        og_anim_retarget(
            engine,
            Some(&encode(
                json!({"source":source,"clip":clip,"target":target,"targetRig":rig,"footIk":foot_ik}),
            )),
        )
    };
    let clip = src.clips.iter().find(|c| c.name == "walk").unwrap().clip;
    assert_eq!(first, adapt(src.skeleton, clip, true).unwrap());
    let implicit = og_anim_retarget(
        engine,
        Some(&encode(
            json!({"source":src.skeleton,"clip":clip,"target":target}),
        )),
    )
    .unwrap();
    assert_eq!(first, implicit);
    assert_ne!(first.clip, adapt(src.skeleton, clip, false).unwrap().clip);
    let mirror = og_anim_mirror(
        engine,
        Some(&encode(json!({"clip":first.clip,"skeleton":target}))),
    )
    .unwrap();
    let derived = adapt(target, mirror.clip, true).unwrap();
    let player = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        player,
        "og.Skeleton".into(),
        Some(&encode(json!({"asset":target}))),
    )
    .unwrap();
    og_world_insert(
        engine,
        player,
        "og.AnimationPlayer".into(),
        Some(&encode(json!({"clip":derived.clip}))),
    )
    .unwrap();
    assert!(og_engine_advance(engine, 2).ok);
    let snap = og_runtime::og_engine_probe_snapshot(engine).unwrap();
    let advance = || {
        assert!(og_engine_advance(engine, 17).ok);
        og_runtime::og_engine_probe_snapshot(engine).unwrap().hash
    };
    let hash = advance();
    assert!(og_runtime::og_engine_probe_restore(engine, snap.id));
    assert_eq!(walk(), first);
    assert_eq!(advance(), hash);
    og_load_release(engine, pack).unwrap();
    assert!(
        og_load_error(engine, pack)
            .unwrap()
            .contains("og.AnimationPlayer")
    );
    assert_eq!(walk(), first);
    og_world_despawn(engine, player).unwrap();
    og_load_release(engine, pack).unwrap();
    assert!(
        og_load_error(engine, pack)
            .unwrap()
            .contains("was released")
    );
    assert!(adapt(target, derived.clip, true).is_err());
    open();
    let fresh = walk();
    assert_ne!(fresh.clip, first.clip);
    assert_eq!(fresh.duration, first.duration);
    assert_eq!(walk(), fresh);
    assert!(og_engine_destroy(engine));
}

/// A clip whose own skeleton has limbs the engine does not know plays with
/// them still: the log says which, once however many clips are taken, and
/// not of one that a rig leaves out on purpose.
#[test]
fn a_library_clip_warns_of_the_limbs_its_skeleton_is_not_known_to_have() {
    let root = temp::TempDir::new("library-limbs");
    crate::init_project(&root);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/motion/assets");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::copy(
        fixtures.join("models/strider.glb"),
        root.join("assets/hero.glb"),
    )
    .unwrap();
    let mut glb = std::fs::read(fixtures.join("anims/humanoid-clips.glb")).unwrap();
    for (name, unknown) in [(b"hand.L", b"grip.L"), (b"foot.R", b"hoof.R")] {
        let at = glb.windows(6).position(|w| w == name).unwrap();
        glb[at..at + 6].copy_from_slice(unknown);
    }
    std::fs::write(root.join("assets/library.glb"), glb).unwrap();
    for (name, body) in [
        (
            "hero",
            "file.import({kind:'model',source:'assets/hero.glb'})",
        ),
        ("some", "file.rig({scheme:'blender'})"),
        (
            "all",
            "file.rig({scheme:'blender',bones:{leftHand:'grip.L',rightFoot:null}})",
        ),
        (
            "vague",
            "file.import({kind:'model',source:'assets/library.glb',animation:{rig:ref('base/some')}})",
        ),
        (
            "told",
            "file.import({kind:'model',source:'assets/library.glb',animation:{rig:ref('base/all')}})",
        ),
    ] {
        std::fs::write(
            root.join(format!("content/{name}.ts")),
            format!("import {{file,ref}} from '@origingame/engine/author';export default {body};"),
        )
        .unwrap();
    }
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed":1}))));
    let engine = og_engine_create(game, &encode(json!({"root":root.to_str().unwrap()}))).unwrap();
    og_runtime::og_load_gltf(engine, "base/hero".into(), None).unwrap();
    let target = og_runtime::og_load_animation(engine, "base/hero".into())
        .unwrap()
        .skeleton;
    let warned = |ids: &[&str]| {
        for id in ids {
            og_runtime::og_anim_library_clip(
                engine,
                Some(&encode(json!({"target":target,"id":id}))),
            )
            .unwrap();
        }
        let log = og_runtime::og_engine_take_log(engine);
        log.into_iter()
            .filter(|l| l.warning && l.text.starts_with("og.anim:"))
            .map(|l| l.text)
            .collect::<Vec<_>>()
    };
    assert!(warned(&["base/told#walk"]).is_empty());
    let [text] = &warned(&["base/vague#walk", "base/vague#idle"])[..] else {
        panic!("one warning a skeleton");
    };
    for part in ["leftHand, rightFoot ", "'base/vague'", "file.rig"] {
        assert!(text.contains(part), "{text}");
    }
    assert!(og_engine_destroy(engine));
}

#[test]
fn bundle_release_tears_down_textures_sidecars_and_sibling_loaders_and_reopens_fresh() {
    let root = temp::TempDir::new("bundle-release-ownership");
    crate::init_project(&root);

    // Assets placed in a releasable delivery pack `pack`.
    write_png(&root.join("assets/pack/ungrouped.png"), [255, 80, 40, 255]);
    write_png(&root.join("assets/pack/grouped.png"), [40, 200, 255, 255]);
    write_png(&root.join("assets/pack/layer0.png"), [100, 200, 100, 255]);
    write_png(&root.join("assets/pack/layer1.png"), [200, 100, 100, 255]);
    let pcm: Vec<f32> = (0..2400)
        .map(|i| og_core::math::sin(i as f32 * 0.1) * 0.25)
        .collect();
    std::fs::create_dir_all(root.join("assets/pack")).unwrap();
    std::fs::write(
        root.join("assets/pack/blip.wav"),
        og_audio::wav(&pcm, 1, 48_000),
    )
    .unwrap();
    std::fs::write(
        root.join("assets/pack/pal.hex"),
        "ff0000\n00ff00\n0000ff\nffffff\n",
    )
    .unwrap();
    write_cube_lut(&root.join("assets/pack/grade.cube"));
    let font_src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/ui-text/assets/fonts/Inter-Display.ttf");
    std::fs::copy(&font_src, root.join("assets/pack/ui.ttf")).unwrap();

    std::fs::create_dir_all(root.join("content/pack")).unwrap();
    let write_ts = |rel: &str, body: &str| {
        std::fs::write(
            root.join("content/pack").join(rel),
            format!("import {{file,ref}} from '@origingame/engine/author';export default {body};"),
        )
        .unwrap();
    };
    // Ungrouped texture with a #normal sidecar!
    write_ts(
        "ungrouped.ts",
        "file.import({kind:'texture',source:'assets/pack/ungrouped.png',normal:{kind:'auto'}})",
    );
    write_ts(
        "grouped.ts",
        "file.import({kind:'texture',source:'assets/pack/grouped.png'})",
    );
    // Scene placing `grouped` in a streaming group so og.load.texture makes a placeholder before upgrade().
    write_ts(
        "stream_scene.ts",
        "file.scene({streams:{lazy:{assets:[ref('base/pack/grouped')]}}})",
    );
    write_ts(
        "arr.ts",
        "file['texture-array']({layers:['assets/pack/layer0.png','assets/pack/layer1.png']})",
    );
    write_ts(
        "blip.ts",
        "file.import({kind:'sound',source:'assets/pack/blip.wav'})",
    );
    write_ts(
        "ui_font.ts",
        "file.import({kind:'font',source:'assets/pack/ui.ttf'})",
    );
    write_ts(
        "post.ts",
        "file.post({code:'fn post(f: PostInput, p: Params) -> vec4<f32> { return previous(f.uv); }'})",
    );
    write_ts(
        "shader.ts",
        "file.shader({mode:{kind:'sprite'},code:'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c; }'})",
    );
    write_ts("look.ts", "file.look({extends:['cinematic']})");

    std::fs::write(
        root.join("project.ts"),
        "import {defineProject,ref} from '@origingame/engine/author';\
         export default defineProject({\
           name:'bundle-release',\
           id:'bundle-release',\
           entry:'src/main.ts',\
           publish:{keep:['base/pack/ui_font']},\
           packs:[{\
             id:'pack',\
             include:['base/pack/**','pack/**'],\
             roots:[\
               ref('base/pack/ungrouped'),\
               ref('base/pack/stream_scene'),\
               ref('base/pack/arr'),\
               ref('base/pack/blip'),\
               ref('base/pack/ui_font'),\
               ref('base/pack/post'),\
               ref('base/pack/shader'),\
               ref('base/pack/look'),\
             ]\
           }]\
         });",
    )
    .unwrap();

    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
    let engine =
        og_engine_create(game, &encode(json!({ "root": root.to_str().unwrap() }))).unwrap();

    // Open pack and load every asset type.
    let pack1 = og_load_bundle(engine, "cooked/delivery/pack".into()).unwrap() as f64;
    assert_eq!(og_load_status(engine, pack1), "ready");

    let tex1 = og_load_texture(engine, "base/pack/ungrouped".into()).unwrap();
    let grouped1 = og_load_texture(engine, "base/pack/grouped".into()).unwrap();
    let arr1 = og_load_texture_array(engine, "base/pack/arr".into())
        .unwrap()
        .array;
    let sound1 = og_load_sound(engine, "base/pack/blip".into()).unwrap();
    let font1 = og_load_font(engine, "base/pack/ui_font".into()).unwrap();
    let post1 = og_load_post(engine, "base/pack/post".into()).unwrap();
    let shader1 = og_load_shader(engine, "base/pack/shader".into()).unwrap();
    let pal1 = og_load_palette(engine, "pack/pal.hex".into()).unwrap();
    let lut1 = og_load_lut(engine, "pack/grade.cube".into()).unwrap();
    let look1 = og_load_look(engine, "base/pack/look".into()).unwrap();

    // 1. Live ECS Texture reference must BLOCK bundle release!
    let sprite = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        sprite,
        "og.Transform".into(),
        Some(&encode(json!({}))),
    )
    .unwrap();
    og_world_insert(
        engine,
        sprite,
        "og.Sprite".into(),
        Some(&encode(json!({ "texture": tex1 as f64 }))),
    )
    .unwrap();
    og_load_release(engine, pack1).unwrap();
    assert!(
        og_load_error(engine, pack1)
            .expect("live Texture reference must refuse bundle release")
            .contains("og.Sprite"),
        "expected og.Sprite refusal"
    );
    og_world_despawn(engine, sprite).unwrap();

    // 2. Live ECS PostEffects (lut + custom post) reference must BLOCK bundle release!
    og_engine_write_resource(
        engine,
        "og.PostEffects".into(),
        &encode(json!({ "lut": lut1 as f64, "custom": [post1 as f64] })),
    )
    .unwrap();
    og_load_release(engine, pack1).unwrap();
    assert!(
        og_load_error(engine, pack1)
            .expect("live PostEffects reference must refuse bundle release")
            .contains("og.PostEffects"),
        "expected og.PostEffects refusal"
    );
    og_engine_write_resource(
        engine,
        "og.PostEffects".into(),
        &encode(json!({ "lut": 0.0, "custom": [] })),
    )
    .unwrap();

    // 3. Live ECS AudioSource (sound) reference must BLOCK bundle release!
    let speaker = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        speaker,
        "og.AudioSource".into(),
        Some(&encode(json!({ "sound": sound1 as f64 }))),
    )
    .unwrap();
    og_load_release(engine, pack1).unwrap();
    assert!(
        og_load_error(engine, pack1)
            .expect("live AudioSource reference must refuse bundle release")
            .contains("og.AudioSource"),
        "expected og.AudioSource refusal"
    );
    og_world_despawn(engine, speaker).unwrap();

    // 4. With all references cleared, release succeeds!
    og_load_release(engine, pack1).unwrap();
    let err = og_load_error(engine, pack1).unwrap_or_default();
    assert!(
        err.contains("was released"),
        "expected pack1 to be released, got status={} err={err}",
        og_load_status(engine, pack1)
    );

    // 5. Reopen pack and reload every asset: EVERY handle must be fresh!
    let pack2 = og_load_bundle(engine, "cooked/delivery/pack".into()).unwrap() as f64;
    // The files its first loads let go of are fetched again.
    assert!(og_engine_advance(engine, 1).ok);
    assert_eq!(og_load_status(engine, pack2), "ready");

    let tex2 = og_load_texture(engine, "base/pack/ungrouped".into()).unwrap();
    let grouped2 = og_load_texture(engine, "base/pack/grouped".into()).unwrap();
    let arr2 = og_load_texture_array(engine, "base/pack/arr".into())
        .unwrap()
        .array;
    let sound2 = og_load_sound(engine, "base/pack/blip".into()).unwrap();
    let font2 = og_load_font(engine, "base/pack/ui_font".into()).unwrap();
    let post2 = og_load_post(engine, "base/pack/post".into()).unwrap();
    let shader2 = og_load_shader(engine, "base/pack/shader".into()).unwrap();
    let pal2 = og_load_palette(engine, "pack/pal.hex".into()).unwrap();
    let lut2 = og_load_lut(engine, "pack/grade.cube".into()).unwrap();
    let look2 = og_load_look(engine, "base/pack/look".into()).unwrap();

    assert_ne!(
        tex2, tex1,
        "ungrouped texture must reopen with fresh handle"
    );
    assert_ne!(
        grouped2, grouped1,
        "grouped texture placeholder must reopen with fresh handle"
    );
    assert_ne!(arr2, arr1, "textureArray must reopen with fresh handle");
    assert_ne!(sound2, sound1, "sound must reopen with fresh handle");
    assert_ne!(font2, font1, "font must reopen with fresh handle");
    assert_ne!(post2, post1, "post must reopen with fresh handle");
    assert_ne!(shader2, shader1, "shader must reopen with fresh handle");
    assert_ne!(pal2, pal1, "palette must reopen with fresh handle");
    assert_ne!(lut2, lut1, "lut must reopen with fresh handle");
    assert_ne!(look2, look1, "look must reopen with fresh handle");

    assert!(og_engine_destroy(engine));
}

#[test]
fn live_terrain_defers_releasing_its_layer_textures_until_despawned() {
    let root = temp::TempDir::new("bundle-release-terrain-defer");
    crate::init_project(&root);

    write_png(&root.join("assets/land/grass.png"), [60, 170, 60, 255]);
    std::fs::create_dir_all(root.join("content/land")).unwrap();
    std::fs::write(
        root.join("content/land/grass.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/land/grass.png'});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/land/hill.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.terrain({generate:{size:{x:16,y:16},columns:17,rows:17,seed:1,noise:{minHeight:0,maxHeight:4,octaves:2,frequency:1,gain:0.5}},layers:[{albedo:ref('base/land/grass')}]});",
    )
    .unwrap();
    std::fs::write(
        root.join("project.ts"),
        "import {defineProject,ref} from '@origingame/engine/author';\
         export default defineProject({\
           name:'terrain-defer',\
           id:'terrain-defer',\
           entry:'src/main.ts',\
           packs:[{\
             id:'land',\
             include:['base/land/**'],\
             roots:[ref('base/land/hill')]\
           }]\
         });",
    )
    .unwrap();

    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({ "seed": 1 }))));
    let engine =
        og_engine_create(game, &encode(json!({ "root": root.to_str().unwrap() }))).unwrap();

    let pack1 = og_load_bundle(engine, "cooked/delivery/land".into()).unwrap() as f64;
    assert_eq!(og_load_status(engine, pack1), "ready");

    // Loading the terrain loads its layer texture `base/land/grass` from `pack1`.
    let terrain = og_terrain_load(engine, "base/land/hill".into()).unwrap();
    let grass_before = og_load_texture(engine, "base/land/grass".into()).unwrap();

    // Spawn a live `og.Terrain` entity referencing the terrain.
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
        "og.Terrain".into(),
        Some(&encode(json!({ "data": terrain.data as f64 }))),
    )
    .unwrap();
    assert!(og_engine_advance(engine, 1).ok);

    // Release the bundle while `og.Terrain` is STILL LIVE.
    // `close_bundle` runs BEFORE `free_released`: it MUST NOT destroy the live terrain's layer texture!
    og_load_release(engine, pack1).unwrap();
    assert!(
        og_load_error(engine, pack1)
            .unwrap_or_default()
            .contains("was released")
    );
    assert!(og_engine_advance(engine, 1).ok);

    // Because terrain is still live, `base/land/grass` must STILL be present under the exact same handle!
    let grass_while_live = og_load_texture(engine, "base/land/grass".into()).unwrap();
    assert_eq!(
        grass_while_live, grass_before,
        "close_bundle must NOT prematurely destroy a live terrain's layer texture"
    );

    // Now despawn the terrain entity and advance a tick: `free_released` frees the terrain
    // and removes its layer texture via the shared `remove_texture_entry` helper.
    og_world_despawn(engine, entity).unwrap();
    assert!(og_engine_advance(engine, 1).ok);

    // After terrain teardown, `base/land/grass` is no longer in `by_path` and the bundle is closed,
    // so loading it before reopening fails; reopening the pack returns a FRESH handle!
    assert!(
        og_load_texture(engine, "base/land/grass".into()).is_err(),
        "layer texture must be pruned once terrain is freed"
    );
    let pack2 = og_load_bundle(engine, "cooked/delivery/land".into()).unwrap() as f64;
    // (A file the engine took and let go of is fetched again, some ticks later.)
    for _ in 0..8 {
        if og_load_status(engine, pack2) == "ready" {
            break;
        }
        assert!(og_engine_advance(engine, 1).ok);
    }
    assert_eq!(og_load_status(engine, pack2), "ready");
    let grass_after_reopen = og_load_texture(engine, "base/land/grass".into()).unwrap();
    assert_ne!(
        grass_after_reopen, grass_before,
        "reopening after terrain teardown must return a fresh texture handle"
    );

    assert!(og_engine_destroy(engine));
}
