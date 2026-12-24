//! The hair a file.model human grows, from its declaration to what a frame
//! draws.
use crate::host::wire::{WireValue, encode_value};
use crate::world::assets::free_tests::temp;
use crate::*;
use og_core::glam::{Mat4, Quat, Vec3};
use og_render::{MeshHandle, RenderScene, RgbaImage};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

struct Files;
impl Hooks for Files {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        std::fs::read(path).map_or_else(|e| Fetch::Failed(e.to_string()), Fetch::Ready)
    }
}

/// The coats a frame draws, which alone have points and no triangles.
type Seen = Rc<RefCell<Vec<(MeshHandle, Mat4)>>>;
struct Drawn(Seen);
impl RenderBackend for Drawn {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let coat = |m: MeshHandle| {
            (scene.mesh(m)).is_some_and(|m| m.indices.is_empty() && !m.vertices.is_empty())
        };
        let drawn = scene.objects.instances.iter().filter(|i| coat(i.mesh));
        *self.0.borrow_mut() = drawn.map(|i| (i.mesh, i.transform)).collect();
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

/// Two of the project's `person` side by side after a tick: the engine, the
/// entities and what a frame draws, where one is drawn.
fn stand(root: &temp::TempDir, person: &str, draws: bool) -> (u32, [f64; 2], Seen) {
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({"seed": 1}))));
    let engine = og_engine_create(game, &wire(json!({"root": &**root}))).unwrap();
    let drawn = Seen::default();
    if draws {
        set_render_backend(engine, Some(Box::new(Drawn(drawn.clone())))).unwrap();
    }
    let model = og_load_gltf(engine, person.into(), None).unwrap();
    let skeleton = og_load_animation(engine, person.into()).unwrap().skeleton;
    let all = [0.0, 2.0].map(|x| {
        let at = wire(json!({"position": {"x": x, "y": 0, "z": 0}}));
        let e = og_world_instantiate(engine, model as f64, Some(&at)).unwrap() as f64;
        let posed = wire(json!({"asset": skeleton}));
        og_world_insert(engine, e, "og.Skeleton".into(), Some(&posed)).unwrap();
        e
    });
    let answer = og_engine_advance(engine, 1);
    assert!(answer.ok, "{answer:?}");
    assert!(og_engine_frame(engine, 0.0).ok);
    (engine, all, drawn)
}

#[test]
fn a_humans_hair_is_on_its_head_and_out_of_the_world() {
    let root = temp::TempDir::new("human-hair");
    for dir in ["src", "content"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let person = |hair: &str| {
        format!(
            "import {{file}} from '@origingame/engine/author';export default file.model({{kind:'geometry',desc:{{conform:'off',items:[{{name:'person',input:{{kind:'human',desc:{{height:1.7{hair}}}}}}}]}}}});"
        )
    };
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
        ("content/bald.ts", &person("")),
        ("content/haired.ts", &person(",hair:{strands:1000}")),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    let cook = || og_cook::cook_project(&root, &og_cook::CookOptions::default());
    let cooked = cook().unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Files));

    let (plain, _, bare) = stand(&root, "base/bald", true);
    assert!(bare.borrow().is_empty());
    let (engine, [first, second], drawn) = stand(&root, "base/haired", true);
    let coats = drawn.borrow().clone();
    let [(mesh, at), (shared, _)] = coats[..] else {
        panic!("{} coats of two people", coats.len());
    };
    assert_eq!(mesh, shared, "one model's people share a coat");
    let eng = crate::engine::engine(engine).unwrap();
    let nodes = og_load_animation(engine, "base/haired".into())
        .unwrap()
        .nodes;
    let head = nodes.iter().position(|n| n == "Head").unwrap();
    let rest = og_anim_get_node_matrix(engine, first, head as u32).unwrap();
    assert!(at.abs_diff_eq(rest, 1e-4), "{at} on a head at {rest}");
    assert!(rest.w_axis.y > 1.4);
    // Where it grows, and how far it reaches from there.
    let grown = |eng: &crate::engine::Engine| {
        let rs = eng.render.borrow();
        let points = &rs.scene.mesh(mesh).unwrap().vertices;
        let far = points.iter().map(|v| Vec3::from(v.position).length());
        (points.len(), far.fold(0.0, f32::max))
    };
    let (points, reach) = grown(&eng);
    assert!(points > 1000 && (0.1..0.35).contains(&reach), "{reach}");
    // It goes where the head is drawn, whatever drew it there.
    let turned = Mat4::from_rotation_translation(
        Quat::from_xyzw(0.0, 0.6, 0.0, 0.8),
        Vec3::new(0.1, 1.2, 0.3),
    );
    {
        let rs = &mut *eng.render.borrow_mut();
        let entity = og_ecs::Entity::from_bits(second as u64);
        let mut out = rs.fx.anim.as_ref().unwrap().output(entity).unwrap();
        out.nodes[head] = turned;
        (rs.motion.palettes).insert(second as u64, out.palette);
        rs.motion.nodes.insert(second as u64, out.nodes);
    }
    assert!(og_engine_frame(engine, 0.0).ok);
    let to = Mat4::from_translation(Vec3::X * 2.0) * turned;
    let moved = drawn.borrow()[1].1;
    assert!(moved.abs_diff_eq(to, 1e-4), "{moved} on a head at {to}");

    // The world is the same with it, and with nobody to draw it none grows.
    let hash = |e| (crate::engine::engine(e).unwrap().world_ref().unwrap()).world_hash();
    assert_eq!(hash(engine), hash(plain));
    let (headless, ..) = stand(&root, "base/haired", false);
    assert_eq!(grown(&crate::engine::engine(headless).unwrap()).0, 0);
    // One of them wears a helmet.
    let hidden = wire(json!({"hair": false}));
    og_world_set(engine, first, "og.Model".into(), &hidden).unwrap();
    assert!(og_engine_advance(engine, 1).ok && og_engine_frame(engine, 0.0).ok);
    assert_eq!(drawn.borrow().len(), 1);
    for e in [plain, engine, headless] {
        assert!(og_engine_destroy(e));
    }

    // Hair long enough to swing would hang stiff.
    std::fs::write(root.join("content/haired.ts"), person(",hair:{length:0.3}")).unwrap();
    let refused = cook().unwrap_err().to_string();
    assert!(refused.contains("desc/hair"), "{refused}");
}
