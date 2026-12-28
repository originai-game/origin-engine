//! The runtime without a renderer (the platform's `engine` and `probe`
//! sandboxes carry none): the simulation, the probe, the
//! dumps and the world hash are the same as with one, because rendering
//! never feeds back into simulation; a `screenshot` step writes no PNG and
//! logs, without a warning, the frame it did not take; `hello` says the tier
//! is `none` and `capture` answers null.
//!
//! Two engines run one script: one with a renderer that draws nothing and
//! answers every capture with a 2x2 frame, one with none (its play surface
//! set to the renderer's size, as the native host does when it finds no
//! adapter). A floor, boxes dropped from poses the world's Rng chose, and
//! sprites give physics, the Rng and the extract something to do.
//!
//! Ways this could fail: a screenshot without a renderer warns (so a
//! playtest checking "no warnings" fails) or is dropped silently; the run
//! stops or panics at it; the world hash, a dump or the UI's play surface
//! differs between the two (the extract or the capture wrote into the
//! world, or the surface came only from the renderer); the snapshot and
//! restore of a world without a renderer does not replay to the same hash.
//! Broken before this test by the first: "no renderer in this host: nothing
//! to capture" was a warning.

use og_render::{RenderScene, RgbaImage};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame,
    og_engine_probe_capture, og_engine_probe_commands, og_engine_probe_dump, og_engine_probe_hello,
    og_engine_probe_restore, og_engine_probe_snapshot, og_engine_take_log, og_engine_take_outputs,
    og_engine_write_resource, og_game_game, og_host_begin_bundle, og_render_box_geometry,
    og_render_standard_material, og_ui_viewport, og_world_insert, og_world_spawn, set_hooks,
    set_render_backend, set_viewport,
};
use serde_json::{Value, json};
use std::cell::RefCell;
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

/// A renderer that draws nothing and captures a 2x2 grey frame.
#[derive(Default)]
struct Blank {
    /// The ticks of the frames it was given.
    drawn: Rc<RefCell<Vec<u64>>>,
    /// How far the first mesh of each capture fell since the tick before, as
    /// its motion blur is told.
    fell: Rc<RefCell<Vec<f32>>>,
    /// How far the view its blur moves from fell.
    view_fell: Rc<RefCell<Vec<f32>>>,
}

impl RenderBackend for Blank {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.drawn.borrow_mut().push(scene.frame.tick);
        Ok(())
    }
    fn capture(&mut self, scene: &RenderScene, width: u32, height: u32) -> Option<RgbaImage> {
        let o = &scene.objects;
        if let (Some(now), Some(before)) = (o.instances.first(), o.previous_transforms.first()) {
            let fell = before.w_axis.y - now.transform.w_axis.y;
            self.fell.borrow_mut().push(fell);
        }
        if let Some(before) = &scene.frame.motion_camera {
            let fell = before.position.y - scene.frame.camera.position.y;
            self.view_fell.borrow_mut().push(fell);
        }
        let (w, h) = if width == 0 { (2, 2) } else { (width, height) };
        Some(RgbaImage {
            width: w,
            height: h,
            pixels: vec![128; (w * h * 4) as usize],
        })
    }
}

fn value(answer: og_runtime::wire::EngineFrameAnswer) -> og_runtime::wire::EngineFrameAnswer {
    assert!(answer.ok, "{answer:?}");
    answer
}

/// Project probe documents to their external JSON shape.
fn raw(value: impl og_runtime::wire::ToJson) -> Value {
    value.to_json()
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
}

fn world_dump(engine: u32) -> og_runtime::wire::WorldDump {
    let og_runtime::wire::DumpResult::World(world) = og_engine_probe_dump(engine, None).unwrap()
    else {
        panic!("expected a world dump");
    };
    world
}

/// Spawns an entity and answers its probe id (`#<index>.<generation>`).
fn spawn(engine: u32, at: [f32; 3], components: &[(&str, Value)]) -> String {
    let desc = json!({ "position": { "x": at[0], "y": at[1], "z": at[2] } });
    let e = og_world_spawn(engine, Some(&wire(desc))).unwrap() as f64;
    for (name, v) in components {
        og_world_insert(engine, e, name.to_string(), Some(&wire(v.clone()))).unwrap();
    }
    let bits = e as u64;
    format!("#{}.{}", bits & 0xffff_ffff, bits >> 32)
}

const SCRIPT: &str = "wait:0.1;seed:7;wait:0.1;screenshot;wait:0.1;screenshot:shot.png;wait:0.05;screenshot:small.png:64;\
wait:0.05;dump_world:world.json;wait:0.1;dump_entity:{box}:box.json;wait:0.1;dump_ui:ui.json;wait:0.1;quit";

/// What one run of the script left: its world hash and tick, its outputs
/// by file (dumps as JSON without the systems' wall-clock timings), and its log.
struct Run {
    engine: u32,
    hash: String,
    tick: u64,
    outputs: Vec<(String, String, Value)>,
    log: Vec<og_runtime::wire::EngineLogLine>,
}

fn run(renderer: bool, script: &str) -> Run {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    if renderer {
        set_render_backend(engine, Some(Box::new(Blank::default()))).unwrap();
    } else {
        // What og-host-node's og_node_attach_offscreen does when it finds no adapter.
        set_viewport(
            engine,
            og_api::wire::Viewport {
                width: 320.0,
                height: 180.0,
                ..Default::default()
            },
        )
        .unwrap();
    }
    spawn(
        engine,
        [0.0, -0.5, 0.0],
        &[
            ("og.RigidBody", json!({ "kind": "fixed" })),
            (
                "og.Collider",
                json!({ "shape": "box", "size": { "x": 20, "y": 1, "z": 20 } }),
            ),
        ],
    );
    let mut last = String::new();
    for i in 0..4 {
        let x = i as f32 * 0.7 - 1.0;
        last = spawn(
            engine,
            [x, 2.0 + i as f32, 0.2 * i as f32],
            &[
                ("og.RigidBody", json!({})),
                (
                    "og.Collider",
                    json!({ "shape": "box", "size": { "x": 0.5, "y": 0.5, "z": 0.5 } }),
                ),
                ("og.Sprite", json!({ "width": 1, "height": 1 })),
            ],
        );
    }
    let script = script.replace("{box}", &last);
    let report = og_engine_probe_commands(engine, script).unwrap();
    assert!(report.scheduled > 0, "{report:?}");
    for _ in 0..120 {
        let answer = value(og_engine_frame(engine, 1000.0 / 60.0));
        if answer.quit == Some(true) {
            break;
        }
    }
    let world = world_dump(engine);
    let outputs = og_engine_take_outputs(engine)
        .into_iter()
        .map(|o| {
            let kind = o.kind;
            let data = match kind.as_str() {
                "json" => {
                    let mut v: Value = serde_json::from_str(&o.data).unwrap();
                    if let Some(systems) = v["systems"].as_array_mut() {
                        for s in systems {
                            s.as_object_mut().unwrap().remove("totalMs");
                        }
                    }
                    v
                }
                _ => json!(o.data.len()),
            };
            (o.file, kind, data)
        })
        .collect();
    let log = og_engine_take_log(engine);
    Run {
        engine,
        hash: world.hash,
        tick: u64::from(world.tick),
        outputs,
        log,
    }
}

#[test]
fn render_dump_distinguishes_the_game_preset_from_the_submitted_frame() {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    set_render_backend(engine, Some(Box::new(Blank::default()))).unwrap();
    og_runtime::og_render_apply_quality(engine, "high".into()).unwrap();
    let dump = || {
        value(og_engine_frame(engine, 1000.0 / 60.0));
        og_engine_probe_commands(engine, "dump_render:frame.json".into()).unwrap();
        value(og_engine_frame(engine, 1000.0 / 60.0));
        let output = og_engine_take_outputs(engine).pop().unwrap();
        serde_json::from_str::<Value>(&output.data).unwrap()["quality"].clone()
    };
    let high = dump();
    assert_eq!(high["recorded"], "high");
    assert_eq!(high["preset"], "high");
    assert_eq!(high["fields"]["giRays"], 96);
    assert_eq!(high["matchesRecorded"], true);
    og_runtime::og_render_set_display(engine, Some(&wire(json!({"quality":"low"})))).unwrap();
    let low = dump();
    assert_eq!(low["recorded"], "high");
    assert_eq!(low["preset"], "low");
    assert_eq!(low["fields"]["giRays"], 32);
    assert_eq!(low["matchesRecorded"], false);
    assert!(low["device"].is_null());
}

#[test]
fn without_a_renderer_the_run_is_the_same_and_its_frames_are_unchecked() {
    let with = run(true, SCRIPT);
    let without = run(false, SCRIPT);

    // The same run: tick, world hash, every dump, the play surface.
    assert!(
        with.tick > 30,
        "the script ran to its quit (tick {})",
        with.tick
    );
    assert_eq!(without.tick, with.tick);
    assert_eq!(
        without.hash, with.hash,
        "rendering never feeds back into simulation"
    );
    // The same dumps, but for why the box's visibility is not known: no
    // renderer, or one that has no cull record yet.
    let why = |r: &Run| -> Value {
        let (_, _, v) = r.outputs.iter().find(|(f, ..)| f == "box.json").unwrap();
        assert_eq!(v["visible"]["reason"], json!("no_cull"), "{v}");
        v["visible"]["detail"].clone()
    };
    assert_eq!(why(&without), json!("the run has no renderer"));
    assert_ne!(why(&with), why(&without));
    let dumps = |r: &Run| -> Vec<(String, Value)> {
        r.outputs
            .iter()
            .filter(|(file, kind, _)| kind == "json" && !file.ends_with(".shot.json"))
            .map(|(f, _, v)| {
                let mut v = v.clone();
                if let Some(seen) = v["visible"].as_object_mut() {
                    seen.remove("detail");
                }
                (f.clone(), v)
            })
            .collect()
    };
    assert_eq!(
        dumps(&without)
            .iter()
            .map(|(f, _)| f.as_str())
            .collect::<Vec<_>>(),
        ["world.json", "box.json", "ui.json"]
    );
    assert_eq!(
        dumps(&without),
        dumps(&with),
        "dump_world, dump_entity and dump_ui"
    );
    assert_eq!(
        og_ui_viewport(without.engine),
        og_ui_viewport(with.engine),
        "the UI lays out on the same play surface"
    );

    // With a renderer: three PNGs and no log line about frames.
    let pngs = |r: &Run| -> Vec<String> {
        r.outputs
            .iter()
            .filter(|(_, kind, _)| kind == "png")
            .map(|(f, _, _)| f.clone())
            .collect()
    };
    assert_eq!(
        pngs(&with),
        ["screenshot-000012.png", "shot.png", "small.png"]
    );
    for run in [&with, &without] {
        let sidecars: Vec<_> = run
            .outputs
            .iter()
            .filter(|(file, _, _)| file.ends_with(".shot.json"))
            .map(|(_, _, data)| data["shot"].as_str().unwrap())
            .collect();
        assert_eq!(sidecars, pngs(run));
    }
    // Without: none, one note per screenshot naming its file, and no warning.
    assert!(pngs(&without).is_empty());
    let warnings: Vec<_> = without.log.iter().filter(|l| l.warning).collect();
    assert!(warnings.is_empty(), "no warnings: {warnings:?}");
    let notes: Vec<&str> = without
        .log
        .iter()
        .map(|l| l.text.as_str())
        .filter(|t| t.contains(og_probe::FRAME_UNCHECKED))
        .collect();
    assert_eq!(
        notes,
        [
            "0.2s screenshot: no renderer, frame unchecked (screenshot-000012.png)",
            "0.3s screenshot: no renderer, frame unchecked (shot.png)",
            "0.35s screenshot: no renderer, frame unchecked (small.png)",
        ]
    );
    assert!(
        !with.log.iter().any(|l| l.text.contains("screenshot")),
        "{:?}",
        with.log
    );

    // The probe says so: hello's tier, capture's null.
    assert_eq!(
        og_engine_probe_hello(without.engine).tier,
        og_runtime::wire::RenderBackend::None
    );
    assert_eq!(
        og_engine_probe_hello(with.engine).tier,
        og_runtime::wire::RenderBackend::Vulkan
    );
    assert_eq!(
        raw(og_engine_probe_capture(
            without.engine,
            None,
            None,
            None,
            None
        )),
        Value::Null
    );
    let frame = og_engine_probe_capture(with.engine, Some(4), Some(4), None, None).unwrap();
    assert_eq!(frame.width, 4);
}

#[test]
fn a_world_without_a_renderer_replays_from_its_snapshot() {
    // No quit: the clock keeps going after the script.
    let r = run(
        false,
        "wait:0.1;seed:7;wait:0.1;screenshot;wait:0.3;advance:1",
    );
    let snap = og_engine_probe_snapshot(r.engine).expect("a snapshot");
    let id = snap.id;
    for _ in 0..30 {
        value(og_engine_frame(r.engine, 1000.0 / 60.0));
    }
    let first = world_dump(r.engine).hash;
    assert_ne!(first, snap.hash, "the world moved after the snapshot");
    assert!(og_engine_probe_restore(r.engine, id));
    for _ in 0..30 {
        value(og_engine_frame(r.engine, 1000.0 / 60.0));
    }
    let again = world_dump(r.engine).hash;
    assert_eq!(
        again, first,
        "the same 30 ticks from the snapshot land on the same hash"
    );
    // The player-facing save envelope refuses old formats, and the refusal
    // does not change this world; a save another engine build wrote, its
    // schemas the same and its checksum valid, loads. The probe's
    // in-process rewind is not this format.
    let save = og_runtime::og_world_snapshot(r.engine, None).unwrap();
    let old = save.replacen("og-save:", "og-save:3:", 1);
    assert!(
        og_runtime::og_world_restore(r.engine, old, None)
            .unwrap_err()
            .contains("base64")
    );
    assert_eq!(world_dump(r.engine).hash, again);
    let compressed = og_core::base64::decode(save.strip_prefix("og-save:").unwrap()).unwrap();
    let mut payload = miniz_oxide::inflate::decompress_to_vec(&compressed).unwrap();
    // Header: magic, tick, checksum, game version; then the
    // length-prefixed engine build identity. Change it, preserving integrity.
    payload[28] = b'x';
    let checksum = og_core::hash::hash_bytes(&payload[24..]);
    payload[12..20].copy_from_slice(&checksum.to_le_bytes());
    let other = format!(
        "og-save:{}",
        og_core::base64::encode(&miniz_oxide::deflate::compress_to_vec(&payload, 6))
    );
    og_runtime::og_world_restore(r.engine, other, None).unwrap();
    og_runtime::og_world_restore(r.engine, save, None).unwrap();
}

/// A run of `script`, up to a hold or its end.
struct Frames {
    /// The ticks drawn.
    ticks: Vec<u64>,
    /// [`Blank::fell`].
    fell: Vec<f32>,
    /// [`Blank::view_fell`].
    view_fell: Vec<f32>,
    end: u64,
    hash: String,
}

fn frames(capture_only: bool, cloth: bool, script: &str) -> Frames {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let blank = Blank::default();
    let (ticks, fell) = (blank.drawn.clone(), blank.fell.clone());
    let view_fell = blank.view_fell.clone();
    set_render_backend(engine, Some(Box::new(blank))).unwrap();
    og_runtime::set_frame_kind(engine, og_runtime::FrameKind::Scripted);
    og_runtime::set_capture_only(engine, capture_only);
    og_engine_write_resource(
        engine,
        "og.PostEffects".into(),
        &wire(json!({ "motionBlurShutter": 0.5 })),
    )
    .unwrap();
    let cube = json!({ "width": 1, "height": 1, "depth": 1 });
    let cube = og_render_box_geometry(engine, Some(&wire(cube))).unwrap() as f64;
    let paint = og_render_standard_material(engine, Some(&wire(json!({})))).unwrap() as f64;
    let ball = og_world_spawn(
        engine,
        Some(&wire(json!({ "position": { "x": 0, "y": 40, "z": 0 } }))),
    )
    .unwrap() as f64;
    for (name, v) in [
        ("og.RigidBody", json!({})),
        ("og.Collider", json!({ "shape": "sphere", "radius": 0.5 })),
        ("og.Mesh", json!({ "geometry": cube, "material": paint })),
    ] {
        og_world_insert(engine, ball, name.into(), Some(&wire(v))).unwrap();
    }
    // A camera that falls with it.
    let along =
        json!({ "follow": ball, "followOffset": { "x": 0, "y": 0, "z": 6 }, "smoothTime": 0 });
    spawn(engine, [0.0, 40.0, 6.0], &[("og.VirtualCamera", along)]);
    if cloth {
        let cloth = json!({ "simulation": "visual" });
        spawn(engine, [5.0, 5.0, 0.0], &[("og.Cloth", cloth)]);
    }
    og_engine_probe_commands(engine, script.into()).unwrap();
    for _ in 0..80 {
        value(og_engine_frame(engine, 1000.0 / 60.0));
    }
    let world = world_dump(engine);
    Frames {
        ticks: ticks.take(),
        fell: fell.take(),
        view_fell: view_fell.take(),
        end: u64::from(world.tick),
        hash: world.hash,
    }
}

#[test]
fn a_capture_only_run_draws_what_keeps_its_captures_whole() {
    // Stands at a tick no multiple of the frames between.
    let script = "wait:0.35;screenshot;wait:0.4;screenshot;pause";
    let (all, some) = (frames(false, false, script), frames(true, false, script));
    assert_eq!((some.end, &some.hash), (all.end, &all.hash));
    assert!(all.ticks.len() >= 45, "{:?}", all.ticks);
    let ticks = &some.ticks;
    assert!(ticks.len() <= 10, "{ticks:?}");
    assert!(ticks.windows(2).all(|w| w[1] - w[0] <= 6), "{ticks:?}");
    assert_eq!(ticks.last(), Some(&some.end), "drawn as it stands");

    // What falls is blurred by its last tick's way, not by its way since a frame.
    assert_eq!(all.fell.len(), 2);
    assert!(
        all.fell[1] > all.fell[0] && all.fell[0] > 0.02,
        "{:?}",
        all.fell
    );
    for (a, b) in all.fell.iter().zip(&some.fell) {
        assert!((a - b).abs() < 1e-3, "{:?} {:?}", all.fell, some.fell);
    }
    // The camera went with it, so it stands sharp before what they fall past.
    for run in [&all, &some] {
        assert_eq!(run.view_fell.len(), 2);
        for (a, b) in run.fell.iter().zip(&run.view_fell) {
            assert!((a - b).abs() < 1e-2, "{:?} {:?}", run.fell, run.view_fell);
        }
    }

    // A step that reads the last frame drawn finds the tick before its own,
    // and what the renderer simulates is given every tick.
    let read = frames(true, false, "wait:0.75;dump_render:frame.json;pause").ticks;
    assert!((1..45).all(|t| read.contains(&t)), "{read:?}");
    let blown = frames(true, true, script).ticks;
    assert!((1..45).all(|t| blown.contains(&t)), "{blown:?}");
}
