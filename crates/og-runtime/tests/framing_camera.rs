//! og.FramingCamera's solved eye is drawn only while it drives the view:
//! with `vcam` 0, or while og.CameraBrain has its `vcam` live.
use og_render::{RenderScene, RgbaImage};
use og_runtime::wire::{ToJson, Viewport, WireValue};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct NoHooks;

impl Hooks for NoHooks {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

/// The eye of the last frame drawn.
struct Eye(Rc<RefCell<Option<glam::Vec3>>>);

impl RenderBackend for Eye {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (1280, 720)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        *self.0.borrow_mut() = Some(scene.frame.camera.position);
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn camera_position(engine: u32) -> glam::Vec3 {
    let c = og_world_resource(engine, "og.Camera".into())
        .unwrap()
        .to_json();
    let p = &c["position"];
    let n = |k: &str| p[k].as_f64().unwrap() as f32;
    glam::Vec3::new(n("x"), n("y"), n("z"))
}

#[test]
fn a_framing_camera_whose_shot_is_not_live_leaves_og_camera_drawn_as_it_is() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let eye = Rc::new(RefCell::new(None));
    set_render_backend(engine, Some(Box::new(Eye(eye.clone())))).unwrap();
    set_viewport(
        engine,
        Viewport {
            width: 1280.0,
            height: 720.0,
            ..Viewport::default()
        },
    )
    .unwrap();
    og_engine_write_resource(
        engine,
        "og.Camera".into(),
        &wire(json!({ "position": { "x": 0.0, "y": 5.0, "z": 20.0 }, "fov": 50.0 })),
    )
    .unwrap();
    // A close-up framed on a subject, shown through a shot that is not live.
    let shot = og_world_spawn(
        engine,
        Some(&wire(
            json!({ "position": { "x": 30.0, "y": 3.0, "z": 0.0 } }),
        )),
    )
    .unwrap() as f64;
    og_world_insert(
        engine,
        shot,
        "og.VirtualCamera".into(),
        Some(&wire(json!({ "enabled": false, "blendTime": 0.0 }))),
    )
    .unwrap();
    let subject = og_world_spawn(
        engine,
        Some(&wire(
            json!({ "position": { "x": -40.0, "y": 0.0, "z": 0.0 } }),
        )),
    )
    .unwrap() as f64;
    og_world_insert(
        engine,
        subject,
        "og.FramingCamera".into(),
        Some(&wire(json!({
            "height": 2.0,
            "beats": [0.0, 0.5, 0.5, 0.5, 30.0, -10.0],
            "vcam": shot,
        }))),
    )
    .unwrap();
    let drawn = |engine: u32| {
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
        eye.borrow().expect("a frame was drawn")
    };
    let near = |a: glam::Vec3, b: glam::Vec3| a.distance(b) < 1e-3;

    let before = drawn(engine);
    assert!(
        near(before, camera_position(engine)),
        "a shot that is not live: og.Camera is drawn ({before} vs {})",
        camera_position(engine)
    );

    // The shot goes live (solo, cut): its framing is drawn.
    og_engine_write_resource(
        engine,
        "og.CameraBrain".into(),
        &wire(json!({ "solo": shot })),
    )
    .unwrap();
    let framed = drawn(engine);
    assert!(
        !near(framed, camera_position(engine)),
        "the live shot draws its framing, not og.Camera at {framed}"
    );

    // Released: og.Camera stays where the brain left it, and is drawn there.
    og_engine_write_resource(engine, "og.CameraBrain".into(), &wire(json!({ "solo": 0 }))).unwrap();
    for _ in 0..3 {
        let after = drawn(engine);
        assert!(
            near(after, camera_position(engine)),
            "after the solo: og.Camera is drawn ({after} vs {})",
            camera_position(engine)
        );
    }
    // Both drawn endpoints lie to the left of x=-39. The framing rig's
    // unused Transform at x=30 must never pull the blend through the world.
    let other = og_world_spawn(
        engine,
        Some(&wire(json!({"position":{"x":-42.0,"y":3.0,"z":5.0}}))),
    )
    .unwrap() as f64;
    og_world_insert(
        engine,
        other,
        "og.VirtualCamera".into(),
        Some(&wire(json!({"blendTime":0.5}))),
    )
    .unwrap();
    og_world_set(
        engine,
        shot,
        "og.VirtualCamera".into(),
        &wire(json!({"blendTime":0.5})),
    )
    .unwrap();
    assert!(drawn(engine).x < -39.0);
    for solo in [shot, 0.0] {
        og_engine_write_resource(
            engine,
            "og.CameraBrain".into(),
            &wire(json!({ "solo": solo })),
        )
        .unwrap();
        for _ in 0..35 {
            let eye = drawn(engine);
            assert!(eye.x < -39.0, "framing blend visited the unused rig: {eye}");
        }
    }
    let _ = og_engine_destroy(engine);
}
