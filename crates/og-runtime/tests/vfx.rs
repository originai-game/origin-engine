//! og.Vfx: a composed effect spawned with one call sends its events on the
//! ticks their times land on (once each, and again after a restore), draws
//! each element only inside its window, and despawns at its end.

use og_render::RenderScene;
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame, og_game_game,
    og_host_begin_bundle, og_load_vfx, og_system_define_system, og_vfx_info, og_vfx_spawn,
    og_world_alive, og_world_events, og_world_get_tick, og_world_restore, og_world_snapshot,
    set_hooks, set_render_backend,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

const WATCH: u32 = 1;

fn project() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("og-runtime-vfx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        crate::init_project(&root);
        let write = |path: &str, bytes: &str| {
            let p = root.join("content").join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, format!("import {{file,ref}} from '@origingame/engine/author';\nexport default {bytes};\n")).unwrap();
        };
        write(
            "fx/sparks.ts",
            "file.particles({rate:40,lifetime:[0.2,0.2],speed:[2,2]})",
        );
        write(
            "fx/shock.ts",
            "file.effect({fresnel:{power:2},alpha:{kind:'curve',keys:[[0,1],[1,0]]}})",
        );
        // 0.5 s: sparks for its first 0.2 s, an impact at 0.1 s with a ring,
        // a light and a shake, a second event at 0.3 s.
        write(
            "fx/hit.ts",
            "file.vfx({duration:0.5,events:[{time:0.1,name:'impact'},{time:0.3,name:'linger'}],elements:[
             {life:0.2,node:{kind:'emitter',asset:ref('base/fx/sparks')}},
             {at:0.1,life:0.2,node:{kind:'mesh',shape:{kind:'ring'},effect:ref('base/fx/shock'),scale:{kind:'curve',keys:[[0,0.5],[1,2]]}}},
             {at:0.1,life:0.2,node:{kind:'light',intensity:{kind:'curve',keys:[[0,10],[1,0]]}}},
             {at:0.1,node:{kind:'shake',trauma:0.2}}]})",
        );
        // A checked pixel effect: 6 frames at 12 fps, its impact on
        // frame 3 (0.25 s), played 0.1 s into a composed effect.
        std::fs::create_dir_all(root.join("content/fx")).unwrap();
        std::fs::write(
            root.join("content/fx/burst.ts"),
            "import {file} from '@origingame/engine/author';\nexport default file.vfx2d({impact: 0.25, recipe: {w: 16, h: 32, frames: 6, fps: 12, layers: [{type: 'flash', r: 0.8, dur: 1}]}});\n",
        )
        .unwrap();
        write(
            "fx/pixel.ts",
            "file.vfx({duration:1,elements:[{at:0.1,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:2}}]})",
        );
        // A sound 0.1 s in, its playback rate picked from a range.
        let pcm: Vec<f32> = (0..2400)
            .map(|i| og_core::math::sin(i as f32 * 0.1) * 0.25)
            .collect();
        let p = root.join("assets/sfx/blip.wav");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, og_audio::wav(&pcm, 1, 48_000)).unwrap();
        write(
            "sfx/blip.ts",
            "file.import({kind:'sound',source:'assets/sfx/blip.wav'})",
        );
        write(
            "fx/loud.ts",
            "file.vfx({duration:0.4,elements:[{at:0.1,node:{kind:'sound',asset:ref('base/sfx/blip'),volume:0.8,pitch:[0.9,1.1]}}]})",
        );
        // A ring only in a critical instance (its param above 0).
        write(
            "fx/crit.ts",
            "file.vfx({duration:0.4,params:[{name:'crit',default:0}],elements:[{life:0.4,when:'crit',node:{kind:'mesh',shape:{kind:'ring'},effect:ref('base/fx/shock')}},{life:0.4,node:{kind:'light'}}]})",
        );
        // RenderSettings.maxVfx's effects: 100 particle slots each, two
        // seconds one-shot or looping every second.
        write(
            "fx/ember.ts",
            "file.particles({maxParticles:100,rate:20,lifetime:[1,1]})",
        );
        write(
            "fx/pop.ts",
            "file.vfx({duration:2,elements:[{node:{kind:'emitter',asset:ref('base/fx/ember')}}]})",
        );
        write(
            "fx/hum.ts",
            "file.vfx({duration:1,looping:true,elements:[{node:{kind:'emitter',asset:ref('base/fx/ember')}}]})",
        );
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        root
    })
}

/// (tick read, name, time) of every og.VfxEvent.
type Seen = Rc<RefCell<Vec<(u32, String, f64)>>>;

struct Game(Seen);

impl Hooks for Game {
    fn dispatch(&self, call: &Dispatch) -> Result<String, String> {
        if call.kind == 0 && call.id == WATCH {
            let evs = og_world_events(call.engine, "og.VfxEvent".into());
            let tick = og_world_get_tick(call.engine);
            for e in &evs {
                self.0.borrow_mut().push((
                    tick,
                    e["name"].as_str().unwrap_or_default().to_string(),
                    e["time"].as_f64().unwrap(),
                ));
            }
        }
        Ok(String::new())
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(format!("{path}: {e}")),
        }
    }
}

/// Per frame: the scene's tick and its particle systems, effect meshes,
/// lights and (width, height) of its sprites.
type Drawn = Rc<RefCell<Vec<(u64, usize, usize, usize, Vec<(f32, f32)>)>>>;

struct Recorder(Drawn, og_render::FrameStats);

impl RenderBackend for Recorder {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.0.borrow_mut().push((
            scene.frame.tick,
            scene.effects.particles.len(),
            scene.effects.effect_meshes.len(),
            scene.lighting.lights.len(),
            scene
                .sprite
                .sprites
                .iter()
                .map(|s| (s.size.x, s.size.y))
                .collect(),
        ));
        // Stats that follow the scene, so the render dump can be checked
        // against the frame that made them.
        self.1 = og_render::FrameStats {
            draw_calls: 3 + 2 * scene.effects.effect_meshes.len() as u32,
            particle_systems: scene.effects.particles.len() as u32,
            particle_capacity: 64 * scene.effects.particles.len() as u32,
            transparent_draws: scene.effects.effect_meshes.len() as u32,
            ..Default::default()
        };
        Ok(())
    }
    fn frame_stats(&self) -> og_render::FrameStats {
        self.1
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

fn value(text: String) -> Value {
    let v: Value = serde_json::from_str(&text).expect("wire JSON");
    assert_eq!(v["ok"], json!(true), "{text}");
    v["value"].clone()
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&v)
}

fn ticks(engine: u32, n: u32) {
    let goal = og_world_get_tick(engine) + n;
    while og_world_get_tick(engine) < goal {
        value(og_engine_frame(engine, 1000.0 / 60.0));
    }
}

#[test]
fn a_spawned_effect_sends_its_events_draws_its_elements_and_ends() {
    let seen = Seen::default();
    set_hooks(Rc::new(Game(seen.clone())));
    og_host_begin_bundle();
    let watch = og_system_define_system(
        "Watch".into(),
        &wire(json!({ "reads": [{ "kind": "event", "name": "og.VfxEvent" }], "writes": [] })),
        WATCH,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 5, "systems": [watch] }))));
    let options = json!({ "root": project().to_str().unwrap() }).to_string();
    let engine = value(og_engine_create(game, options)).as_u64().unwrap() as u32;
    let drawn = Drawn::default();
    set_render_backend(
        engine,
        Some(Box::new(Recorder(drawn.clone(), Default::default()))),
    )
    .unwrap();
    ticks(engine, 1);

    let hit = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    let info = og_vfx_info(engine, hit.as_f64().unwrap()).unwrap();
    assert_eq!(info.events, vec!["impact", "linger"]);
    assert!((info.impact as f64 - 0.1).abs() < 1e-6);

    let start = og_world_get_tick(engine);
    let e = og_vfx_spawn(
        engine,
        Some(&wire(
            json!({ "asset": hit, "position": { "x": 0, "y": 1, "z": 0 } }),
        )),
    )
    .unwrap()
    .as_f64()
    .unwrap();
    let snap = og_world_snapshot(engine, None)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string();
    // The render dump reports what the backend says the frame cost (the
    // effect's preview and cost sheets read it): at 0.2 s, its sparks and
    // its ring.
    ticks(engine, 12);
    og_runtime::og_engine_probe_commands(engine, "0:dump_render".into());
    ticks(engine, 1);
    let outputs: Value = serde_json::from_str(&og_runtime::og_engine_take_outputs(engine)).unwrap();
    let dump: Value = outputs
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "json")
        .map(|o| serde_json::from_str(o["data"].as_str().unwrap()).unwrap())
        .expect("a render dump");
    assert_eq!(
        (
            &dump["draws"],
            &dump["transparentDraws"],
            &dump["particles"]
        ),
        (
            &json!(5),
            &json!(1),
            &json!({ "systems": 1, "capacity": 64, "cpu": 0 })
        ),
        "{dump}"
    );
    og_world_restore(engine, snap.clone(), None).unwrap();
    seen.borrow_mut().clear();
    drawn.borrow_mut().clear();
    ticks(engine, 40);
    let first = seen.borrow().clone();
    let names: Vec<&str> = first.iter().map(|s| s.1.as_str()).collect();
    assert_eq!(names, ["impact", "linger"], "each event once: {first:?}");
    // 0.2 s apart at 60 ticks a second, the impact 6 ticks after the start
    // (read the tick after it is sent).
    assert_eq!(first[1].0 - first[0].0, 12, "{first:?}");
    assert!(
        (6..=8).contains(&(first[0].0 - start)),
        "impact at tick {} of a start at {start}",
        first[0].0
    );
    // Ended (0.5 s): its entity is gone.
    assert!(!og_world_alive(engine, e), "despawned at its end");

    // The ring and the light only between 0.1 and 0.3 s; sparks from the
    // start, none drawn once the effect is gone.
    let d = drawn.borrow().clone();
    let at = |s: f64| -> (usize, usize, usize) {
        let t = start as u64 + (s * 60.0).round() as u64;
        let f = d
            .iter()
            .find(|f| f.0 == t)
            .unwrap_or_else(|| panic!("no frame at {t}: {d:?}"));
        (f.1, f.2, f.3)
    };
    assert_eq!(at(0.05), (1, 0, 0), "sparks alone before the impact");
    assert_eq!(at(0.2), (1, 1, 1), "the ring and the light after it");
    assert_eq!(at(0.4).1 + at(0.4).2, 0, "the ring and light are over");
    assert_eq!(d.last().map(|f| (f.1, f.2, f.3)), Some((0, 0, 0)));
    assert!(d.iter().all(|f| f.4.is_empty()), "no sprite: {d:?}");

    // A restore to just after the spawn sends the same events again.
    seen.borrow_mut().clear();
    og_world_restore(engine, snap, None).unwrap();
    ticks(engine, 40);
    let again: Vec<(u32, String)> = seen.borrow().iter().map(|s| (s.0, s.1.clone())).collect();
    let first: Vec<(u32, String)> = first.into_iter().map(|s| (s.0, s.1)).collect();
    assert_eq!(first, again, "a restore replays the effect's events");
}

#[test]
fn vfx_time_group_layers_and_particle_system_tints() {
    #[derive(Clone, Default)]
    struct Snapshot {
        particle_layers: Vec<u32>,
        mesh_layers: Vec<u32>,
        particle_tints: Vec<(glam::Vec3, f32, f32)>,
    }
    struct Probe(Rc<RefCell<Snapshot>>);
    impl RenderBackend for Probe {
        fn tier(&self) -> String {
            "none".into()
        }
        fn size(&self) -> (u32, u32) {
            (320, 180)
        }
        fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
            let mut s = self.0.borrow_mut();
            s.particle_layers = scene.effects.particle_layers.clone();
            s.mesh_layers = scene
                .effects
                .effect_meshes
                .iter()
                .map(|m| m.layers)
                .collect();
            s.particle_tints = scene
                .effects
                .particles
                .iter()
                .map(|p| (p.tint, p.emission, p.hue))
                .collect();
            Ok(())
        }
        fn frame_stats(&self) -> og_render::FrameStats {
            Default::default()
        }
        fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
            None
        }
    }

    let seen = Seen::default();
    set_hooks(Rc::new(Game(seen.clone())));
    og_host_begin_bundle();
    let watch = og_system_define_system(
        "Watch".into(),
        &wire(json!({ "reads": [{ "kind": "event", "name": "og.VfxEvent" }], "writes": [] })),
        WATCH,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 9, "systems": [watch] }))));
    let options = json!({ "root": project().to_str().unwrap() }).to_string();
    let engine = value(og_engine_create(game, options)).as_u64().unwrap() as u32;
    let snap = Rc::new(RefCell::new(Snapshot::default()));
    set_render_backend(engine, Some(Box::new(Probe(snap.clone())))).unwrap();

    // Register TimeGroups and slow group 1 to half speed.
    og_runtime::og_time_set_group_scale(engine, 1, 0.5).unwrap();
    ticks(engine, 1);

    // 1. og.Vfx with layers = 4 in TimeGroup 1 (half speed): events & despawn take ~2x ticks.
    let hit = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    let start = og_world_get_tick(engine);
    let vfx_ent = og_vfx_spawn(engine, Some(&wire(json!({ "asset": hit, "layers": 4 }))))
        .unwrap()
        .as_f64()
        .unwrap();
    og_runtime::og_world_insert(
        engine,
        vfx_ent,
        "og.TimeGroup".into(),
        Some(&wire(json!({ "group": 1 }))),
    )
    .unwrap();

    // At 0.5x speed, hit (duration 0.5 s -> 1.0 s real = 60 ticks) has impact around tick +12
    // and mesh active around tick +12..+36 (0.1..0.3 s scaled).
    ticks(engine, 24);
    assert!(
        og_world_alive(engine, vfx_ent),
        "half-speed VFX still alive at 24 ticks"
    );
    {
        let s = snap.borrow();
        assert!(
            s.particle_layers.contains(&4),
            "Vfx layers must reach particle_layers: {:?}",
            s.particle_layers
        );
        assert!(
            s.mesh_layers.contains(&4),
            "Vfx layers must reach effect_meshes: {:?}",
            s.mesh_layers
        );
    }

    // Freeze group 1 (hitstop) for 10 ticks: no new events should fire and entity must stay alive.
    let before_freeze = seen.borrow().len();
    assert_eq!(
        before_freeze, 1,
        "only impact should have fired by 24 ticks at 0.5x"
    );
    og_runtime::og_time_set_group_scale(engine, 1, 0.0).unwrap();
    ticks(engine, 10);
    assert_eq!(
        seen.borrow().len(),
        before_freeze,
        "frozen TimeGroup must pause Vfx events"
    );
    assert!(
        og_world_alive(engine, vfx_ent),
        "frozen VFX must not despawn"
    );

    // Resume at full speed: linger fires once and VFX despawns cleanly.
    og_runtime::og_time_set_group_scale(engine, 1, 1.0).unwrap();
    ticks(engine, 30);
    let names: Vec<String> = seen.borrow().iter().map(|s| s.1.clone()).collect();
    assert_eq!(
        names,
        vec!["impact", "linger"],
        "resumed VFX fires each event once"
    );
    assert!(
        seen.borrow()[0].0 - start >= 12,
        "half-speed impact must land around 12+ ticks, got {}",
        seen.borrow()[0].0 - start
    );
    assert!(
        !og_world_alive(engine, vfx_ent),
        "resumed VFX despawns at end"
    );

    // 2. og.ParticleSystem tint, emission, and hue propagate to RenderScene.
    let em = og_runtime::og_load_emitter(engine, "base/fx/sparks".into()).unwrap();
    let pe = og_runtime::og_world_spawn(engine, None)
        .unwrap()
        .as_f64()
        .unwrap();
    og_runtime::og_world_insert(
        engine,
        pe,
        "og.ParticleSystem".into(),
        Some(&wire(json!({
            "emitter": em,
            "tint": { "r": 0.25, "g": 0.5, "b": 0.75 },
            "emission": 0.4,
            "hue": 1.25
        }))),
    )
    .unwrap();
    ticks(engine, 2);
    let s = snap.borrow();
    assert!(
        s.particle_tints.iter().any(|&(tint, emission, hue)| {
            (tint - glam::Vec3::new(0.25, 0.5, 0.75)).length() < 1e-4
                && (emission - 0.4).abs() < 1e-4
                && (hue - 1.25).abs() < 1e-4
        }),
        "ParticleSystem tint/emission/hue must reach RenderScene: {:?}",
        s.particle_tints
    );
}
