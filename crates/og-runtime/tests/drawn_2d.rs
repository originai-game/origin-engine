//! What a 2D frame draws, the probe knows: an og.Skeleton2D, an
//! og.Tilemap, an og.Vfx, an og.Rope and an og.Fluid2D each answer in
//! `dump_drawn` from the frame drawn (here a renderer whose cull keeps
//! everything), and each shows in the id pass, so
//! `expect:entity:<id>:within` finds its pixels in the frame.
//!
//! Ways this could fail: extraction makes a drawable without saying whose
//! it is (`DrawIds`), or the cull record's owners leave a kind out
//! (`CullIds`), or the id pass does not draw a kind. Broken before this
//! test: a 2D skeleton was in neither, a composed effect was in neither
//! (its particle systems carry its elements' ids, not its entity), and a
//! tilemap, a fluid and a rope read `untracked` and showed no pixel.

use og_render::{CullRecord, Culled, FrameStats, RenderScene, RgbaImage};
use og_runtime::wire::{DumpResult, ExpectStatus, ToJson};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame, og_engine_probe_dump,
    og_engine_probe_expect, og_engine_write_resource, og_game_game, og_host_begin_bundle,
    og_load_rig2d, og_load_tilemap, og_load_vfx, og_vfx_spawn, og_world_get_tick, og_world_insert,
    og_world_spawn, set_hooks, set_render_backend,
};
use serde_json::{Value, json};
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

/// A renderer whose cull keeps every drawable of the frame it drew.
#[derive(Default)]
struct KeepsAll {
    stats: FrameStats,
    record: Option<CullRecord>,
}

impl RenderBackend for KeepsAll {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.stats.frame += 1;
        let all = |n: usize| vec![Culled::Drawn; n];
        self.record = Some(CullRecord {
            frame: self.stats.frame,
            instances: all(scene.objects.instances.len()),
            skinned: all(scene.objects.skinned_instances.len()),
            sprites: all(scene.sprite.sprites.len()),
            tile_layers: all(scene.sprite.tile_layers.len()),
        });
        Ok(())
    }
    fn frame_stats(&self) -> FrameStats {
        self.stats
    }
    fn cull_record(&mut self) -> Option<CullRecord> {
        self.record.clone()
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
}

fn write(root: &std::path::Path, path: &str, text: &str) {
    let p = root.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(
        p,
        format!("import {{file,ref}} from '@origingame/engine/author';\nexport default {text};\n"),
    )
    .unwrap();
}

/// A project with a one-stone rig, a tilemap and a burst of sparks.
fn project(root: &std::path::Path) {
    crate::init_project(root);
    let png = root.join("assets/stone.png");
    std::fs::create_dir_all(png.parent().unwrap()).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([120, 140, 90, 255]))
        .save(&png)
        .unwrap();
    write(
        root,
        "content/stone.ts",
        "file.import({kind:'texture',source:'assets/stone.png',usage:'pixel'})",
    );
    write(
        root,
        "content/golem.ts",
        "file.rig2d({texture:ref('base/stone'),unit:16,filter:'nearest',rig:{
         bones:[{name:'root',at:[0,0]}],
         slots:[{name:'body',bone:'root',attachment:'body'}],
         attachments:{body:{kind:'region',slot:'body',rect:[0,0,16,16]}},
         clips:[{name:'idle',duration:1,looping:true,bones:[]}]}})",
    );
    write(
        root,
        "content/set.ts",
        "file.tileset({texture:ref('base/stone'),tileWidth:16,tileHeight:16,columns:1,rows:1,filter:'nearest'})",
    );
    write(
        root,
        "content/map.ts",
        "file.tilemap({width:3,height:2,tileWidth:16,tileHeight:16,unit:16,tilesets:[ref('base/set')],
         layers:[{name:'ground',tileset:0,cells:[1,1,1, 1,1,1]}]})",
    );
    write(
        root,
        "content/sparks.ts",
        "file.particles({rate:40,lifetime:[1,1],speed:[0,0]})",
    );
    write(
        root,
        "content/burst.ts",
        "file.vfx({duration:4,elements:[{node:{kind:'emitter',asset:ref('base/sparks')}}]})",
    );
    let report = og_cook::cook_project(root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
}

/// Spawns an entity at `at` with `components`; answers its probe id.
fn spawn(engine: u32, at: [f32; 2], components: &[(&str, Value)]) -> String {
    let desc = json!({ "position": { "x": at[0], "y": at[1], "z": 0 } });
    let e = og_world_spawn(engine, Some(&wire(desc))).unwrap() as f64;
    for (name, v) in components {
        og_world_insert(engine, e, name.to_string(), Some(&wire(v.clone()))).unwrap();
    }
    let bits = e as u64;
    format!("#{}.{}", bits & 0xffff_ffff, bits >> 32)
}

fn ticks(engine: u32, n: u32) {
    let goal = og_world_get_tick(engine) + n;
    while og_world_get_tick(engine) < goal {
        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
    }
}

#[test]
fn every_2d_drawable_answers_in_dump_drawn_and_the_id_pass() {
    let root = crate::temp::TempDir::new("drawn-2d");
    project(&root);
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(
        game,
        &wire(json!({ "root": root.to_str().unwrap(), "project": { "profile": "2d" } })),
    )
    .unwrap();
    set_render_backend(engine, Some(Box::new(KeepsAll::default()))).unwrap();
    // 18 m by 10 m around the origin.
    og_engine_write_resource(
        engine,
        "og.Camera".into(),
        &wire(json!({
            "orthographic": true,
            "height": 10,
            "position": { "x": 0, "y": 0, "z": 10 },
        })),
    )
    .unwrap();
    ticks(engine, 1);

    let rig = og_load_rig2d(engine, "base/golem".into()).unwrap();
    let map = og_load_tilemap(engine, "base/map".into()).unwrap();
    let burst = og_load_vfx(engine, "base/burst".into()).unwrap();
    let skeleton = spawn(
        engine,
        [-5.0, -2.0],
        &[("og.Skeleton2D", json!({ "rig": rig.rig as f64 }))],
    );
    let tilemap = spawn(
        engine,
        [-1.0, -4.0],
        &[("og.Tilemap", json!({ "map": map.map as f64 }))],
    );
    let rope = spawn(
        engine,
        [-3.0, 3.0],
        &[(
            "og.Rope",
            json!({ "segments": 4, "length": 2, "width": 0.3 }),
        )],
    );
    let fluid = spawn(
        engine,
        [3.0, -2.0],
        &[(
            "og.Fluid2D",
            json!({ "count": 40, "size": { "x": 1, "y": 1 }, "bounds": { "x": 2, "y": 2 } }),
        )],
    );
    let vfx = og_vfx_spawn(
        engine,
        Some(&wire(
            json!({ "asset": burst as f64, "position": { "x": 5, "y": 2, "z": 0 } }),
        )),
    )
    .unwrap();
    let vfx = format!("#{}.{}", vfx & 0xffff_ffff, vfx >> 32);
    ticks(engine, 12);

    let Some(DumpResult::Drawn(dump)) =
        og_engine_probe_dump(engine, Some(&wire(json!({ "what": "drawn" }))))
    else {
        panic!("expected a drawn dump");
    };
    let dump = dump.to_json();
    for (what, id) in [
        ("og.Skeleton2D", &skeleton),
        ("og.Tilemap", &tilemap),
        ("og.Rope", &rope),
        ("og.Fluid2D", &fluid),
        ("og.Vfx", &vfx),
    ] {
        let entry = dump["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == json!(id));
        assert_eq!(
            entry.map(|e| e["reason"].clone()),
            Some(json!("drawn")),
            "{what} {id} in dump_drawn: {dump}"
        );
        let seen = og_engine_probe_expect(engine, format!("entity:{id}:within:0,0,320,180"));
        assert_eq!(
            seen.status,
            ExpectStatus::Pass,
            "{what} {id} in the id pass: {}",
            seen.reason
        );
    }
}

#[test]
fn water_answers_in_dump_drawn() {
    let root = crate::temp::TempDir::new("drawn-water");
    project(&root);
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(
        game,
        &wire(json!({ "root": root.to_str().unwrap(), "project": { "profile": "3d" } })),
    )
    .unwrap();
    set_render_backend(engine, Some(Box::new(KeepsAll::default()))).unwrap();
    ticks(engine, 1);

    let sea = spawn(
        engine,
        [0.0, 0.0],
        &[("og.Water", json!({})), ("og.Sea", json!({}))],
    );
    let pond = spawn(
        engine,
        [0.0, 0.0],
        &[
            ("og.WaterLine", json!({ "width": 4, "depth": 2 })),
            ("og.Water2D", json!({})),
        ],
    );
    ticks(engine, 2);

    let Some(DumpResult::Drawn(dump)) =
        og_engine_probe_dump(engine, Some(&wire(json!({ "what": "drawn" }))))
    else {
        panic!("expected a drawn dump");
    };
    let dump = dump.to_json();
    for (what, id) in [("og.Sea", &sea), ("og.Water2D", &pond)] {
        let entry = dump["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == json!(id));
        assert_eq!(
            entry.map(|e| e["reason"].clone()),
            Some(json!("drawn")),
            "{what} {id} in dump_drawn: {dump}"
        );
    }
}

/// Where a drawing's right and top edges point on screen, as whole eighths of a turn
/// from the right: (0, 2) as drawn, (4, 2) mirrored, (4, 6) upside down.
type Stands = Rc<std::cell::RefCell<Vec<(i32, i32)>>>;

/// With the direction the last one drawn runs along, when it has one.
type Along = Rc<std::cell::Cell<Option<glam::Vec3>>>;

struct Edges(Stands, Along, FrameStats);

impl RenderBackend for Edges {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let edges = scene.sprite.sprites.iter().map(|s| {
            let [u0, v0, u1, v1] = s.uv_rect;
            let eighth = |x: f32, y: f32| {
                let turn = (og_core::math::atan2(y, x) + s.rotation) / std::f32::consts::FRAC_PI_4;
                (turn.round() as i32).rem_euclid(8)
            };
            (eighth(u1 - u0, 0.0), eighth(0.0, v1 - v0))
        });
        *self.0.borrow_mut() = edges.collect();
        self.1.set(match scene.sprite.sprite_facing.last() {
            Some(og_render::SpriteFacing::Along(axis)) => Some(axis.direction()),
            _ => None,
        });
        Ok(())
    }
    fn frame_stats(&self) -> FrameStats {
        self.2
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// A character that faces left is turned half round y, or scaled by -1: what is drawn on it
/// is mirrored, never upside down. A billboard shows the same face whichever way its parent
/// faces, and one `along` a direction runs the entity's own way.
#[test]
fn a_sprite_turned_round_is_mirrored_and_a_billboard_keeps_its_face() {
    let root = crate::temp::TempDir::new("sprite-turned");
    crate::init_project(&root);
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root.to_str().unwrap() }))).unwrap();
    let (drawn, along) = (Stands::default(), Along::default());
    set_render_backend(
        engine,
        Some(Box::new(Edges(
            drawn.clone(),
            along.clone(),
            Default::default(),
        ))),
    )
    .unwrap();
    // Turned `yaw` about y, then rolled by `roll` in its own plane (quarter turns).
    let stands = |yaw: f64, roll: f64, scale: f64, facing: &str| {
        let half = |q: f64| og_core::math::double::sin_cos(q * std::f64::consts::FRAC_PI_4);
        let ((ys, yc), (zs, zc)) = (half(yaw), half(roll));
        let e = og_world_spawn(
            engine,
            Some(&wire(json!({
                "quaternion": { "x": ys * zs, "y": ys * zc, "z": yc * zs, "w": yc * zc },
                "scale": { "x": scale, "y": 1, "z": 1 },
            }))),
        )
        .unwrap() as f64;
        let sprite = json!({ "facing": facing, "width": 2, "height": 1 });
        og_world_insert(engine, e, "og.Sprite".into(), Some(&wire(sprite))).unwrap();
        ticks(engine, 1);
        let seen = drawn.borrow().clone();
        assert_eq!(seen.len(), 1);
        let ran = along.get();
        assert_eq!(ran.is_some(), facing == "along");
        if let Some(d) = ran {
            let x = glam::DQuat::from_rotation_y(yaw * std::f64::consts::FRAC_PI_2)
                * glam::DQuat::from_rotation_z(roll * std::f64::consts::FRAC_PI_2)
                * glam::DVec3::X
                * scale;
            assert!(d.as_dvec3().distance(x) < 1e-3, "{d} for {x}");
        }
        og_runtime::og_world_despawn(engine, e).unwrap();
        ticks(engine, 1);
        seen[0]
    };
    // [yaw, roll, x scale], then in the plane, and as a billboard.
    for (yaw, roll, scale, plane, billboard) in [
        (0.0, 0.0, 1.0, (0, 2), (0, 2)),
        (0.0, 1.0, 1.0, (2, 4), (2, 4)),
        (2.0, 0.0, 1.0, (4, 2), (0, 2)),
        (2.0, 1.0, 1.0, (2, 0), (2, 4)),
        (1.5, 0.0, 1.0, (4, 2), (0, 2)),
        (0.0, 0.0, -1.0, (4, 2), (4, 2)),
    ] {
        let at = (yaw, roll, scale);
        assert_eq!(stands(yaw, roll, scale, "along"), (0, 2), "{at:?} along");
        assert_eq!(
            stands(yaw, roll, scale, "none"),
            plane,
            "{at:?} in the plane"
        );
        assert_eq!(
            stands(yaw, roll, scale, "camera"),
            billboard,
            "{at:?} billboard"
        );
    }
}
