//! The weights a drawn pose's shapes take: the pose's own, whichever of the
//! animation, a body or og.motion last moved it.
use crate::host::wire::{WireValue, encode_value};
use crate::world::assets::free_tests::temp;
use crate::*;
use og_core::glam::{Mat4, Quat};
use og_render::{RenderScene, RgbaImage};
use serde_json::{Value, json};
use std::{cell::Cell, f32::consts::FRAC_PI_2, rc::Rc};

struct Files;
impl Hooks for Files {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        std::fs::read(path).map_or_else(|e| Fetch::Failed(e.to_string()), Fetch::Ready)
    }
}

/// The first skinned instance's bone and shape weight, as submitted.
type Seen = Rc<Cell<(Mat4, f32)>>;
struct Drawn(Seen);
impl RenderBackend for Drawn {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let i = &scene.objects.skinned_instances[0];
        let bone = scene.objects.joint_palettes[i.palette as usize].matrices[0];
        self.0.set((bone, i.morph_weights[0]));
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

fn insert(engine: u32, e: f64, component: &str, fields: Value) {
    og_world_insert(engine, e, component.into(), Some(&wire(fields))).unwrap();
}

/// A triangle on one bone, with one shape that is full once the bone has
/// turned a right angle about Y, held at rest: the engine, the entity, its
/// skeleton and what each frame draws.
fn held() -> (u32, f64, f64, Seen) {
    let root = temp::TempDir::new("driven-shapes");
    for dir in ["src", "assets", "content"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
    let mut bytes = floats(&[0., 0., 0., 1., 0., 0., 0., 1., 0.]);
    bytes.extend([0u8; 12]);
    bytes.extend(floats(&[1., 0., 0., 0.].repeat(3)));
    bytes.extend(floats(&[0., 0., 1.].repeat(3)));
    let doc = json!({
        "asset":{"version":"2.0"}, "extensionsUsed":["OG_pose_shapes"],
        "buffers":[{"uri":"body.bin","byteLength":bytes.len()}],
        "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":12},
            {"buffer":0,"byteOffset":48,"byteLength":48},{"buffer":0,"byteOffset":96,"byteLength":36}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5121,"count":3,"type":"VEC4"},
            {"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"},
            {"bufferView":3,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,1],"max":[0,0,1]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2},
            "targets":[{"POSITION":3}]}]}],
        "nodes":[{"name":"bone"},{"mesh":0,"skin":0}], "skins":[{"joints":[0]}],
        "scenes":[{"nodes":[0,1]}], "scene":0,
        "extensions":{"OG_pose_shapes":{"follows":[],
            "joints":[{"node":0,"mesh":0,"first":0,"way":[0,1,0],"angles":[FRAC_PI_2]}]}}
    });
    for (file, text) in [
        (
            "og-project.json",
            include_str!("../../../../../tests/fixtures/cook-assets/og-project.json"),
        ),
        (
            "project.ts",
            include_str!("../../../../../tests/fixtures/cook-assets/project.ts"),
        ),
        (
            "src/main.ts",
            include_str!("../../../../../tests/fixtures/cook-assets/src/main.ts"),
        ),
        ("assets/body.gltf", &doc.to_string()),
        (
            "content/body.ts",
            "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/body.gltf'});",
        ),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    std::fs::write(root.join("assets/body.bin"), bytes).unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({"seed": 1}))));
    let engine = og_engine_create(game, &wire(json!({"root": &*root}))).unwrap();
    let drawn = Seen::default();
    set_render_backend(engine, Some(Box::new(Drawn(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let skeleton = og_load_animation(engine, "base/body".into())
        .unwrap()
        .skeleton;
    let e = og_world_spawn(engine, None).unwrap() as f64;
    insert(engine, e, "og.Model", json!({"asset": model}));
    insert(engine, e, "og.Skeleton", json!({"asset": skeleton}));
    (engine, e, skeleton as f64, drawn)
}

/// The weight the shape has with the bone as `drawn`: smooth from rest to a
/// right angle about Y, none the other way.
fn expected(drawn: Mat4) -> f32 {
    let q = Quat::from_mat4(&drawn);
    let q = if q.w < 0.0 { -q } else { q };
    let t = (2.0 * og_core::math::atan2(q.y, q.w) / FRAC_PI_2).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn frame(engine: u32, ticks: u32, drawn: &Cell<(Mat4, f32)>) -> (Mat4, f32) {
    let answer = og_engine_advance(engine, ticks);
    assert!(answer.ok, "{answer:?}");
    assert!(og_engine_frame(engine, 0.0).ok);
    drawn.get()
}

#[test]
fn a_ragdolls_shapes_follow_its_body_and_blend_back_without_a_jump() {
    let (engine, e, skeleton, drawn) = held();
    let rig = og_physics_ragdoll_rig_from_skeleton(engine, skeleton, &wire(json!([0])), None);
    let rig = encode_value(&rig.unwrap());
    og_physics_set_ragdoll_rig(engine, e, Some(&rig)).unwrap();
    let ragdoll = json!({"weight": 1, "blendTime": 0.3, "boneMask": [0], "damping": 0});
    insert(engine, e, "og.Ragdoll", ragdoll);
    assert_eq!(frame(engine, 20, &drawn).1, 0.0);
    // Off-centre, so the body spins about Y as it falls.
    og_physics_apply_ragdoll_impulse(
        engine,
        e,
        0,
        &wire(json!({"x": 0, "y": 0, "z": -0.4})),
        &wire(json!({"x": 0.3, "y": 0, "z": 0})),
    )
    .unwrap();
    let (mut last, mut most) = (0.0f32, 0.0f32);
    for tick in 0..90 {
        if tick == 40 {
            let animated = wire(json!({"weight": 0}));
            og_world_set(engine, e, "og.Ragdoll".into(), &animated).unwrap();
        }
        let (bone, weight) = frame(engine, 1, &drawn);
        assert!(
            (weight - expected(bone)).abs() < 1e-3,
            "tick {tick}: {weight}, its bone {bone}"
        );
        assert!(
            (weight - last).abs() < 0.15,
            "tick {tick}: {last} to {weight}"
        );
        last = weight;
        most = most.max(weight);
    }
    assert!(most > 0.3, "the body turned too little: {most}");
    assert_eq!(last, 0.0);
    assert!(og_engine_destroy(engine));
}

#[test]
fn a_generated_poses_shapes_follow_it_not_the_animation() {
    let (engine, e, _, drawn) = held();
    assert_eq!(frame(engine, 1, &drawn).1, 0.0);
    let bone = Mat4::from_quat(og_core::math::quat_from_axis_angle(
        og_core::glam::Vec3::Y,
        FRAC_PI_2 / 2.0,
    ));
    let entity = e as u64;
    {
        let eng = crate::engine::engine(engine).unwrap();
        let motion = &mut eng.render.borrow_mut().motion;
        motion.palettes.insert(entity, vec![bone]);
        motion.nodes.insert(entity, vec![bone, Mat4::IDENTITY]);
    }
    assert!(og_engine_frame(engine, 0.0).ok);
    let (at, weight) = drawn.get();
    assert!(at.abs_diff_eq(bone, 1e-5), "{at}");
    assert!((weight - 0.5).abs() < 1e-3, "{weight}");
    assert!(og_engine_destroy(engine));
}
