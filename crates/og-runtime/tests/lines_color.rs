//! og.Lines and og.Points draw a geometry's vertex colours times the
//! component's `color`: a geometry without the attribute (white) is drawn
//! in `color`.
//!
//! Broken before this test: the geometry's vertex colours went to the
//! renderer alone, which then never read `color`, so every og.Lines and
//! og.Points drew white whatever its colour. Under a night's exposure a
//! white of 1 (28 571 cd/m²) bloomed over the whole frame
//! (showcase/tactical-3d's grid and radar contacts).
use og_render::{RenderScene, RgbaImage};
use og_runtime::wire::WireValue;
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

/// The colours of the last frame's line and point sets.
#[derive(Default)]
struct Drawn {
    lines: Vec<Vec<[f32; 4]>>,
    points: Vec<Vec<[f32; 4]>>,
}

struct Records(Rc<RefCell<Drawn>>);

impl RenderBackend for Records {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let colours = |colors: &[[f32; 4]], color: [f32; 4], n: usize| {
            (0..n)
                .map(|i| colors.get(i).copied().unwrap_or(color))
                .collect()
        };
        *self.0.borrow_mut() = Drawn {
            lines: scene
                .effects
                .lines
                .iter()
                .map(|l| colours(&l.colors, l.color, l.points.len()))
                .collect(),
            points: scene
                .effects
                .points
                .iter()
                .map(|p| colours(&p.colors, p.color, p.positions.len()))
                .collect(),
        };
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn a_geometry_without_vertex_colours_is_drawn_in_the_components_colour() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let drawn = Rc::new(RefCell::new(Drawn::default()));
    set_render_backend(engine, Some(Box::new(Records(drawn.clone())))).unwrap();
    let geometry =
        og_render_circle_geometry(engine, Some(&wire(json!({ "segments": 6 })))).unwrap() as f64;
    let lines = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        lines,
        "og.Lines".into(),
        Some(&wire(json!({
            "geometry": geometry,
            "color": { "r": 0.25, "g": 0.5, "b": 0.0 },
            "opacity": 0.5,
        }))),
    )
    .unwrap();
    let points = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        points,
        "og.Points".into(),
        Some(&wire(json!({
            "geometry": geometry,
            "color": { "r": 0.0, "g": 0.125, "b": 2.0 },
        }))),
    )
    .unwrap();
    assert!(og_engine_advance(engine, 1).ok);
    assert!(og_engine_frame(engine, 0.0).ok);
    let drawn = drawn.borrow();
    assert_eq!(drawn.lines.len(), 1, "one set of lines");
    assert!(!drawn.lines[0].is_empty());
    for c in &drawn.lines[0] {
        assert_eq!(*c, [0.25, 0.5, 0.0, 0.5], "og.Lines.color and opacity");
    }
    assert_eq!(drawn.points.len(), 1, "one set of points");
    assert!(!drawn.points[0].is_empty());
    for c in &drawn.points[0] {
        assert_eq!(*c, [0.0, 0.125, 2.0, 1.0], "og.Points.color");
    }
    let _ = og_engine_destroy(engine);
}
