//! An orthographic og.Camera in an og.CameraZone is drawn from its centre
//! kept inside the zone, and og.camera's projections (worldToScreen, the
//! screen-to-world calls, the UI's world anchors) project from that same
//! centre: the point the frame is centred on lands at the play surface's
//! centre.
//!
//! Broken before this test: worldToScreen projected from og.Camera.position
//! as written, so a camera left of its zone (a follow catching up after a
//! teleport, or one held at a room's edge) put what the frame drew at
//! the centre hundreds of pixels to the side (showcase/pixel-2d: x 1057
//! for a runner drawn at x 715).
use og_render::{RenderScene, RgbaImage};
use og_runtime::wire::{Viewport, WireValue};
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

#[test]
fn world_to_screen_projects_from_the_centre_the_zone_keeps() {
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
    // 10 m high, 17.8 m wide, centred 10 m left of the zone's left edge.
    og_engine_write_resource(
        engine,
        "og.Camera".into(),
        &wire(json!({
            "orthographic": true,
            "height": 10.0,
            "position": { "x": 90.0, "y": 5.0, "z": 10.0 },
        })),
    )
    .unwrap();
    let zone = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        zone,
        "og.CameraZone".into(),
        Some(&wire(json!({
            "min": { "x": 100.0, "y": 0.0 },
            "max": { "x": 140.0, "y": 20.0 },
        }))),
    )
    .unwrap();
    // The followed entity, inside the zone (the follow itself does not run
    // here: og.Camera stays where it was written).
    let runner = og_world_spawn(
        engine,
        Some(&wire(
            json!({ "position": { "x": 120.0, "y": 5.0, "z": 0.0 } }),
        )),
    )
    .unwrap() as f64;
    og_world_insert(engine, runner, "og.Follow2D".into(), Some(&wire(json!({})))).unwrap();
    for _ in 0..2 {
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
    }
    let drawn = eye.borrow().expect("a frame was drawn");
    let half_width = 5.0 * 1280.0 / 720.0;
    assert!(
        (drawn.x - (100.0 + half_width)).abs() < 1e-3,
        "the frame keeps inside the zone: drawn from x {}",
        drawn.x
    );
    let centre = og_camera_world_to_screen(
        engine,
        &wire(json!({ "x": drawn.x, "y": drawn.y, "z": 0.0 })),
    )
    .expect("in front of the camera");
    assert!(
        (centre - glam::Vec2::new(640.0, 360.0)).length() < 0.5,
        "the frame's centre projects to the surface's centre, not {centre}"
    );
    let _ = og_engine_destroy(engine);
}
