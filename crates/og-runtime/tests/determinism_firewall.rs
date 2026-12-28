//! Determinism firewall integration tests.
//!
//! Proves:
//! (a) Changing `og.Audio` volume sliders or `AudioLink::output_latency` never
//!     changes `world_hash()`, and calling `og_audio_output_latency` during a
//!     simulation tick returns `ErrorCode::DeterminismViolation`.
//! (b) Changing host viewport (4:3 vs 16:9) with `ViewportFit`, `CameraZone`,
//!     `VirtualCamera`, and `FramingCamera`, or triggering `og.camera.{shake,punch,kick}`
//!     never changes `world_hash()`, while visibly affecting extracted frames.
//! (c) `World::world_hash() == og_net::state::shared_hash(&world.snapshot())`
//!     and `World::world_hash() == og_net::state::shared_hash(&world.snapshot_with_mode(SnapshotMode::SimOnly))`
//!     with zero hardcoded `SESSION_*` blacklists.

use og_core::{ErrorCode, Reflect, SnapshotMode, StateScope};
use og_ecs::{StateBlock, World, WorldDesc};
use og_render::{Projection, RenderScene, RgbaImage};
use og_runtime::wire::{ToJson, Viewport, WireValue, encode_value};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, call_rpc, og_audio_output_latency, og_camera_kick,
    og_camera_punch, og_camera_shake, og_engine_advance, og_engine_create, og_engine_destroy,
    og_engine_frame, og_engine_write_resource, og_game_game, og_host_begin_bundle, og_net_hash,
    og_server_answer, og_server_query, og_server_result, og_server_take, og_system_define_system,
    og_world_get, og_world_insert, og_world_resource, og_world_restore, og_world_set,
    og_world_snapshot, og_world_spawn, set_audio_latency, set_hooks, set_render_backend,
    set_viewport,
};
use serde_json::{Value, json};
use std::any::Any;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

fn world_hash_hex(engine: u32) -> String {
    let reply = call_rpc(
        engine,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "snapshot", "params": {} }).to_string(),
    );
    let parsed: Value = serde_json::from_str(&reply).expect("valid probe snapshot JSON");
    parsed["result"]["hash"]
        .as_str()
        .unwrap_or_else(|| panic!("expected result.hash in snapshot reply, got: {reply}"))
        .to_string()
}

struct LatencyProbeHooks {
    probe_system: u32,
    observed_err: Rc<RefCell<Option<ErrorCode>>>,
}

impl Hooks for LatencyProbeHooks {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == 0 && call.id == self.probe_system {
            let err = og_audio_output_latency(call.engine)
                .expect_err("outputLatency must fail inside a simulation tick");
            *self.observed_err.borrow_mut() = Some(err.code());
        }
        Ok(Value::Null)
    }

    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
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

#[derive(Clone, Debug)]
struct CapturedCamera {
    projection: Projection,
    position: glam::Vec3,
    shake_offset: glam::Vec2,
    focus: Option<(f32, f32)>,
}

struct CameraRecorder {
    size: (u32, u32),
    out: Rc<RefCell<Option<CapturedCamera>>>,
}

impl RenderBackend for CameraRecorder {
    fn tier(&self) -> String {
        "vulkan".into()
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        *self.out.borrow_mut() = Some(CapturedCamera {
            projection: scene.frame.camera.projection,
            position: scene.frame.camera.position,
            shake_offset: scene.frame.shake.offset,
            focus: (scene.look.post.depth_of_field)
                .map(|dof| (dof.focus_distance, dof.focus_range)),
        });
        Ok(())
    }

    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn audio_volume_and_output_latency_never_change_world_hash_and_sim_tick_refuses_latency() {
    let observed_err = Rc::new(RefCell::new(None));
    set_hooks(Rc::new(LatencyProbeHooks {
        probe_system: 1,
        observed_err: observed_err.clone(),
    }));
    og_host_begin_bundle();
    let sys = og_system_define_system("AudioLatencyProbe".into(), &wire(json!({})), 1);
    let game = og_game_game(Some(&wire(json!({ "seed": 42, "systems": [sys] }))));

    let a = og_engine_create(game, &wire(json!({}))).unwrap();
    let b = og_engine_create(game, &wire(json!({}))).unwrap();

    // Mutate local session volume sliders and host hardware output latency on B only.
    og_engine_write_resource(
        b,
        "og.Audio".into(),
        &wire(json!({ "master": 0.25, "music": 0.1, "sfx": 0.4, "ui": 0.8 })),
    )
    .unwrap();
    set_audio_latency(b, 0.085).unwrap();

    // Outside a simulation tick, presentation queries succeed and return each host's latency.
    assert_eq!(og_audio_output_latency(a).unwrap(), 0.0);
    assert!((og_audio_output_latency(b).unwrap() - 0.085).abs() < 1e-9);

    assert!(og_engine_advance(a, 5).ok);
    assert!(og_engine_advance(b, 5).ok);

    // Inside a simulation tick, calling outputLatency is rejected with DeterminismViolation.
    assert_eq!(
        *observed_err.borrow(),
        Some(ErrorCode::DeterminismViolation),
        "calling og.audio.outputLatency() in a sim tick must return DeterminismViolation"
    );

    // Neither local volume sliders nor hardware latency perturb world_hash or og_net_hash.
    let hash_a = world_hash_hex(a);
    let hash_b = world_hash_hex(b);
    assert_eq!(
        hash_a, hash_b,
        "og.Audio volume and output_latency must never change world_hash"
    );
    assert_eq!(og_net_hash(a), hash_a);
    assert_eq!(og_net_hash(b), hash_b);

    let _ = og_engine_destroy(a);
    let _ = og_engine_destroy(b);
}

#[test]
fn viewport_aspect_and_camera_shakes_never_change_world_hash() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 7 }))));

    let setup = |width: u32, height: u32| -> (u32, Rc<RefCell<Option<CapturedCamera>>>) {
        let eng = og_engine_create(game, &wire(json!({}))).unwrap();
        let captured = Rc::new(RefCell::new(None));
        set_render_backend(
            eng,
            Some(Box::new(CameraRecorder {
                size: (width, height),
                out: captured.clone(),
            })),
        )
        .unwrap();
        set_viewport(
            eng,
            Viewport {
                width: width as f32,
                height: height as f32,
                ..Viewport::default()
            },
        )
        .unwrap();
        og_engine_write_resource(
            eng,
            "og.Camera".into(),
            &wire(json!({
                "orthographic": false,
                "fov": 50.0,
                "zoom": 1.0,
                "viewportFit": "keep4By3"
            })),
        )
        .unwrap();
        // Spawn a FramingCamera entity to prove aspect-aware framing does not mutate ECS.
        let subject = og_world_spawn(
            eng,
            Some(&wire(
                json!({ "position": { "x": 1.0, "y": 2.0, "z": 0.0 } }),
            )),
        )
        .unwrap() as f64;
        og_world_insert(
            eng,
            subject,
            "og.FramingCamera".into(),
            Some(&wire(json!({
                "height": 2.0,
                "beats": [0.0, 0.5, 0.35, 0.5, 15.0, -10.0],
                "time": 0.0,
                "speed": 1.0
            }))),
        )
        .unwrap();
        (eng, captured)
    };

    // Portrait 3:4 (triggers keep4By3 zoom) vs widescreen 16:9.
    let (eng_narrow, cap_narrow) = setup(600, 800);
    let (eng_wide, cap_wide) = setup(1920, 1080);

    // Trigger presentation-only camera shake, punch and kick on wide engine only.
    og_camera_shake(eng_wide, 0.9).unwrap();
    og_camera_punch(eng_wide, 0.35).unwrap();
    og_camera_kick(
        eng_wide,
        &wire(json!({ "x": 1.0, "y": 0.0, "z": 0.0 })),
        0.5,
    )
    .unwrap();

    assert!(og_engine_frame(eng_narrow, 1000.0 / 60.0).ok);
    assert!(og_engine_frame(eng_wide, 1000.0 / 60.0).ok);
    assert!(og_engine_advance(eng_narrow, 3).ok);
    assert!(og_engine_advance(eng_wide, 3).ok);
    assert!(og_engine_frame(eng_narrow, 1000.0 / 60.0).ok);
    assert!(og_engine_frame(eng_wide, 1000.0 / 60.0).ok);

    // Extracted presentation frames genuinely reflect different aspects & camera feel.
    let narrow_cam = cap_narrow.borrow().clone().expect("narrow frame rendered");
    let wide_cam = cap_wide.borrow().clone().expect("wide frame rendered");
    assert_ne!(
        narrow_cam.projection, wide_cam.projection,
        "keep4By3 + punch must affect extracted frame projection"
    );
    assert_ne!(
        narrow_cam.position, wide_cam.position,
        "FramingCamera + kick must affect extracted frame position"
    );
    assert_eq!(narrow_cam.shake_offset, glam::Vec2::ZERO);

    // Simulation world_hash and og_net_hash remain bit-identical across viewports and shakes!
    let hash_narrow = world_hash_hex(eng_narrow);
    let hash_wide = world_hash_hex(eng_wide);
    assert_eq!(
        hash_narrow, hash_wide,
        "host viewport aspect and camera shakes must never change world_hash"
    );
    assert_eq!(og_net_hash(eng_narrow), hash_narrow);
    assert_eq!(og_net_hash(eng_wide), hash_wide);

    let _ = og_engine_destroy(eng_narrow);
    let _ = og_engine_destroy(eng_wide);
}

/// Which shot a machine shows is its own: a cut and its blend on one of two
/// peers leave them agreed, and a save still brings back what the game wrote
/// on the shots.
#[test]
fn a_shot_one_peer_cuts_to_never_changes_world_hash_and_a_save_keeps_the_shots() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 7 }))));
    let shot = |engine: u32, x: f32, fields: Value| {
        let at = json!({ "position": { "x": x, "y": 2.0, "z": 5.0 } });
        let entity = og_world_spawn(engine, Some(&wire(at))).unwrap() as f64;
        og_world_insert(
            engine,
            entity,
            "og.VirtualCamera".into(),
            Some(&wire(fields)),
        )
        .unwrap();
        entity
    };
    let [(a, _), (b, close)] = [(); 2].map(|()| {
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        shot(engine, 0.0, json!({ "priority": 10 }));
        let close = shot(engine, 4.0, json!({ "priority": 3, "enabled": false }));
        // A shared world is not heard from its camera: one of the game's own ears.
        let ear = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(engine, ear, "og.AudioListener".into(), None).unwrap();
        assert!(og_engine_advance(engine, 1).ok);
        (engine, close)
    });
    let live = |engine: u32| {
        let brain = og_world_resource(engine, "og.CameraBrain".into()).unwrap();
        brain.to_json()["live"].as_f64().unwrap()
    };

    og_engine_write_resource(b, "og.CameraBrain".into(), &wire(json!({ "solo": close }))).unwrap();
    for tick in 0..3 {
        assert!(og_engine_advance(a, 1).ok);
        assert!(og_engine_advance(b, 1).ok);
        assert_eq!(og_net_hash(a), og_net_hash(b), "{tick} ticks into the shot");
        assert_eq!(world_hash_hex(a), world_hash_hex(b));
    }
    assert_eq!(live(b), close);
    assert_ne!(live(a), close);
    let save = og_world_snapshot(b, None).unwrap();
    let decoded = |save: &str| {
        let bytes = og_runtime::save_snapshot_bytes(save).unwrap();
        og_net::state::Snapshot::decode(&bytes).unwrap()
    };
    let (mine, theirs) = (
        decoded(&og_world_snapshot(a, None).unwrap()),
        decoded(&save),
    );
    assert!(!og_net::state::diff(&mine, &theirs).differs);

    let changed = wire(json!({ "priority": 30, "enabled": true }));
    og_world_set(b, close, "og.VirtualCamera".into(), &changed).unwrap();
    assert!(og_engine_advance(b, 1).ok);
    og_world_restore(b, save, None).unwrap();
    let kept = og_world_get(b, close, "og.VirtualCamera".into())
        .unwrap()
        .to_json();
    assert_eq!(
        (&kept["priority"], &kept["enabled"]),
        (&json!(3), &json!(false))
    );
    assert_eq!(og_net_hash(a), og_net_hash(b), "restored");

    let _ = og_engine_destroy(a);
    let _ = og_engine_destroy(b);
}

/// A shot's focus is drawn on the machine that shows it: og.PostEffects keeps
/// what the game wrote, and draws it again once no shot has focus.
#[test]
fn a_shot_with_focus_is_drawn_by_its_own_peer_alone() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 7 }))));
    let [(a, seen_a, _), (b, seen_b, close)] = [(); 2].map(|()| {
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        let seen = Rc::new(RefCell::new(None));
        let recorder = CameraRecorder {
            size: (1280, 720),
            out: seen.clone(),
        };
        set_render_backend(engine, Some(Box::new(recorder))).unwrap();
        let post = json!({ "depthOfField": true, "dofFocusDistance": 20.0, "dofFocusRange": 6.0 });
        og_engine_write_resource(engine, "og.PostEffects".into(), &wire(post)).unwrap();
        let [_, close] = [
            json!({ "priority": 10, "blendTime": 0.0 }),
            json!({ "enabled": false, "focus": 3.0, "focusRange": 0.5, "blendTime": 0.0 }),
        ]
        .map(|shot| {
            let entity = og_world_spawn(engine, None).unwrap() as f64;
            og_world_insert(engine, entity, "og.VirtualCamera".into(), Some(&wire(shot))).unwrap();
            entity
        });
        // A shared world is not heard from its camera: one of the game's own ears.
        let ear = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(engine, ear, "og.AudioListener".into(), None).unwrap();
        (engine, seen, close)
    });
    let post = |engine: u32| {
        let post = og_world_resource(engine, "og.PostEffects".into()).unwrap();
        post.to_json()
    };
    let wrote = post(a);
    for (solo, focus) in [(close, (3.0, 0.5)), (0.0, (20.0, 6.0))] {
        og_engine_write_resource(b, "og.CameraBrain".into(), &wire(json!({ "solo": solo })))
            .unwrap();
        for engine in [a, b] {
            assert!(og_engine_advance(engine, 2).ok);
            assert!(og_engine_frame(engine, 1000.0 / 60.0).ok);
        }
        let drawn =
            |seen: &Rc<RefCell<Option<CapturedCamera>>>| seen.borrow().clone().unwrap().focus;
        assert_eq!(drawn(&seen_b), Some(focus));
        assert_eq!(drawn(&seen_a), Some((20.0, 6.0)));
        assert_eq!((post(a), post(b)), (wrote.clone(), wrote.clone()));
        assert_eq!(og_net_hash(a), og_net_hash(b));
    }
    let _ = og_engine_destroy(a);
    let _ = og_engine_destroy(b);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "TestSimComp")]
struct TestSimComp {
    x: f32,
    hp: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "TestSimRes")]
struct TestSimRes {
    score: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "TestSessionRes")]
struct TestSessionRes {
    local_volume: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "TestSimEvent")]
struct TestSimEvent {
    code: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "TestSessionEvent")]
struct TestSessionEvent {
    key: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "TestSimTag")]
struct TestSimTag;

struct ScopedBlock {
    scope: StateScope,
    value: u32,
}

impl StateBlock for ScopedBlock {
    fn scope(&self) -> StateScope {
        self.scope
    }

    fn save(&self, writer: &mut dyn Write) -> og_core::Result<()> {
        writer
            .write_all(&self.value.to_le_bytes())
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        let arr: [u8; 4] = bytes
            .try_into()
            .map_err(|_| og_core::Error::new(og_core::ErrorKind::Parse, "expected 4 bytes"))?;
        Ok(Box::new(u32::from_le_bytes(arr)))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        self.value = decoded
            .and_then(|d| d.downcast::<u32>().ok())
            .map_or(0, |v| *v);
    }

    fn shift(&mut self, _: &og_ecs::Shift) {}

    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        self.decode(bytes)?;
        Ok(og_core::block_form::BlockForm::Global)
    }
}

#[test]
fn world_hash_equals_og_net_shared_hash_for_full_and_sim_only_snapshots() {
    let make_world = |local_vol: f32, session_block_val: u32| -> World {
        let mut w = World::new(&WorldDesc {
            tick_rate: 60,
            seed: 99,
        })
        .unwrap();
        w.register::<TestSimComp>().unwrap();
        w.register::<TestSimRes>().unwrap();
        w.register_scoped::<TestSessionRes>(StateScope::Session)
            .unwrap();
        w.register::<TestSimEvent>().unwrap();
        w.register_scoped::<TestSessionEvent>(StateScope::Session)
            .unwrap();
        let tag_id = w.register::<TestSimTag>().unwrap();
        w.insert_resource(TestSimRes { score: 123 }).unwrap();
        w.insert_resource(TestSessionRes {
            local_volume: local_vol,
        })
        .unwrap();
        let e = w.spawn((TestSimComp { x: 4.5, hp: 10 },)).unwrap();
        w.set_name(e, "hero").unwrap();
        w.add_tag(e, tag_id).unwrap();
        w.send(TestSimEvent { code: 7 }).unwrap();
        w.send(TestSessionEvent {
            key: session_block_val,
        })
        .unwrap();
        w.add_state_block(
            "test.sim_block",
            Box::new(ScopedBlock {
                scope: StateScope::Sim,
                value: 0xDEAD_BEEF,
            }),
        )
        .unwrap();
        w.add_state_block(
            "test.session_block",
            Box::new(ScopedBlock {
                scope: StateScope::Session,
                value: session_block_val,
            }),
        )
        .unwrap();
        w
    };

    let world_a = make_world(1.0, 11);
    let mut world_b = make_world(0.15, 999);

    let full_a = world_a.snapshot();
    let sim_a = world_a.snapshot_with_mode(SnapshotMode::SimOnly);
    let full_b = world_b.snapshot();
    let sim_b = world_b.snapshot_with_mode(SnapshotMode::SimOnly);

    // World::world_hash() == og_net::state::shared_hash() for BOTH Full and SimOnly snapshots.
    assert_eq!(
        world_a.world_hash(),
        og_net::state::shared_hash(&full_a).unwrap(),
        "world_hash must equal og_net::shared_hash on Full snapshot"
    );
    assert_eq!(
        world_a.world_hash(),
        og_net::state::shared_hash(&sim_a).unwrap(),
        "world_hash must equal og_net::shared_hash on SimOnly snapshot"
    );
    assert_eq!(world_a.world_hash(), world_b.world_hash());
    assert_eq!(
        og_net::state::shared_hash(&full_a).unwrap(),
        og_net::state::shared_hash(&full_b).unwrap()
    );
    assert_eq!(
        og_net::state::shared_hash(&sim_a).unwrap(),
        og_net::state::shared_hash(&sim_b).unwrap()
    );

    // SimOnly snapshot decodes cleanly in og-net and diffs as identical with Full snapshot.
    let decoded_sim = og_net::state::Snapshot::decode(&sim_a).unwrap();
    let decoded_full = og_net::state::Snapshot::decode(&full_b).unwrap();
    let diff = og_net::state::diff(&decoded_sim, &decoded_full);
    assert!(
        !diff.differs,
        "SimOnly and Full snapshots must diff equal on Sim state"
    );

    // Mutate Sim state in world_b, then restore world_a's SimOnly snapshot into world_b:
    // Sim state restores identically while world_b keeps its own Session resource!
    world_b.resource_mut::<TestSimRes>().unwrap().score = 9999;
    assert_ne!(world_a.world_hash(), world_b.world_hash());
    world_b.restore(&sim_a).unwrap();
    assert_eq!(world_b.world_hash(), world_a.world_hash());
    assert_eq!(world_b.resource::<TestSimRes>().unwrap().score, 123);
    assert_eq!(
        world_b.resource::<TestSessionRes>().unwrap().local_volume,
        0.15,
        "restoring a SimOnly snapshot must preserve the peer's live Session resources"
    );
}

#[test]
fn a_session_event_a_game_system_names_stays_outside_the_hash() {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    // Naming og.ServerAnswered in a system registers it with the world before
    // the systems, the path a lazy session record took into the hash.
    let reads = wire(json!({
        "reads": [{ "kind": "event", "name": "og.ServerAnswered" }],
        "writes": []
    }));
    let sys = og_system_define_system("Answers".into(), &reads, 1);
    let game = og_game_game(Some(&wire(json!({ "seed": 5, "systems": [sys] }))));
    let a = og_engine_create(game, &wire(json!({}))).unwrap();
    let b = og_engine_create(game, &wire(json!({}))).unwrap();

    // Only b's server answers: an answer is this peer's alone.
    let request = og_server_query(b, "board.today".into(), None).unwrap();
    assert_eq!(og_server_take(b).len(), 1);
    assert!(og_server_answer(
        b,
        request,
        &wire(json!({ "ok": true, "data": { "day": 1 } }))
    ));
    assert!(og_engine_advance(a, 1).ok);
    assert!(og_engine_advance(b, 1).ok);
    assert!(og_server_result(b, request).is_some_and(|r| r.ok));

    assert_eq!(
        og_net_hash(a),
        og_net_hash(b),
        "a session event in one peer's queue must not change og.net.hash"
    );
    assert_eq!(world_hash_hex(a), world_hash_hex(b));
    let _ = og_engine_destroy(a);
    let _ = og_engine_destroy(b);
}

/// A command that despawns a named entity, and a system in the same tick
/// that spawns another under that name (a restart): the new entity keeps
/// the name in the world, as a fresh start's does.
#[test]
fn a_name_given_again_in_the_tick_after_its_despawn_stays() {
    const TOOLS: u32 = 1;
    const AGAIN: u32 = 2;
    struct Restart;
    impl Hooks for Restart {
        fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
            if call.kind == og_api::host::DISPATCH_SYSTEM && call.id == TOOLS {
                if og_runtime::og_world_find(call.engine, "hoe".into()).is_none() {
                    og_world_spawn(
                        call.engine,
                        Some(&wire(json!({ "name": "hoe", "bare": true }))),
                    )?;
                }
            } else if call.kind == og_api::host::DISPATCH_COMMAND && call.id == AGAIN {
                let hoe = og_runtime::og_world_find(call.engine, "hoe".into()).ok_or("no hoe")?;
                og_runtime::og_world_despawn(call.engine, hoe as f64)?;
            }
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            Fetch::Failed(path.into())
        }
    }
    set_hooks(Rc::new(Restart));
    og_host_begin_bundle();
    og_runtime::og_commands_register("again_hoe".into(), AGAIN, Some(&wire(json!({})))).unwrap();
    let access = wire(json!({ "reads": [], "writes": [] }));
    let sys = og_system_define_system("Tools".into(), &access, TOOLS);
    let game = og_game_game(Some(&wire(json!({ "seed": 3, "systems": [sys] }))));
    let e = og_engine_create(game, &wire(json!({}))).unwrap();
    assert!(og_engine_advance(e, 2).ok);
    let first = og_runtime::og_world_find(e, "hoe".into()).unwrap();
    // The command runs as the next tick starts; the system names the new hoe in it.
    call_rpc(
        e,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "commands", "params": { "script": "again_hoe" } })
            .to_string(),
    );
    assert!(og_engine_advance(e, 1).ok);
    let again = og_runtime::og_world_find(e, "hoe".into()).unwrap();
    assert_ne!(again, first, "the command despawned the first hoe");
    let world =
        og_net::state::Snapshot::decode(&og_runtime::world_snapshot_bytes(e).unwrap()).unwrap();
    assert_eq!(
        world.names,
        vec![(again, "hoe".to_owned())],
        "the world names the new hoe"
    );
    let _ = og_engine_destroy(e);
}

/// A geometry and a material made again, after other assets, name what
/// the first ones did; a handle reads as its field's column, so a
/// material that shares a geometry's number never borrows its name.
#[test]
fn a_handle_made_again_names_what_the_first_did() {
    use og_runtime::{og_render_box_geometry, og_render_standard_material, world_handle_names};
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 4 }))));
    let e = og_engine_create(game, &wire(json!({}))).unwrap();
    let cube = |w: f64| og_render_box_geometry(e, Some(&wire(json!({ "width": w })))).unwrap();
    let red = || {
        og_render_standard_material(
            e,
            Some(&wire(json!({ "color": { "r": 1, "g": 0, "b": 0 } }))),
        )
        .unwrap()
    };
    let (first, paint) = (cube(1.0), red());
    let (_, again, repaint) = (cube(2.0), cube(1.0), red());
    let names = |field: &str, h: u64| world_handle_names(e, "og.Mesh", field, h);
    assert_ne!(first, again);
    assert!(!names("geometry", first).is_empty());
    assert_eq!(names("geometry", first), names("geometry", again));
    assert_ne!(names("geometry", first), names("geometry", cube(3.0)));
    assert_eq!(names("material", paint), names("material", repaint));
    // The first geometry and material share a number: each reads its own.
    assert_eq!(first, paint);
    assert_ne!(names("geometry", first), names("material", paint));
    let _ = og_engine_destroy(e);
}
