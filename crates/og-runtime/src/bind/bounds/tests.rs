//! What a frame draws of an entity that comes in on the other side.
use crate::host::wire::{WireValue, encode_value};
use crate::*;
use og_render::{RenderScene, RgbaImage};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

struct Still;
impl Hooks for Still {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

/// A frame: where the mesh stands along x, and each trail's id, whether it
/// grows and where its head is drawn.
type Seen = Rc<RefCell<Vec<(f32, Vec<(u64, bool, f32)>)>>>;
struct Drawn(Seen);
impl RenderBackend for Drawn {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let trails = (scene.effects.trails.iter())
            .map(|t| (t.id, t.sampling, t.position.x + t.drawn.x))
            .collect();
        let x = scene.objects.instances[0].transform.w_axis.x;
        self.0.borrow_mut().push((x, trails));
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

/// A world 8 m across, less than RenderSettings.snapDistance: only the cut
/// keeps what wraps from being drawn on its way back over it.
#[test]
fn what_wraps_is_drawn_on_either_side_and_never_between() {
    set_hooks(Rc::new(Still));
    // Two frames a tick, and one late by several ticks.
    for frame in [1.0f64 / 120.0, 4.0 / 60.0] {
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        let seen = Seen::default();
        set_render_backend(engine, Some(Box::new(Drawn(seen.clone())))).unwrap();
        let geometry = og_render_box_geometry(engine, Some(&wire(json!({})))).unwrap();
        let material = og_render_standard_material(engine, Some(&wire(json!({})))).unwrap();
        let bounds =
            json!({ "min": { "x": -4, "y": -9, "z": -9 }, "max": { "x": 4, "y": 9, "z": 9 } });
        og_engine_write_resource(engine, "og.WorldBounds".into(), &wire(bounds)).unwrap();
        // The rule is the parent's; what is drawn hangs under it.
        let e = og_world_spawn(engine, None).unwrap() as f64;
        let child = og_world_spawn(engine, Some(&wire(json!({ "parent": e })))).unwrap() as f64;
        for (at, part, value) in [
            (e, "og.RigidBody", json!({ "kind": "kinematic" })),
            (
                e,
                "og.Velocity",
                json!({ "linear": { "x": 12, "y": 0, "z": 0 } }),
            ),
            (e, "og.EdgeRule", json!({ "action": "wrap" })),
            (
                child,
                "og.Mesh",
                json!({ "geometry": geometry, "material": material }),
            ),
            (child, "og.Trail", json!({ "lifetime": 0.3 })),
        ] {
            og_world_insert(engine, at, part.into(), Some(&wire(value))).unwrap();
        }
        let step = (12.0 * frame.max(1.0 / 60.0) + 0.01) as f32;
        for _ in 0..(3.0 / frame) as u32 {
            assert!(og_engine_frame(engine, frame * 1000.0).ok);
        }
        let seen = seen.borrow();
        let mut wraps = 0;
        for pair in seen.windows(2).skip(4) {
            let went = pair[1].0 - pair[0].0;
            // On along its way, or from one edge to the other.
            if went < -0.01 {
                wraps += 1;
                assert!(pair[0].0 > 4.0 - step * 2.0, "{frame}: {pair:?}");
                assert!(pair[1].0 < -4.0 + step * 2.0, "{frame}: {pair:?}");
                let ids = |f: &[(u64, bool, f32)]| {
                    let grows: Vec<u64> = f.iter().filter(|t| t.1).map(|t| t.0).collect();
                    assert_eq!(grows.len(), 1, "{f:?}");
                    grows[0]
                };
                let (old, new) = (ids(&pair[0].1), ids(&pair[1].1));
                assert_ne!(old, new);
                assert!(pair[1].1.iter().any(|t| t.0 == old && !t.1));
            } else {
                assert!(went <= step * 2.0, "{frame}: {pair:?}");
            }
        }
        assert!(wraps >= 3, "{frame}: {wraps} wraps");
        assert!(seen.iter().all(|f| f.1.len() <= 2));
        assert!(og_engine_destroy(engine));
    }
}
