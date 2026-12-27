//! og.render.compile (three.js compileAsync): behind a loading screen it
//! makes every pipeline the world draws with, so once og.loading.idle says
//! so a level never compiles in play; og.loading.status counts them.
//!
//! Ways this could fail, each caught below: compile makes only what the
//! camera saw (turning around compiles), or only the variants of the
//! features in use (a light switched on later compiles its full lit
//! pipelines in play); idle turns true while it still has pipelines to
//! make; or the counts go back or never meet (a loading bar that moves
//! backwards or never fills). Natively a pipeline is a render or compute
//! pipeline the device holds, so the compute a dispatch would make at its
//! use is covered too.
//!
//! Where few compile at once (a browser), idle leaves out the lit variants
//! for features not in use, which og.loading.done then makes one at a time:
//! those could be made while the game still waits, turn idle false once it
//! plays, or never be made.

use og_render::{RenderDesc, RenderScene, RenderTarget, Renderer, RgbaImage, wgpu};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame,
    og_engine_write_resource, og_game_game, og_host_begin_bundle, og_loading_done, og_loading_idle,
    og_loading_status, og_render_box_geometry, og_render_compile, og_render_standard_material,
    og_world_insert, og_world_spawn, render_desc, set_hooks, set_render_backend,
};
use serde_json::{Value, json};
use std::rc::Rc;

struct NoAssets;

impl Hooks for NoAssets {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

/// A renderer drawing offscreen, as the native hosts' backends do; `few`:
/// compiling as a browser's.
struct Offscreen {
    renderer: Renderer,
    few: bool,
}

impl RenderBackend for Offscreen {
    fn tier(&self) -> String {
        self.renderer.info().backend_tier()
    }
    fn size(&self) -> (u32, u32) {
        self.renderer.size()
    }
    fn info(&self) -> Option<og_render::RenderInfo> {
        Some(self.renderer.info().clone())
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.renderer
            .render(scene, &RenderTarget::Offscreen)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    fn compiles_few(&self) -> bool {
        self.few
    }
    fn warm(&mut self, full: bool) -> bool {
        let made = self.renderer.warm(full);
        // A browser's are asked for behind a frame's own, so none is
        // pending as one: here, once a compile worker has it.
        while self.few && og_render::frame_pipelines_pending() > 0 {
            std::thread::yield_now();
        }
        made
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn value(answer: og_runtime::wire::EngineFrameAnswer) -> og_runtime::wire::EngineFrameAnswer {
    assert!(answer.ok, "{answer:?}");
    answer
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
}

fn frame(engine: u32) {
    value(og_engine_frame(engine, 1000.0 / 60.0));
}

fn spawn(engine: u32, at: Value, component: &str, v: Value) {
    let e = og_world_spawn(engine, Some(&wire(json!({ "position": at })))).unwrap() as f64;
    og_world_insert(engine, e, component.into(), Some(&wire(v))).unwrap();
}

/// Looking down -Z from z = 5, or turned around (down +Z).
fn camera(engine: u32, turned: bool) {
    let q = if turned {
        json!({ "x": 0, "y": 1, "z": 0, "w": 0 })
    } else {
        json!({ "x": 0, "y": 0, "z": 0, "w": 1 })
    };
    let cam = json!({ "position": { "x": 0, "y": 1, "z": 5 }, "quaternion": q, "fov": 50.0 });
    og_engine_write_resource(engine, "og.Camera".into(), &wire(cam)).unwrap();
}

/// The render and compute pipelines the device holds.
fn held(device: &wgpu::Device) -> (isize, isize) {
    let c = device.get_internal_counters().hal;
    (c.render_pipelines.read(), c.compute_pipelines.read())
}

#[test]
#[ignore = "requires GPU"]
fn compile_makes_every_pipeline_before_play_and_counts_them() {
    for few in [false, true] {
        level(few);
    }
}

fn level(few: bool) {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let desc = render_desc(
        engine,
        RenderDesc {
            width: 160,
            height: 90,
            ..RenderDesc::default()
        },
    );
    let renderer = Renderer::new_blocking(&desc).expect("a headless adapter");
    let device = renderer.device().clone();
    set_render_backend(engine, Some(Box::new(Offscreen { renderer, few }))).unwrap();

    let geometry = og_render_box_geometry(engine, Some(&wire(json!({})))).unwrap();
    let material = |m: Value| og_render_standard_material(engine, Some(&wire(m))).unwrap();
    // In front of the camera, and behind it in a material of its own: a
    // double-sided, alpha-blended one no frame facing -Z draws.
    let front = material(json!({}));
    let back = material(json!({ "side": "double", "transparent": true, "opacity": 0.5 }));
    let mesh = |m: &u64| json!({ "geometry": geometry, "material": m, "castShadow": true });
    spawn(
        engine,
        json!({ "x": 0, "y": 0.5, "z": 0 }),
        "og.Mesh",
        mesh(&front),
    );
    spawn(
        engine,
        json!({ "x": 0, "y": 0.5, "z": 10 }),
        "og.Mesh",
        mesh(&back),
    );
    camera(engine, false);
    for _ in 0..3 {
        frame(engine);
    }

    // What the frames made: compile adds the rest (the passes this scene
    // has not drawn yet, every variant).
    og_render::settle_pipelines();
    let drawn = held(&device);
    og_render_compile(engine);
    assert!(
        !og_loading_idle(engine),
        "idle before compile made anything"
    );
    let mut last = (0u32, 0u32);
    // Driver compilation runs in real time. Pace the loading screen at
    // the same 60 Hz as frame(), including the time spent rendering, for a
    // minute at most: after a shader changes, no cache holds its pipelines.
    #[expect(
        clippy::disallowed_methods,
        reason = "host pacing only, never simulation time"
    )]
    let start = std::time::Instant::now();
    for tick in 1..=3600 {
        frame(engine);
        let s = og_loading_status(engine);
        let now = (s.pipelines_requested, s.pipelines_ready);
        assert!(
            now.0 >= last.0 && now.1 >= last.1 && now.1 <= now.0,
            "the counts went back or past each other: {last:?} then {now:?}"
        );
        last = now;
        if og_loading_idle(engine) {
            break;
        }
        let elapsed = std::time::Duration::from_secs_f64(tick as f64 / 60.0);
        std::thread::sleep(elapsed.saturating_sub(start.elapsed()));
    }
    assert!(og_loading_idle(engine), "compile never finished: {last:?}");
    let s = og_loading_status(engine);
    assert_eq!(
        s.pipelines_requested, s.pipelines_ready,
        "idle with pipelines compiling"
    );
    assert!(s.pipelines_ready > 0, "nothing was compiled off the frame");

    og_render::settle_pipelines();
    let compiled = held(&device);
    assert!(
        compiled.0 > drawn.0,
        "compile made no render pipeline the frames had not: {drawn:?} then {compiled:?}"
    );

    if few {
        for _ in 0..6 {
            frame(engine);
        }
        og_render::settle_pipelines();
        assert_eq!(held(&device), compiled, "made while the game still waits");
        og_loading_done(engine).unwrap();
        for _ in 0..600 {
            frame(engine);
            assert!(og_loading_idle(engine), "idle waits for what play makes");
            og_render::settle_pipelines();
        }
        assert!(held(&device).0 > compiled.0, "play made none of the rest");
    }

    // Play: the camera turns around and a lamp (a lit feature the frames
    // so far did not use) switches on. Nothing new compiles.
    let before = held(&device);
    camera(engine, true);
    spawn(
        engine,
        json!({ "x": 1, "y": 2, "z": 8 }),
        "og.PointLight",
        json!({ "intensity": 5, "distance": 6 }),
    );
    for _ in 0..6 {
        frame(engine);
    }
    og_render::settle_pipelines();
    assert_eq!(
        held(&device),
        before,
        "(render, compute) pipelines made in play after compile"
    );

    og_render::settle_pipelines();
    set_render_backend(engine, None).unwrap();
}
