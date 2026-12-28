//! og.Vfx: a composed effect spawned with one call sends its events on the
//! ticks their times land on (once each, and again after a restore), draws
//! each element only inside its window, and despawns at its end. It plays
//! on one clock (the global scale times its group's, through hit stop), is
//! stopped by its stopTick and ends once what it left lived out, and plays
//! each of its parts to that part's own end.

use og_render::RenderScene;
use og_runtime::wire::WireValue;
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame, og_game_game,
    og_host_begin_bundle, og_load_vfx, og_system_define_system, og_vfx_info, og_vfx_select,
    og_vfx_spawn, og_world_alive, og_world_events, og_world_get_tick, og_world_restore,
    og_world_snapshot, set_hooks, set_render_backend,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

const WATCH: u32 = 1;
/// A system that reads og.VfxEnded, recorded as `ended`.
const WATCH_END: u32 = 2;

pub(crate) fn project() -> &'static Path {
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
        write(
            "rig.ts",
            "file.model({kind:'geometry',desc:{conform:'off',items:[
              {name:'root',input:{kind:'pivot',desc:{transform:{position:[1,0,0]}}}},
              {name:'panel',input:{kind:'part',desc:{pivot:'root',geometry:{kind:'boxGeometry',desc:{width:1,height:2,depth:0.5}}}}}
            ],options:{animation:{clips:[{name:'open',channels:[
              {node:'panel',path:'translation',keys:[{time:0,values:[0,0,0]},{time:0.1,values:[2,0,0]}]}
            ]}]}}}})",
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
        // frame 3 (0.6 of the way, 0.25 s), played 0.1 s into a composed
        // effect.
        std::fs::create_dir_all(root.join("content/fx")).unwrap();
        std::fs::write(
            root.join("content/fx/burst.ts"),
            "import {file} from '@origingame/engine/author';\nexport default file.vfx2d({recipe: {impact: 0.6, w: 16, h: 32, frames: 6, fps: 12, layers: [{type: 'flash', r: 0.8, dur: 1}]}});\n",
        )
        .unwrap();
        write(
            "fx/pixel.ts",
            "file.vfx({duration:1,elements:[{at:0.1,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:2}}]})",
        );
        write(
            "fx/last.ts",
            "file.vfx({duration:1,events:[{time:1,name:'last'}],elements:[{at:1,node:{kind:'flipbook',asset:ref('base/fx/burst')}}]})",
        );
        write(
            "fx/tether.ts",
            "file.vfx({duration:1,elements:[{life:1,node:{kind:'beam',to:[0,0,3],width:0.1}},{life:1,node:{kind:'light'}}]})",
        );
        write(
            "fx/hold.ts",
            "file.vfx({duration:1.5,sustain:[0.304,0.9],events:[{time:0.6,name:'pulse'},{time:0.9,name:'release'}],elements:[{life:1.5,node:{kind:'light'}}]})",
        );
        write(
            "timelines/channel.ts",
            "file.timeline({name:'Channel',duration:4,tracks:[{kind:'vfx',keys:[{time:0,value:{effect:ref('base/fx/hold')}}]}]})",
        );
        // Two sprites of the same sheet, ending apart, and the effect's
        // own impact where the sheet's clip has one of its own.
        write(
            "fx/strike.ts",
            "file.vfx({duration:1,events:[{time:0.35,name:'impact'}],elements:[
             {life:0.2,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:1}},
             {life:0.6,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:2}}]})",
        );
        // Drawings end to end round a held part, each told by its height, and
        // one (5 m) that runs from before that part into it.
        write(
            "fx/drawn.ts",
            "file.vfx({duration:0.5,sustain:[0.1,0.3],elements:[
             {life:0.1,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:1}},
             {at:0.1,life:0.1,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:2}},
             {at:0.2,life:0.1,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:3}},
             {at:0.3,life:0.2,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:4}},
             {life:0.15,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:5}}]})",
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
        write(
            "fx/contact.ts",
            "file.vfx({duration:0.4,params:[{name:'power',default:1},{name:'crit',default:0.5}],
             events:[{time:0,name:'start'},{time:0.1,name:'impact'}],
             elements:[{life:0.4,when:'crit',amount:'power',node:{kind:'light'}}]})",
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
        write(
            "fx/mixed.ts",
            "file.vfx({duration:0.4,params:[{name:'power',default:1}],events:[{time:0.1,name:'impact'}],elements:[
             {life:0.4,node:{kind:'emitter',asset:ref('base/fx/ember')}},
             {life:0.4,node:{kind:'flipbook',asset:ref('base/fx/burst'),size:1}},
             {life:0.4,amount:'power',node:{kind:'flipbook',asset:ref('base/fx/burst'),size:2}}]})",
        );
        // Times written against its events: the game stops for 0.1 s at the
        // impact, a rock stands and the picture flashes from there.
        write(
            "fx/freeze.ts",
            "file.vfx({duration:0.6,events:[{time:0.1,name:'impact'},{time:0.5,name:'over'}],elements:[
             {at:'impact',life:0.1,node:{kind:'hit-stop'}},
             {at:'impact',until:['over',-0.1],node:{kind:'solid',shape:{kind:'spikes',count:3}}},
             {at:['impact',0.05],until:'over',node:{kind:'screen',flash:0.5,contrast:0.4}}]})",
        );
        // A light that flashes six times a second and a bolt that jumps 20 times.
        write(
            "fx/arc.ts",
            "file.vfx({duration:0.5,looping:true,elements:[
             {life:0.5,node:{kind:'light',intensity:{kind:'curve',keys:[[0,10],[0.2,0],[0.4,10],[0.6,0],[0.8,10],[1,0]]}}},
             {life:0.5,node:{kind:'beam',to:[0,0,3],width:0.1,jitter:0.2,jitterRate:20}}]})",
        );
        // Pieces thrown at once, held in the air from 0.1 to 0.2 s.
        write(
            "fx/rubble.ts",
            "file.vfx({duration:0.5,elements:[{life:0.5,node:{kind:'debris',count:5}},
             {at:0.1,life:0.1,node:{kind:'hit-stop'}}]})",
        );
        // A place where the air rises and bodies fall in.
        write(
            "fx/well.ts",
            "file.vfx({duration:0.5,elements:[
             {life:0.2,node:{kind:'wind',push:'up',strength:12,radius:4}},
             {life:0.2,node:{kind:'force',strength:-30,radius:3}},
             {life:0.2,node:{kind:'fog',size:[4,1,4]}}]})",
        );
        // A shock wave over water, 1 m to 3 m.
        write(
            "fx/wave.ts",
            "file.vfx({duration:0.5,elements:[{life:0.2,node:{kind:'water',footprint:'ring',
             band:0.5,strength:0.4,radius:{kind:'curve',keys:[[0,1],[1,3]]}}}]})",
        );
        // Half of what it is on goes, with a layer over the rest.
        write(
            "fx/burn.ts",
            "file.vfx({duration:0.2,elements:[{life:0.2,node:{kind:'body',
             effect:{fresnel:{power:2}},dissolve:{amount:0.5,grain:0.1}}}]})",
        );
        // A beam that ends on what it meets and marks it five times a second,
        // and a point that marks what it flies into.
        write(
            "fx/mark.ts",
            "file.vfx({duration:0.1,events:[{time:0,name:'mark'}],elements:[{life:0.1,node:{kind:'glow'}}]})",
        );
        write(
            "fx/laser.ts",
            "file.vfx({duration:0.5,elements:[{life:0.5,node:{kind:'beam',to:[0,0,10],width:0.1,
             contact:{vfx:ref('base/fx/mark'),every:0.2}}}]})",
        );
        // A mark on the ground under it, and nothing over a drop.
        write(
            "fx/skid.ts",
            "file.vfx({duration:5,elements:[{life:5,node:{kind:'trail',width:[0.2,0.2],lifetime:4,ground:0.5}}]})",
        );
        write(
            "fx/dart.ts",
            "file.vfx({duration:1,elements:[{life:1,node:{kind:'contact',vfx:ref('base/fx/mark')}}]})",
        );
        // A ball that flies by its element's own speed.
        write(
            "fx/shot.ts",
            "file.vfx({duration:1,elements:[{life:0.8,offset:[0,1,0],velocity:[0,-2,7],
             node:{kind:'contact',radius:0.08,vfx:ref('base/fx/mark')}}]})",
        );
        // A hit stop from 0.1 to 0.2 s, then a quarter speed to 0.3 s.
        write(
            "fx/slowed.ts",
            "file.vfx({duration:0.4,elements:[
             {at:0.1,life:0.1,node:{kind:'hit-stop'}},
             {at:0.2,life:0.1,node:{kind:'slow-motion',pace:0.25}}]})",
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
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == 0 && call.id == WATCH {
            let evs = og_world_events(call.engine, "og.VfxEvent".into());
            let tick = og_world_get_tick(call.engine);
            for e in evs {
                let WireValue::Object(e) = e else {
                    panic!("expected VfxEvent fields");
                };
                let WireValue::String(name) = &e["name"] else {
                    panic!("expected event name");
                };
                let WireValue::Number(time) = e["time"] else {
                    panic!("expected event time");
                };
                self.0.borrow_mut().push((tick, name.clone(), time));
            }
        }
        if call.kind == 0 && call.id == WATCH_END {
            let tick = og_world_get_tick(call.engine);
            for _ in og_world_events(call.engine, "og.VfxEnded".into()) {
                self.0.borrow_mut().push((tick, "ended".into(), 0.0));
            }
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(format!("{path}: {e}")),
        }
    }
}

/// Per frame: the scene's tick and its particle systems, effect meshes,
/// lights, (width, height) of its sprites and the first beam's endpoint.
type Drawn = Rc<RefCell<Vec<(u64, usize, usize, usize, Vec<(f32, f32)>, Option<[f32; 3]>)>>>;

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
            scene.effects.beams.first().map(|b| b.end.to_array()),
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

fn value(answer: og_runtime::wire::EngineFrameAnswer) -> og_runtime::wire::EngineFrameAnswer {
    assert!(answer.ok, "{answer:?}");
    answer
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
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
    let options = wire(json!({ "root": project().to_str().unwrap() }));
    let engine = og_engine_create(game, &options).unwrap();
    let drawn = Drawn::default();
    set_render_backend(
        engine,
        Some(Box::new(Recorder(drawn.clone(), Default::default()))),
    )
    .unwrap();
    ticks(engine, 1);

    let hit = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    let info = og_vfx_info(engine, hit as f64).unwrap();
    assert_eq!(info.events, vec!["impact", "linger"]);
    assert!((info.impact as f64 - 0.1).abs() < 1e-6);

    let start = og_world_get_tick(engine);
    let e = og_vfx_spawn(
        engine,
        Some(&wire(
            json!({ "asset": hit, "position": { "x": 0, "y": 1, "z": 0 } }),
        )),
    )
    .unwrap() as f64;
    let snap = og_world_snapshot(engine, None).unwrap();
    // The render dump reports what the backend says the frame cost (the
    // effect's preview and cost sheets read it): at 0.2 s, its sparks and
    // its ring.
    ticks(engine, 12);
    og_runtime::og_engine_probe_commands(engine, "dump_render".into());
    ticks(engine, 1);
    let outputs = og_runtime::og_engine_take_outputs(engine);
    let dump: Value = outputs
        .iter()
        .find(|o| o.kind == "json")
        .map(|o| serde_json::from_str(&o.data).unwrap())
        .expect("a render dump");
    // The recorder reports slots but has no per-system simulation data.
    let mut particles = json!({
        "systems": 1, "capacity": 64, "cpu": 0, "gpuSpills": 0, "depthCollisionFallbacks": 0,
        "alive": null, "aliveLag": null, "spawned": null
    });
    if !cfg!(feature = "publish") {
        particles["list"] = json!([]);
    }
    assert_eq!(
        (
            &dump["draws"],
            &dump["transparentDraws"],
            &dump["particles"]
        ),
        (&json!(5), &json!(1), &particles),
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
        particle_tints: Vec<(glam::Vec3, f32, f32, f32)>,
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
                .map(|p| (p.tint, p.opacity, p.emission, p.hue))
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
    let options = wire(json!({ "root": project().to_str().unwrap() }));
    let engine = og_engine_create(game, &options).unwrap();
    let snap = Rc::new(RefCell::new(Snapshot::default()));
    set_render_backend(engine, Some(Box::new(Probe(snap.clone())))).unwrap();

    // Register TimeGroups and slow group 1 to half speed.
    og_runtime::og_time_set_group_scale(engine, 1, 0.5).unwrap();
    ticks(engine, 1);

    // 1. og.Vfx with layers = 4 in TimeGroup 1 (half speed): events & despawn take ~2x ticks.
    let hit = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    let start = og_world_get_tick(engine);
    let vfx_ent =
        og_vfx_spawn(engine, Some(&wire(json!({ "asset": hit, "layers": 4 })))).unwrap() as f64;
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

    // 2. og.ParticleSystem tint, opacity, emission, and hue propagate to RenderScene.
    let em = og_runtime::og_load_emitter(engine, "base/fx/sparks".into()).unwrap();
    let pe = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
    og_runtime::og_world_insert(
        engine,
        pe,
        "og.ParticleSystem".into(),
        Some(&wire(json!({
            "emitter": em,
            "tint": { "r": 0.25, "g": 0.5, "b": 0.75 },
            "opacity": 0.6,
            "emission": 0.4,
            "hue": 1.25
        }))),
    )
    .unwrap();
    ticks(engine, 2);
    let s = snap.borrow();
    assert!(
        s.particle_tints
            .iter()
            .any(|&(tint, opacity, emission, hue)| {
                (tint - glam::Vec3::new(0.25, 0.5, 0.75)).length() < 1e-4
                    && (opacity - 0.6).abs() < 1e-4
                    && (emission - 0.4).abs() < 1e-4
                    && (hue - 1.25).abs() < 1e-4
            }),
        "ParticleSystem tint/opacity/emission/hue must reach RenderScene: {:?}",
        s.particle_tints
    );
}

/// An engine whose game watches og.VfxEvent and og.VfxEnded, drawn by a
/// recorder from its first tick.
fn watched(seen: &Seen, drawn: &Drawn) -> u32 {
    set_hooks(Rc::new(Game(seen.clone())));
    og_host_begin_bundle();
    let watch = og_system_define_system(
        "Watch".into(),
        &wire(json!({ "reads": [{ "kind": "event", "name": "og.VfxEvent" }], "writes": [] })),
        WATCH,
    );
    let ended = og_system_define_system(
        "WatchEnd".into(),
        &wire(json!({ "reads": [{ "kind": "event", "name": "og.VfxEnded" }], "writes": [] })),
        WATCH_END,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 3, "systems": [watch, ended] }))));
    let options = wire(json!({ "root": project().to_str().unwrap() }));
    let engine = og_engine_create(game, &options).unwrap();
    set_render_backend(
        engine,
        Some(Box::new(Recorder(drawn.clone(), Default::default()))),
    )
    .unwrap();
    ticks(engine, 1);
    engine
}

/// A field of entity `e`'s og.Vfx.
fn vfx_field(engine: u32, e: f64, field: &str) -> WireValue {
    let WireValue::Object(v) = og_runtime::og_world_get(engine, e, "og.Vfx".into()).unwrap() else {
        panic!("og.Vfx reads as fields");
    };
    v[field].clone()
}

#[test]
fn element_anchors_follow_two_bones_on_one_restorable_timeline() {
    #[derive(Default)]
    struct Positions {
        emitters: Vec<(u64, f32)>,
        meshes: Vec<(u64, f32)>,
        history: Vec<(u64, f32)>,
    }
    struct Sockets(Rc<RefCell<Positions>>);
    impl RenderBackend for Sockets {
        fn tier(&self) -> String {
            "none".into()
        }
        fn size(&self) -> (u32, u32) {
            (320, 180)
        }
        fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
            let mut positions = self.0.borrow_mut();
            positions.emitters = scene
                .effects
                .particles
                .iter()
                .map(|p| (p.id, p.transform.w_axis.x))
                .collect();
            positions.history = scene
                .effects
                .particle_history
                .values()
                .flat_map(|h| h.ticks().map(|t| (t.tick, t.transform.w_axis.x)))
                .collect();
            positions.meshes = scene
                .effects
                .effect_meshes
                .iter()
                .map(|m| (m.id, m.transform.w_axis.x))
                .collect();
            Ok(())
        }
        fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
            None
        }
    }
    let seen = Seen::default();
    let engine = watched(&seen, &Drawn::default());
    let positions = Rc::new(RefCell::new(Positions::default()));
    set_render_backend(engine, Some(Box::new(Sockets(positions.clone())))).unwrap();
    let rig = og_runtime::og_load_animation(engine, "base/rig".into()).unwrap();
    let original = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    let asset = og_vfx_select(engine, original as f64, &wire(json!([0, 1, 3]))).unwrap();
    let parent = og_runtime::og_world_spawn(
        engine,
        Some(&wire(json!({"name":"rig", "position":{"x":5}}))),
    )
    .unwrap();
    let spawn = |desc| og_vfx_spawn(engine, Some(&wire(desc)));
    let anchors = json!([{"element":1,"bone":"panel"},{"element":0,"bone":"root"}]);
    assert!(spawn(json!({"asset":asset,"anchors":anchors})).is_err());
    assert!(spawn(json!({"asset":asset,"parent":parent,"anchors":anchors})).is_err());
    for (name, fields) in [
        ("og.Skeleton", json!({"asset":rig.skeleton})),
        (
            "og.AnimationPlayer",
            json!({"clip":rig.clips[0].clip,"loop":false,"fade":0}),
        ),
    ] {
        og_runtime::og_world_insert(engine, parent as f64, name.into(), Some(&wire(fields)))
            .unwrap();
    }
    for invalid in [
        json!([{"element":0,"bone":"root"},{"element":0,"bone":"panel"}]),
        json!([{"element":0,"bone":"root"},{"element":1,"bone":"absent"}]),
        json!([{"element":2,"bone":"root"}]), // deselected
        json!([{"element":3,"bone":"root"}]), // shake
        json!([{"element":4,"bone":"root"}]),
        json!([{"bone":"root"}]),
    ] {
        assert!(
            spawn(json!({"asset":asset,"parent":parent,"anchors":invalid})).is_err(),
            "{invalid}"
        );
    }
    assert!(spawn(json!({"asset":asset,"parent":parent,"node":0,"anchors":anchors})).is_err());
    assert!(og_runtime::og_world_children(engine, parent as f64).is_empty());
    let effect =
        spawn(json!({"asset":asset,"parent":parent,"position":{"x":0.5},"anchors":anchors}))
            .unwrap();
    og_runtime::og_world_set_name(engine, effect as f64, "hit".into()).unwrap();
    let selection = wire(json!({"with":[{"kind":"component", "name":"og.Transform"}]}));
    let snap = og_world_snapshot(engine, Some(&selection)).unwrap();
    og_world_restore(engine, snap, None).unwrap();
    let restored = og_runtime::og_world_find(engine, "hit".into()).unwrap();
    let rig = og_runtime::og_world_find(engine, "rig".into()).unwrap();
    assert_ne!(restored, effect);
    ticks(engine, 6);
    let last = positions.borrow().history.last().unwrap().0;
    value(og_engine_frame(engine, 4000.0 / 60.0));
    {
        let p = positions.borrow();
        assert_eq!(p.emitters, [(og_bundle::vfx::element_id(restored, 0), 6.5)]);
        let caught_up = [1, 2, 3, 4].map(|offset| (last + offset, 6.5));
        assert!(p.history.ends_with(&caught_up), "{:?}", p.history);
        assert_eq!(p.meshes, [(og_bundle::vfx::element_id(restored, 1), 8.5)]);
    }
    ticks(engine, 25);
    assert!(positions.borrow().history.is_empty());
    assert!(og_runtime::og_world_children(engine, rig as f64).is_empty());
    let names: Vec<_> = seen.borrow().iter().map(|s| s.1.clone()).collect();
    assert_eq!(names, ["impact", "linger", "ended"]);

    // A directly despawned effect has no next run of its own. Its anchors
    // and any parts under them still need reclaiming by og.vfx.
    let strike = og_load_vfx(engine, "base/fx/strike".into()).unwrap();
    let effect = spawn(json!({"asset":strike,"parent":rig,"anchors":anchors})).unwrap();
    ticks(engine, 2);
    let sockets = og_runtime::og_world_children(engine, rig as f64);
    let sprites: Vec<_> = sockets
        .iter()
        .flat_map(|s| og_runtime::og_world_children(engine, *s as f64))
        .collect();
    assert_eq!(sprites.len(), 2);
    og_runtime::og_world_despawn(engine, effect as f64).unwrap();
    ticks(engine, 1);
    assert!(
        sockets
            .into_iter()
            .chain(sprites)
            .all(|e| !og_world_alive(engine, e as f64))
    );
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn selection_keeps_declaration_indices_links_and_events_but_not_muted_tails() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let original = og_load_vfx(engine, "base/fx/mixed".into()).unwrap();
    let select = |asset: u64, layers| og_vfx_select(engine, asset as f64, &wire(layers));
    for invalid in [json!([]), json!([3]), json!([-1]), json!([1.5])] {
        assert!(select(original, invalid).is_err());
    }
    assert!(select(0, json!([0])).is_err());
    assert_eq!(select(original, json!([0, 1, 2])).unwrap(), original);
    let sprites = select(original, json!([2, 1, 2])).unwrap();
    assert_eq!(select(original, json!([1, 2])).unwrap(), sprites);
    assert!(select(sprites, json!([0, 2])).is_err());
    let last = select(sprites, json!([2])).unwrap();
    assert_eq!(select(original, json!([2])).unwrap(), last);
    assert_eq!(
        og_load_vfx(engine, "base/fx/mixed".into()).unwrap(),
        original
    );
    let info = og_vfx_info(engine, last as f64).unwrap();
    assert_eq!(info.elements, ["emitter", "flipbook", "flipbook"]);
    assert_eq!(info.params, ["power"]);
    assert!(info.sustain.is_empty());
    let layered = |asset| {
        og_vfx_spawn(
            engine,
            Some(&wire(json!({"asset":asset,"layered":true,"params":[3]}))),
        )
    };
    assert!(layered(original).is_err());
    assert!(layered(last).is_ok());
    ticks(engine, 5);
    let frame = drawn.borrow().last().unwrap().clone();
    assert_eq!(frame.4.len(), 1);
    assert!((frame.4[0].1 - 6.0).abs() < 1e-4);
    ticks(engine, 25);
    let names: Vec<_> = seen.borrow().iter().map(|s| s.1.clone()).collect();
    assert_eq!(names, ["impact", "ended"]);
}

#[test]
fn events_snapshot_effective_values_at_each_cue_and_replay_them() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/contact".into()).unwrap();
    let source = og_runtime::og_world_spawn(engine, None).unwrap();
    let effect = og_vfx_spawn(
        engine,
        Some(&wire(json!({
            "asset":asset, "source":source, "surfaceTag":9, "params":[2],
            "significanceRadius":3.5, "scale":2
        }))),
    )
    .unwrap() as f64;
    assert_eq!(
        vfx_field(engine, effect, "significanceRadius"),
        WireValue::Number(3.5)
    );
    let seed = vfx_field(engine, effect, "seed");
    assert_ne!(seed, WireValue::Number(0.0));
    og_runtime::og_world_despawn(engine, source as f64).unwrap();
    ticks(engine, 1);
    og_runtime::og_world_set(
        engine,
        effect,
        "og.Vfx".into(),
        &wire(json!({"params":[3,1,99], "seed":42, "source":0, "surfaceTag":0})),
    )
    .unwrap();
    let events = || og_world_events(engine, "og.VfxEvent".into());
    let start = events();
    let [WireValue::Object(first)] = start.as_slice() else {
        panic!("expected one start event: {start:?}");
    };
    assert_eq!(first["params"], WireValue::from(json!([2, 0.5])));
    assert_eq!(first["seed"], seed);
    assert_eq!(first["source"], WireValue::Number(source as f64));
    assert_eq!(first["surfaceTag"], WireValue::Number(9.0));
    let snap = og_world_snapshot(engine, None).unwrap();
    ticks(engine, 6);
    let impact = events();
    let [WireValue::Object(second)] = impact.as_slice() else {
        panic!("expected one impact event: {impact:?}");
    };
    assert_eq!(second["params"], WireValue::from(json!([3, 1])));
    assert_eq!(second["seed"], WireValue::Number(42.0));
    assert_eq!(second["source"], WireValue::Number(0.0));
    assert_eq!(second["surfaceTag"], WireValue::Number(0.0));
    og_world_restore(engine, snap, None).unwrap();
    assert_eq!(events(), start);
    ticks(engine, 6);
    assert_eq!(events(), impact);
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn restored_effect_cues_name_the_restored_source() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/contact".into()).unwrap();
    let source = og_runtime::og_world_spawn(engine, Some(&wire(json!({"name":"caster"})))).unwrap();
    og_vfx_spawn(engine, Some(&wire(json!({"asset":asset, "source":source})))).unwrap();
    let selection = wire(json!({"with":[{"kind":"component", "name":"og.Transform"}]}));
    let snap = og_world_snapshot(engine, Some(&selection)).unwrap();
    og_world_restore(engine, snap, None).unwrap();
    let restored = og_runtime::og_world_find(engine, "caster".into()).unwrap();
    assert_ne!(restored, source);
    ticks(engine, 1);
    let events = og_world_events(engine, "og.VfxEvent".into());
    let [WireValue::Object(event)] = events.as_slice() else {
        panic!("expected one restored event: {events:?}");
    };
    assert_eq!(event["source"], WireValue::Number(restored as f64));
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn significance_radius_defaults_to_zero_and_rejects_negative_values() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/pop".into()).unwrap();
    let effect = og_vfx_spawn(engine, Some(&wire(json!({"asset":asset})))).unwrap() as f64;
    for field in ["source", "surfaceTag", "significanceRadius"] {
        assert_eq!(vfx_field(engine, effect, field), WireValue::Number(0.0));
    }
    let bad = wire(json!({"asset":asset, "significanceRadius":-1}));
    assert!(og_vfx_spawn(engine, Some(&bad)).is_err());
    assert!(og_runtime::og_world_set(engine, effect, "og.Vfx".into(), &bad).is_err());
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn priority_preserves_a_contact_among_looping_effects() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let hum = og_load_vfx(engine, "base/fx/hum".into()).unwrap();
    let pop = og_load_vfx(engine, "base/fx/pop".into()).unwrap();
    for _ in 0..63 {
        og_vfx_spawn(engine, Some(&wire(json!({"asset":hum})))).unwrap();
    }
    let distant = og_vfx_spawn(
        engine,
        Some(&wire(
            json!({"asset":hum, "position":{"x":0,"y":0,"z":-400}}),
        )),
    )
    .unwrap();
    og_vfx_spawn(
        engine,
        Some(&wire(
            json!({"asset":pop,"priority":1,"significanceRadius":0.01}),
        )),
    )
    .unwrap();
    ticks(engine, 3);
    og_runtime::og_engine_probe_commands(engine, "dump_render".into());
    ticks(engine, 1);
    let outputs = og_runtime::og_engine_take_outputs(engine);
    let dump: Value =
        serde_json::from_str(&outputs.iter().find(|o| o.kind == "json").unwrap().data).unwrap();
    assert_eq!(dump["vfx"]["dropped"], 1);
    assert_eq!(dump["vfx"]["limited"][0]["entity"], distant);
    assert_eq!(dump["vfx"]["limited"][0]["significance"], 1);
    assert_eq!(dump["vfx"]["limited"][0]["asset"], "base/fx/hum");
    assert_eq!(dump["vfx"]["limited"][0]["limit"], "maxVfx");
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn a_composed_beam_tracks_its_target_without_losing_the_other_elements() {
    let drawn = Drawn::default();
    let engine = watched(&Seen::default(), &drawn);
    let beam = og_load_vfx(engine, "base/fx/tether".into()).unwrap();
    let target = og_runtime::og_world_spawn(
        engine,
        Some(&wire(json!({"position":{"x":1,"y":2,"z":-3}}))),
    )
    .unwrap();
    let effect = og_vfx_spawn(
        engine,
        Some(&wire(json!({"asset":beam,"beamTarget":target}))),
    )
    .unwrap();
    ticks(engine, 2);
    assert_eq!(drawn.borrow().last().unwrap().5, Some([1., 2., -3.]));
    og_runtime::og_world_set(
        engine,
        target as f64,
        "og.Transform".into(),
        &wire(json!({"position":{"x":4,"y":5,"z":6}})),
    )
    .unwrap();
    ticks(engine, 2);
    assert_eq!(drawn.borrow().last().unwrap().5, Some([4., 5., 6.]));
    og_runtime::og_world_despawn(engine, target as f64).unwrap();
    ticks(engine, 2);
    assert_eq!(drawn.borrow().last().unwrap().5, None);
    assert_eq!(drawn.borrow().last().unwrap().3, 1);
    og_runtime::og_world_set(
        engine,
        effect as f64,
        "og.Vfx".into(),
        &wire(json!({"beamTarget":0})),
    )
    .unwrap();
    ticks(engine, 2);
    assert_eq!(drawn.borrow().last().unwrap().5, Some([0., 0., 3.]));
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn an_effect_plays_on_the_global_scale_and_through_hit_stop() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let hit = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    // Spawned paused: nothing of it plays, its first run burst included.
    og_runtime::og_time_set_scale(engine, 0.0).unwrap();
    let e = og_vfx_spawn(engine, Some(&wire(json!({ "asset": hit })))).unwrap() as f64;
    ticks(engine, 20);
    assert!(seen.borrow().is_empty(), "paused: {:?}", seen.borrow());
    assert!(og_world_alive(engine, e));
    assert_eq!(vfx_field(engine, e, "elapsed"), WireValue::Number(0.0));
    // Resumed into a hit stop, which does not hold it: its impact 0.1 s
    // after the resume, its events and its end inside the hit stop.
    og_runtime::og_time_set_scale(engine, 1.0).unwrap();
    let resumed = og_world_get_tick(engine);
    let held = og_vfx_spawn(
        engine,
        Some(&wire(json!({"asset": hit, "pauseOnHitStop": true}))),
    )
    .unwrap() as f64;
    og_runtime::og_time_hit_stop(engine, 40).unwrap();
    ticks(engine, 38);
    let got = seen.borrow().clone();
    let names: Vec<&str> = got.iter().map(|s| s.1.as_str()).collect();
    assert_eq!(names, ["impact", "linger", "ended"], "{got:?}");
    assert!(
        (6..=8).contains(&(got[0].0 - resumed)),
        "impact {} ticks after the resume",
        got[0].0 - resumed
    );
    assert!(!og_world_alive(engine, e), "ended during the hit stop");
    assert_eq!(vfx_field(engine, held, "elapsed"), WireValue::Number(0.0));
    ticks(engine, 12);
    assert_eq!(seen.borrow()[3].1, "impact");
}

/// Ticks of hit stop left.
fn stopped_ticks(engine: u32) -> f64 {
    let WireValue::Object(time) = og_runtime::og_world_resource(engine, "og.Time".into()).unwrap()
    else {
        panic!("og.Time reads as fields");
    };
    let WireValue::Number(n) = time["hitStopTicks"] else {
        panic!("hitStopTicks is a number");
    };
    n
}

/// The hit stop left after each of the next `n` ticks.
fn stops(engine: u32, n: u32) -> Vec<f64> {
    (0..n)
        .map(|_| {
            ticks(engine, 1);
            stopped_ticks(engine)
        })
        .collect()
}

#[test]
fn an_effect_stops_the_games_time_and_a_restore_repeats_it() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/freeze".into()).unwrap();
    og_vfx_spawn(engine, Some(&wire(json!({ "asset": asset })))).unwrap();
    ticks(engine, 3);
    let before = og_world_snapshot(engine, None).unwrap();
    let first = stops(engine, 5);
    let during = og_world_snapshot(engine, None).unwrap();
    let rest = stops(engine, 15);
    let all: Vec<f64> = first.iter().chain(&rest).copied().collect();
    // 0.1 s at 60 Hz, once, the ticks it covers counted down.
    let held = all.iter().filter(|t| **t > 0.0).count();
    assert!((5..=6).contains(&held), "{all:?}");
    assert!(
        first.iter().any(|t| *t > 0.0),
        "saved inside the stop: {all:?}"
    );
    og_world_restore(engine, during, None).unwrap();
    assert_eq!(stops(engine, 15), rest);
    og_world_restore(engine, before, None).unwrap();
    assert_eq!(stops(engine, 20), all);
    og_runtime::og_engine_destroy(engine);
}

/// How far each of the next `n` ticks moves `entities` against the world's
/// tick, and the world itself last.
fn paces(engine: u32, entities: &[f64], n: u32) -> Vec<Vec<f64>> {
    (0..n)
        .map(|_| {
            ticks(engine, 1);
            let WireValue::Object(time) =
                og_runtime::og_world_resource(engine, "og.Time".into()).unwrap()
            else {
                panic!("og.Time reads as fields");
            };
            let WireValue::Number(world) = time["scaledDt"] else {
                panic!("scaledDt is a number");
            };
            let own = entities
                .iter()
                .map(|e| og_runtime::og_time_group_dt(engine, *e));
            own.chain([world])
                .map(|dt| (dt * 60.0 * 1e3).round() / 1e3)
                .collect()
        })
        .collect()
}

#[test]
fn an_effect_kept_to_time_groups_holds_only_them_and_a_restore_repeats_it() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/slowed".into()).unwrap();
    let fighter = |group: u32| {
        let e = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
        let group = wire(json!({ "group": group }));
        og_runtime::og_world_insert(engine, e, "og.TimeGroup".into(), Some(&group)).unwrap();
        e
    };
    let struck = fighter(2);
    let crowd = fighter(3);
    let desc = json!({ "asset": asset, "timeGroups": [2] });
    og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
    ticks(engine, 2);
    let before = og_world_snapshot(engine, None).unwrap();
    let first = paces(engine, &[struck, crowd], 8);
    let during = og_world_snapshot(engine, None).unwrap();
    let rest = paces(engine, &[struck, crowd], 20);
    let all: Vec<_> = first.iter().chain(&rest).cloned().collect();
    assert!(
        all.iter().all(|p| p[1] == 1.0 && p[2] == 1.0),
        "the crowd and the world keep their pace: {all:?}"
    );
    let at = |pace: f64| all.iter().filter(|p| p[0] == pace).count();
    assert!((5..=6).contains(&at(0.0)), "held 0.1 s: {all:?}");
    assert!((5..=6).contains(&at(0.25)), "slowed 0.1 s: {all:?}");
    assert_eq!(rest.last().unwrap()[0], 1.0, "and let go: {all:?}");
    assert_eq!(first.last().unwrap()[0], 0.0, "saved in the stop: {all:?}");
    og_world_restore(engine, during, None).unwrap();
    assert_eq!(paces(engine, &[struck, crowd], 20), rest);
    og_world_restore(engine, before, None).unwrap();
    assert_eq!(paces(engine, &[struck, crowd], 28), all);
    // Kept to no group, it holds the world; the game's own group stop too.
    og_vfx_spawn(engine, Some(&wire(json!({ "asset": asset })))).unwrap();
    let whole = paces(engine, &[struck, crowd], 28);
    assert!(whole.iter().any(|p| p[..] == [0.0; 3]), "{whole:?}");
    assert!(whole.iter().any(|p| p[..] == [0.25; 3]), "{whole:?}");
    og_runtime::og_time_hit_stop_group(engine, 3, 4).unwrap();
    let own = paces(engine, &[struck, crowd], 6);
    assert_eq!(own.iter().filter(|p| p[1] == 0.0).count(), 3, "{own:?}");
    assert!(own.iter().all(|p| p[0] == 1.0 && p[2] == 1.0), "{own:?}");
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn the_game_and_a_session_say_when_an_effect_may_stop_time() {
    for (session, when, stops_time) in [
        (false, None, true),
        (false, Some("never"), false),
        (true, None, false),
        (true, Some("always"), true),
    ] {
        let engine = watched(&Seen::default(), &Drawn::default());
        let asset = og_load_vfx(engine, "base/fx/freeze".into()).unwrap();
        let mut desc = json!({ "asset": asset });
        if let Some(when) = when {
            desc["hitStop"] = json!(when);
        }
        og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
        let lockstep = json!({ "enabled": session });
        og_runtime::og_engine_write_resource(engine, "og.Lockstep".into(), &wire(lockstep))
            .unwrap();
        let stopped = stops(engine, 20).iter().any(|t| *t > 0.0);
        assert_eq!(stopped, stops_time, "session {session}, hitStop {when:?}");
        og_runtime::og_engine_destroy(engine);
    }
}

/// Per frame: solids drawn, the flash and the contrast.
type Pictures = Rc<RefCell<Vec<(usize, f32, f32)>>>;

struct Picture(Pictures);

impl RenderBackend for Picture {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let post = &scene.look.post;
        self.0.borrow_mut().push((
            scene.objects.instances.len(),
            post.flash.map_or(0.0, |f| f.amount),
            post.color_adjust.map_or(0.0, |a| a.contrast),
        ));
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

/// A `screen` element changes the frame, never og.PostEffects, and `screen`
/// 0 leaves the picture alone; a solid stands for its element's life. A player
/// who asked for no flashes sees at most a tenth of one, in the same world.
#[test]
fn solids_and_screens_draw_for_their_life_and_write_no_world_state() {
    for (screen, calm, flash, graded) in [
        (1.0, false, 0.5, 0.4),
        (0.5, false, 0.25, 0.2),
        (0.0, false, 0.0, 0.0),
        (1.0, true, 0.1, 0.1),
    ] {
        let engine = watched(&Seen::default(), &Drawn::default());
        let seen = Pictures::default();
        set_render_backend(engine, Some(Box::new(Picture(seen.clone())))).unwrap();
        let post = || og_runtime::og_world_resource(engine, "og.PostEffects".into()).unwrap();
        let own = post();
        let display = json!({ "reduceFlashing": calm });
        og_runtime::og_render_set_display(engine, Some(&wire(display))).unwrap();
        let asset = og_load_vfx(engine, "base/fx/freeze".into()).unwrap();
        let desc = json!({ "asset": asset, "screen": screen });
        og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
        ticks(engine, 3);
        assert_eq!(seen.borrow().last().map(|p| (p.0, p.1)), Some((0, 0.0)));
        ticks(engine, 12);
        let (solids, flashed, contrast) = *seen.borrow().last().unwrap();
        assert_eq!(solids, 1);
        assert!((flashed - flash).abs() < 1e-5, "flash {flashed}");
        assert!((contrast - graded).abs() < 1e-5, "contrast {contrast}");
        assert_eq!(post(), own);
        ticks(engine, 25);
        assert_eq!(*seen.borrow().last().unwrap(), (0, 0.0, 0.0));
        og_runtime::og_engine_destroy(engine);
    }
}

/// Per frame: the first light's intensity and the first beam's new paths a
/// second.
type Arcs = Rc<RefCell<Vec<(f32, f32)>>>;

struct Arc(Arcs);

impl RenderBackend for Arc {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        if let (Some(light), Some(beam)) =
            (scene.lighting.lights.first(), scene.effects.beams.first())
        {
            let arc = (light.intensity, beam.path.jitter_rate);
            self.0.borrow_mut().push(arc);
        }
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

/// A light that flickers holds steady and a bolt jumps at most three times a
/// second for a player who asked for no flashes; the light comes up without a
/// jump.
#[test]
fn a_strobing_light_and_bolt_are_calmed_for_who_asks() {
    for (calm, swing, rate) in [(false, 9.0..=10.0, 20.0), (true, 0.0..=3.0, 3.0)] {
        let engine = watched(&Seen::default(), &Drawn::default());
        let seen = Arcs::default();
        set_render_backend(engine, Some(Box::new(Arc(seen.clone())))).unwrap();
        let display = json!({ "reduceFlashing": calm });
        og_runtime::og_render_set_display(engine, Some(&wire(display))).unwrap();
        let asset = og_load_vfx(engine, "base/fx/arc".into()).unwrap();
        og_vfx_spawn(engine, Some(&wire(json!({ "asset": asset })))).unwrap();
        ticks(engine, 90);
        let seen = seen.borrow();
        assert!(seen.len() > 60);
        assert!(seen.iter().all(|a| a.1 == rate));
        let settled = seen[30..].iter().map(|a| a.0);
        let most = settled.clone().fold(f32::MIN, f32::max);
        let least = settled.fold(f32::MAX, f32::min);
        assert!(swing.contains(&(most - least)), "{least} to {most}");
        assert!(!calm || (least > 3.0 && seen[0].0 < 2.0), "{least}");
        og_runtime::og_engine_destroy(engine);
    }
}

/// By where each instance stands, in x: how much of it is drawn; and where
/// each effect mesh lies.
type Bodies = Rc<RefCell<(Vec<(f32, f32)>, Vec<f32>)>>;

struct Body(Bodies);

impl RenderBackend for Body {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let mut out = self.0.borrow_mut();
        out.0 = (scene.objects.instances.iter())
            .map(|i| (i.transform.w_axis.x, i.fx.reveal))
            .collect();
        out.1 = (scene.effects.effect_meshes.iter())
            .map(|m| m.transform.w_axis.x)
            .collect();
        out.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.1.sort_by(f32::total_cmp);
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

/// A `body` element changes the model above it with what it carries, or the
/// one og.Vfx.body names, no other, and only for its life.
#[test]
fn a_body_effect_changes_its_own_model_and_what_it_carries() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let seen = Bodies::default();
    set_render_backend(engine, Some(Box::new(Body(seen.clone())))).unwrap();
    let geometry = og_runtime::og_render_box_geometry(engine, None).unwrap();
    let material = og_runtime::og_render_standard_material(engine, None).unwrap();
    let model = |desc: Value| {
        let e = og_runtime::og_world_spawn(engine, Some(&wire(desc))).unwrap() as f64;
        let mesh = json!({ "geometry": geometry, "material": material });
        og_runtime::og_world_insert(engine, e, "og.Mesh".into(), Some(&wire(mesh))).unwrap();
        e
    };
    let hero = model(json!({ "position": { "x": 1 } }));
    model(json!({ "position": { "x": 1 }, "parent": hero }));
    let other = model(json!({ "position": { "x": 9 } }));
    let asset = og_load_vfx(engine, "base/fx/burn".into()).unwrap();
    let whole = vec![(1.0, 1.0), (2.0, 1.0), (9.0, 1.0)];

    og_vfx_spawn(
        engine,
        Some(&wire(json!({ "asset": asset, "parent": hero }))),
    )
    .unwrap();
    ticks(engine, 3);
    let half = vec![(1.0, 0.5), (2.0, 0.5), (9.0, 1.0)];
    assert_eq!(*seen.borrow(), (half, vec![1.0, 2.0]));
    ticks(engine, 15);
    assert_eq!(*seen.borrow(), (whole.clone(), vec![]));

    let desc = json!({ "asset": asset, "parent": hero, "body": other });
    og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
    ticks(engine, 3);
    let half = vec![(1.0, 1.0), (2.0, 1.0), (9.0, 0.5)];
    assert_eq!(*seen.borrow(), (half, vec![9.0]));
    og_runtime::og_engine_destroy(engine);
}

/// Per frame each debris piece: its id, where it was thrown and its clock's
/// tick.
type Pieces = Rc<RefCell<Vec<Vec<(u64, [f32; 3], u64)>>>>;

struct Rubble(Pieces);

impl RenderBackend for Rubble {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let pieces = scene.objects.debris.iter();
        let of = |d: &og_render::DebrisPiece| (d.id, d.position.into(), d.clock.unwrap().tick);
        self.0.borrow_mut().push(pieces.map(of).collect());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

/// A water element is an og.WaterStir for its life, in the effect's scale.
#[test]
fn a_water_element_stirs_the_water_for_its_life() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/wave".into()).unwrap();
    let desc = json!({ "asset": asset, "scale": 2 });
    let e = og_vfx_spawn(engine, Some(&wire(desc))).unwrap() as f64;
    let stirs = || {
        let parts = og_runtime::og_world_children(engine, e).into_iter();
        let fields = parts.filter_map(|p| {
            match og_runtime::og_world_get(engine, p as f64, "og.WaterStir".into()) {
                Ok(WireValue::Object(v)) => Some(v),
                _ => None,
            }
        });
        fields.collect::<Vec<_>>()
    };
    let mut reached = 0.0_f64;
    for _ in 0..8 {
        ticks(engine, 1);
        let [stir] = &stirs()[..] else {
            continue;
        };
        let of = |name: &str| match stir[name] {
            WireValue::Number(v) => v,
            _ => f64::NAN,
        };
        assert!((of("strength") - 0.8).abs() < 1e-6 && of("band") == 1.0);
        assert!(of("radius") > reached.max(1.99) && of("radius") < 6.0);
        reached = of("radius");
    }
    assert!(reached > 3.0, "{reached}");
    ticks(engine, 10);
    assert!(stirs().is_empty());
    og_runtime::og_engine_destroy(engine);
}

/// Debris leaves from where its element started, wherever its parent goes
/// after, and stands still through a hit stop.
#[test]
fn debris_keeps_where_it_was_thrown_and_the_effects_clock() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let seen = Pieces::default();
    set_render_backend(engine, Some(Box::new(Rubble(seen.clone())))).unwrap();
    let hero = og_runtime::og_world_spawn(engine, None).unwrap();
    let asset = og_load_vfx(engine, "base/fx/rubble".into()).unwrap();
    let desc = json!({ "asset": asset, "parent": hero, "pauseOnHitStop": true });
    og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
    ticks(engine, 2);
    let first = seen.borrow().last().unwrap().clone();
    assert_eq!(first.len(), 5);
    let far = json!({ "position": { "x": 50, "y": 0, "z": 0 } });
    og_runtime::og_world_set(engine, hero as f64, "og.Transform".into(), &wire(far)).unwrap();
    ticks(engine, 20);
    {
        let seen = seen.borrow();
        for (a, b) in first.iter().zip(seen.last().unwrap()) {
            assert_eq!((a.0, a.1), (b.0, b.1));
        }
        let clocks: Vec<u64> = seen.iter().filter_map(|f| Some(f.first()?.2)).collect();
        let held = clocks.windows(2).filter(|w| w[0] == w[1]).count();
        assert!((5..=7).contains(&held), "{clocks:?}");
        assert!(clocks.windows(2).all(|w| w[1] - w[0] <= 1), "{clocks:?}");
    }
    ticks(engine, 40);
    assert!(seen.borrow().last().unwrap().is_empty());
    og_runtime::og_engine_destroy(engine);
}

/// A wind and a force element move the world in the fixed step for their life,
/// at the effect's scale, and a restore repeats it. The force moves no body
/// without the game's leave (og.Vfx.push).
#[test]
fn an_effects_wind_and_force_act_for_their_life_and_a_restore_repeats_them() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let at = |x: f64| wire(json!({ "x": x, "y": 0, "z": 0 }));
    let up = |x| og_runtime::og_atmosphere_wind_at(engine, &at(x)).unwrap().y;
    let ball = |x: f64| {
        let place = json!({ "position": { "x": x, "y": 0, "z": 0 } });
        let e = og_runtime::og_world_spawn(engine, Some(&wire(place))).unwrap() as f64;
        for (name, v) in [
            (
                "og.RigidBody",
                json!({ "kind": "dynamic", "gravityScale": 0 }),
            ),
            ("og.Collider", json!({ "shape": "sphere", "radius": 0.2 })),
        ] {
            og_runtime::og_world_insert(engine, e, name.into(), Some(&wire(v))).unwrap();
        }
        e
    };
    let x_of = |e: f64| {
        let WireValue::Object(v) =
            og_runtime::og_world_get(engine, e, "og.Transform".into()).unwrap()
        else {
            panic!("og.Transform reads as fields");
        };
        format!("{:?}", v["position"])
    };
    let asset = og_load_vfx(engine, "base/fx/well".into()).unwrap();
    // Twice the size: 5 m off is within its 6, 8.5 m past the 8 it has faded at.
    let (near, far) = (ball(5.0), ball(-8.5));
    let rest = (x_of(near), x_of(far));
    let play = |desc: Value| og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
    play(json!({ "asset": asset, "scale": 2 }));
    ticks(engine, 6);
    assert!(up(0.01) > 11.0);
    ticks(engine, 34);
    assert_eq!((x_of(near), x_of(far)), rest);
    assert_eq!(up(0.01), 0.0);

    play(json!({ "asset": asset, "scale": 2, "push": 1 }));
    let start = og_world_snapshot(engine, None).unwrap();
    let run = || {
        ticks(engine, 6);
        let blowing = (up(0.01), up(7.0), up(9.0));
        ticks(engine, 34);
        (blowing, up(0.01), x_of(near), x_of(far))
    };
    let first = run();
    let (middle, edge, outside) = first.0;
    assert!(middle > 11.0 && edge > 0.0 && edge < middle, "{first:?}");
    assert_eq!((outside, first.1), (0.0, 0.0));
    assert_ne!(first.2, rest.0);
    assert_eq!(first.3, rest.1);
    og_world_restore(engine, start, None).unwrap();
    assert_eq!(run(), first);
    og_runtime::og_engine_destroy(engine);
}

/// A beam with a contact ends at the first collider that is not its source's,
/// marks it as often as it says and goes on once that is gone. A contact on a
/// fast effect meets a wall thinner than its step, once, and a restore repeats
/// it.
#[test]
fn an_effects_contacts_land_on_what_is_in_their_way() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let slab = |at: [f64; 3], size: [f64; 3]| {
        let [x, y, z] = at;
        let place = json!({ "position": { "x": x, "y": y, "z": z } });
        let e = og_runtime::og_world_spawn(engine, Some(&wire(place))).unwrap() as f64;
        let [x, y, z] = size;
        let v = json!({ "shape": "box", "size": { "x": x, "y": y, "z": z } });
        og_runtime::og_world_insert(engine, e, "og.Collider".into(), Some(&wire(v))).unwrap();
        e
    };
    let end = || drawn.borrow().last().unwrap().5.unwrap()[2];
    let marks = || seen.borrow().iter().filter(|s| s.1 == "mark").count();
    let laser = og_load_vfx(engine, "base/fx/laser".into()).unwrap();
    let dart = og_load_vfx(engine, "base/fx/dart".into()).unwrap();
    let caster = slab([0.0, 0.0, 1.0], [1.0, 1.0, 0.2]);
    let wall = slab([0.0, 0.0, 4.0], [2.0, 2.0, 0.5]);
    ticks(engine, 2);
    og_vfx_spawn(
        engine,
        Some(&wire(json!({ "asset": laser, "source": caster }))),
    )
    .unwrap();
    ticks(engine, 20);
    assert!((end() - 3.75).abs() < 0.01, "{}", end());
    assert_eq!(marks(), 2);
    og_runtime::og_world_despawn(engine, wall).unwrap();
    ticks(engine, 3);
    assert!((end() - 10.0).abs() < 0.01, "{}", end());
    ticks(engine, 20);

    // Half a metre a tick, through two centimetres of wall.
    slab([5.2, 0.0, 0.0], [0.02, 2.0, 2.0]);
    let e = og_vfx_spawn(engine, Some(&wire(json!({ "asset": dart })))).unwrap() as f64;
    ticks(engine, 2);
    let start = og_world_snapshot(engine, None).unwrap();
    let fly = || {
        let (before, mut landed) = (marks(), 0);
        for i in 1..=20 {
            let to = json!({ "position": { "x": f64::from(i) * 0.5, "y": 0, "z": 0 } });
            og_runtime::og_world_set(engine, e, "og.Transform".into(), &wire(to)).unwrap();
            ticks(engine, 1);
            if marks() > before && landed == 0 {
                landed = i;
            }
        }
        (marks() - before, landed)
    };
    let first = fly();
    assert_eq!(first.0, 1);
    assert!((11..=14).contains(&first.1), "{first:?}");
    og_world_restore(engine, start, None).unwrap();
    assert_eq!(fly(), first);

    // A ball lands on the ground it is thrown at, once.
    slab([50.0, -0.5, 0.0], [20.0, 1.0, 20.0]);
    let shot = og_load_vfx(engine, "base/fx/shot".into()).unwrap();
    ticks(engine, 2);
    let before = marks();
    let at = json!({ "asset": shot, "position": { "x": 50, "y": 0, "z": 0 } });
    og_vfx_spawn(engine, Some(&wire(at))).unwrap();
    ticks(engine, 60);
    assert_eq!(marks() - before, 1);
    og_runtime::og_engine_destroy(engine);
}

/// Per frame: the ribbons' points (place and width) and the lights' intensities.
type Strips = Rc<RefCell<(Vec<([f32; 3], f32)>, Vec<f32>)>>;

struct Strip(Strips);

impl RenderBackend for Strip {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let ribbons = scene.effects.ribbons.iter();
        let points =
            ribbons.flat_map(|r| r.points.iter().map(|p| (p.position.to_array(), p.width)));
        let lights = scene.lighting.lights.iter().map(|l| l.intensity);
        *self.0.borrow_mut() = (points.collect(), lights.collect());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

/// A trail with `ground` lies on the colliders under it, up a step and all,
/// and is broken where there is none.
#[test]
fn a_ground_trail_lies_on_what_is_under_it_and_breaks_over_a_gap() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let seen = Strips::default();
    set_render_backend(engine, Some(Box::new(Strip(seen.clone())))).unwrap();
    // Floors to x 2 (top 0) and from x 3 (top 0.3).
    for (x, y) in [(-3.0, -0.5), (8.0, -0.2)] {
        let place = json!({ "position": { "x": x, "y": y, "z": 0 } });
        let e = og_runtime::og_world_spawn(engine, Some(&wire(place))).unwrap() as f64;
        let v = json!({ "shape": "box", "size": { "x": 10, "y": 1, "z": 4 } });
        og_runtime::og_world_insert(engine, e, "og.Collider".into(), Some(&wire(v))).unwrap();
    }
    ticks(engine, 2);
    let asset = og_load_vfx(engine, "base/fx/skid".into()).unwrap();
    let e = og_vfx_spawn(engine, Some(&wire(json!({ "asset": asset })))).unwrap() as f64;
    for i in 0..=50 {
        let x = f64::from(i) * 0.1;
        let to = json!({ "position": { "x": x, "y": if x < 2.5 { 0.2 } else { 0.5 }, "z": 0 } });
        og_runtime::og_world_set(engine, e, "og.Transform".into(), &wire(to)).unwrap();
        ticks(engine, 1);
    }
    let seen = seen.borrow();
    let drawn: Vec<_> = seen.0.iter().filter(|p| p.1 > 0.0).map(|p| p.0).collect();
    assert!(drawn.len() > 20);
    for [x, y, _] in &drawn {
        assert!(!(2.05..2.95).contains(x), "{x} is over the gap");
        let top = if *x < 2.5 { 0.0 } else { 0.3 };
        assert!((0.0..0.03).contains(&(y - top)), "{y} at {x}");
    }
    assert!(drawn.iter().any(|p| p[0] < 1.0) && drawn.iter().any(|p| p[0] > 4.0));
    og_runtime::og_engine_destroy(engine);
}

/// og.Vfx.amount multiplies what an element's own `amount` does, live.
#[test]
fn an_effect_is_turned_up_and_down_as_it_plays() {
    let engine = watched(&Seen::default(), &Drawn::default());
    let seen = Strips::default();
    set_render_backend(engine, Some(Box::new(Strip(seen.clone())))).unwrap();
    let asset = og_load_vfx(engine, "base/fx/contact".into()).unwrap();
    // Its light burns at 1 times its param `power`.
    let desc = json!({ "asset": asset, "params": [3, 1], "amount": 2 });
    let e = og_vfx_spawn(engine, Some(&wire(desc))).unwrap() as f64;
    ticks(engine, 2);
    let bright = seen.borrow().1.clone();
    let quieter = wire(json!({ "amount": 0.5 }));
    og_runtime::og_world_set(engine, e, "og.Vfx".into(), &quieter).unwrap();
    ticks(engine, 1);
    let dim = seen.borrow().1.clone();
    assert_eq!((bright.len(), dim.len()), (1, 1));
    assert!(
        bright[0] > 0.0 && (bright[0] / dim[0] - 4.0).abs() < 1e-3,
        "{bright:?} {dim:?}"
    );
    og_runtime::og_engine_destroy(engine);
}

#[test]
fn a_stopped_effect_lives_out_then_ends_and_leaves_its_entity() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let hum = og_load_vfx(engine, "base/fx/hum".into()).unwrap();
    // og.Vfx added to an entity of the game's: despawn is off.
    let e = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
    let start = og_world_get_tick(engine);
    og_runtime::og_world_insert(
        engine,
        e,
        "og.Vfx".into(),
        Some(&wire(json!({ "asset": hum, "startTick": start }))),
    )
    .unwrap();
    ticks(engine, 30);
    assert_eq!(drawn.borrow().last().map(|f| f.1), Some(1), "its emitter");
    let stop = og_world_get_tick(engine);
    og_runtime::og_world_set(
        engine,
        e,
        "og.Vfx".into(),
        &wire(json!({ "stopTick": stop })),
    )
    .unwrap();
    // Its embers (1 s) live out: still drawn, not ended.
    ticks(engine, 30);
    assert_eq!(drawn.borrow().last().map(|f| f.1), Some(1), "living out");
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    let WireValue::Number(at) = vfx_field(engine, e, "stoppedAt") else {
        panic!("stoppedAt is a number");
    };
    assert!((at - 0.5).abs() < 1e-9, "stopped 0.5 s in: {at}");
    ticks(engine, 40);
    let got = seen.borrow().clone();
    assert_eq!(got.len(), 1, "one og.VfxEnded: {got:?}");
    assert_eq!(got[0].1, "ended");
    assert!(
        (60..=64).contains(&(got[0].0 - stop)),
        "ended {} ticks after its stop",
        got[0].0 - stop
    );
    assert!(og_world_alive(engine, e), "its entity stays");
    assert_eq!(vfx_field(engine, e, "ended"), WireValue::Bool(true));
    assert_eq!(drawn.borrow().last().map(|f| f.1), Some(0), "nothing drawn");
}

#[test]
fn timeline_keeps_ownership_of_sustain_past_its_authored_duration() {
    let seen = Seen::default();
    let engine = watched(&seen, &Drawn::default());
    let asset = og_runtime::og_load_timeline(engine, "base/timelines/channel".into()).unwrap();
    let player = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
    og_runtime::og_world_insert(
        engine,
        player,
        "og.Timeline".into(),
        Some(&wire(json!({"asset": asset, "playing": true}))),
    )
    .unwrap();
    ticks(engine, 150);
    assert!(
        seen.borrow()
            .iter()
            .any(|(tick, name, _)| *tick > 100 && name == "pulse")
    );
    og_runtime::og_timeline_stop(engine, player).unwrap();
    ticks(engine, 2);
    seen.borrow_mut().clear();
    ticks(engine, 75);
    assert!(
        seen.borrow().is_empty(),
        "sustain still running: {:?}",
        seen.borrow()
    );
}

#[test]
fn release_at_the_rounded_sustain_start_plays_the_outro() {
    let seen = Seen::default();
    let engine = watched(&seen, &Drawn::default());
    let asset = og_load_vfx(engine, "base/fx/hold".into()).unwrap();
    assert_eq!(
        og_vfx_info(engine, asset as f64).unwrap().sustain,
        [0.304, 0.9]
    );
    for elapsed in [17, 18] {
        seen.borrow_mut().clear();
        let stop = og_world_get_tick(engine) + elapsed;
        let e = og_vfx_spawn(engine, Some(&wire(json!({"asset": asset})))).unwrap() as f64;
        og_runtime::og_world_set(engine, e, "og.Vfx".into(), &wire(json!({"stopTick": stop})))
            .unwrap();
        ticks(engine, 60);
        let names: Vec<_> = seen.borrow().iter().map(|s| s.1.clone()).collect();
        if elapsed == 17 {
            assert_eq!(names, ["ended"]);
        } else {
            assert_eq!(names, ["release", "ended"]);
        }
    }
}

/// Drawings laid end to end show one at every tick: none blinks between two, comes round
/// again with a part it began before, or outlives the letting go.
#[test]
fn flipbooks_end_to_end_leave_no_tick_empty_and_end_when_let_go() {
    let drawn = Drawn::default();
    let engine = watched(&Seen::default(), &drawn);
    let asset = og_load_vfx(engine, "base/fx/drawn".into()).unwrap();
    let e = og_vfx_spawn(engine, Some(&wire(json!({ "asset": asset })))).unwrap() as f64;
    let mut shown = Vec::new();
    for tick in 1..=52 {
        if tick == 34 {
            let now = og_world_get_tick(engine);
            let stop = wire(json!({ "stopTick": now }));
            og_runtime::og_world_set(engine, e, "og.Vfx".into(), &stop).unwrap();
        }
        ticks(engine, 1);
        let frame = drawn.borrow().last().unwrap().clone();
        let mut sizes: Vec<_> = frame.4.iter().map(|s| s.1.round() as u32).collect();
        sizes.sort_unstable();
        shown.push(sizes);
    }
    let mut expected = Vec::new();
    expected.extend(vec![vec![1, 5]; 5]);
    expected.extend(vec![vec![2, 5]; 3]);
    expected.extend(vec![vec![2]; 3]);
    expected.extend(vec![vec![3]; 6]);
    expected.extend(vec![vec![2]; 6]);
    expected.extend(vec![vec![3]; 6]);
    // Let go as the third round begins: the end plays at once, whole.
    expected.extend(vec![vec![2]; 4]);
    expected.extend(vec![vec![4]; 11]);
    let end = expected.len();
    assert_eq!(shown[..end], expected);
    assert!(shown[end + 1..].iter().all(Vec::is_empty), "{shown:?}");
}

#[test]
fn an_end_event_fires_without_leaving_a_frozen_flipbook() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let asset = og_load_vfx(engine, "base/fx/last".into()).unwrap();
    for layered in [false, true] {
        seen.borrow_mut().clear();
        let e = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
        let start = og_world_get_tick(engine);
        og_runtime::og_world_insert(
            engine,
            e,
            "og.Vfx".into(),
            Some(&wire(
                json!({"asset": asset, "startTick": start, "layered": layered}),
            )),
        )
        .unwrap();
        ticks(engine, 65);
        let names: Vec<_> = seen.borrow().iter().map(|s| s.1.clone()).collect();
        assert_eq!(names, ["last", "ended"]);
        assert_eq!(vfx_field(engine, e, "ended"), WireValue::Bool(true));
        assert!(
            drawn.borrow().last().unwrap().4.is_empty(),
            "layered: {layered}"
        );
    }
}

/// The largest camera shake offset of the frames drawn since it was last cleared.
struct Shakes(Rc<RefCell<f32>>);

impl RenderBackend for Shakes {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let mut peak = self.0.borrow_mut();
        *peak = peak.max(scene.frame.shake.offset.length());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

/// og.Vfx.volume and og.Vfx.shake scale an effect's sound and camera-shake elements, 0 starts
/// neither, and the effect's events are sent all the same.
///
/// Ways it could fail: the multiplier stored but not applied (a pack's gunshot under a weapon
/// that has its own sound), a silent sound still spawned as a zero-volume source, a muted
/// effect's shake still queued, a muted effect losing its events with its sound, or an effect's
/// shake never reaching the camera of a game that names og.VfxEvent when it is created.
#[test]
fn volume_and_shake_scale_an_effects_sound_and_camera_shake() {
    let seen = Seen::default();
    let engine = watched(&seen, &Drawn::default());
    let peak = Rc::new(RefCell::new(0.0f32));
    set_render_backend(engine, Some(Box::new(Shakes(peak.clone())))).unwrap();

    // The volumes of the sources `loud` (one sound of volume 0.8, 0.1 s in) starts in 0.2 s.
    let loud = og_load_vfx(engine, "base/fx/loud".into()).unwrap();
    let sources = |desc: Value| -> Vec<f64> {
        let e = og_vfx_spawn(engine, Some(&wire(desc))).unwrap() as f64;
        let mut heard = Vec::new();
        for _ in 0..12 {
            ticks(engine, 1);
            for child in og_runtime::og_world_children(engine, e) {
                if let Ok(WireValue::Object(source)) =
                    og_runtime::og_world_get(engine, child as f64, "og.AudioSource".into())
                    && let WireValue::Number(volume) = source["volume"]
                    && heard.is_empty()
                {
                    heard.push(volume);
                }
            }
        }
        heard
    };
    let authored = sources(json!({ "asset": loud }));
    assert!(
        matches!(authored[..], [v] if (v - 0.8).abs() < 1e-6),
        "{authored:?}"
    );
    let half = sources(json!({ "asset": loud, "volume": 0.5 }));
    assert!(
        matches!(half[..], [v] if (v - 0.4).abs() < 1e-6),
        "{half:?}"
    );
    assert_eq!(
        sources(json!({ "asset": loud, "volume": 0 })),
        Vec::<f64>::new()
    );

    // `hit` shakes with trauma 0.2 at its impact, 0.1 s in; two seconds settle the camera.
    // A shake moves the frame of a game that has a camera.
    og_runtime::og_engine_write_resource(engine, "og.Camera".into(), &wire(json!({ "fov": 50.0 })))
        .unwrap();
    let hit = og_load_vfx(engine, "base/fx/hit".into()).unwrap();
    let shaken = |desc: Value| -> f32 {
        ticks(engine, 120);
        *peak.borrow_mut() = 0.0;
        seen.borrow_mut().clear();
        og_vfx_spawn(engine, Some(&wire(desc))).unwrap();
        ticks(engine, 14);
        *peak.borrow()
    };
    let full = shaken(json!({ "asset": hit }));
    assert!(full > 0.0, "the authored shake moves the camera");
    let half = shaken(json!({ "asset": hit, "shake": 0.5 }));
    assert!(half > 0.0 && half < full, "half {half}, full {full}");
    assert_eq!(shaken(json!({ "asset": hit, "shake": 0 })), 0.0);
    let names: Vec<String> = seen.borrow().iter().map(|s| s.1.clone()).collect();
    assert_eq!(names, ["impact"], "a muted shake keeps the effect's events");
}

#[test]
fn an_effect_sends_its_own_events_and_ends_each_part_alone() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let strike = og_load_vfx(engine, "base/fx/strike".into()).unwrap();
    let info = og_vfx_info(engine, strike as f64).unwrap();
    assert_eq!(info.events, vec!["impact"]);
    let start = og_world_get_tick(engine);
    let e = og_vfx_spawn(engine, Some(&wire(json!({ "asset": strike })))).unwrap() as f64;
    ticks(engine, 70);
    // Its impact once: its sprites' clips' own events are not the effect's.
    let got = seen.borrow().clone();
    let names: Vec<&str> = got.iter().map(|s| s.1.as_str()).collect();
    assert_eq!(names, ["impact", "ended"], "{got:?}");
    assert!(!og_world_alive(engine, e));
    // Both sprites, then the longer alone once the shorter ends.
    let d = drawn.borrow().clone();
    let sprites = |s: f64| -> Vec<(f32, f32)> {
        let t = u64::from(start) + (s * 60.0).round() as u64;
        d.iter()
            .find(|f| f.0 == t)
            .unwrap_or_else(|| panic!("no frame at {t}"))
            .4
            .clone()
    };
    assert_eq!(sprites(0.1).len(), 2, "{:?}", sprites(0.1));
    let later = sprites(0.4);
    assert_eq!(later.len(), 1, "{later:?}");
    assert!((later[0].1 - 2.0).abs() < 1e-4, "the longer one: {later:?}");
    assert!(sprites(0.8).is_empty());
}

#[test]
#[allow(clippy::disallowed_methods)]
fn og_vfx_tick_throughput_benchmark() {
    let (seen, drawn) = (Seen::default(), Drawn::default());
    let engine = watched(&seen, &drawn);
    let hum = og_load_vfx(engine, "base/fx/hum".into()).unwrap();
    let strike = og_load_vfx(engine, "base/fx/strike".into()).unwrap();
    for i in 0..200 {
        let asset = if i % 4 == 0 { strike } else { hum };
        let _ = og_vfx_spawn(
            engine,
            Some(&wire(json!({ "asset": asset, "seed": i + 1 }))),
        )
        .unwrap();
    }
    let t0 = std::time::Instant::now();
    ticks(engine, 120);
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "og_vfx_tick_throughput_benchmark: 200 active VFX x 120 ticks = {:.2} ms ({:.3} ms/tick)",
        elapsed_ms,
        elapsed_ms / 120.0
    );
}

#[test]
fn apply_look_updates_existing_and_newly_loaded_vfx_colors() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("og-runtime-vfx-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    crate::init_project(&root);
    let write = |path: &str, body: &str| {
        let p = root.join("content").join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            p,
            format!(
                "import {{file,ref}} from '@origingame/engine/author';\nexport default {body};\n"
            ),
        )
        .unwrap();
    };
    write(
        "looks/warm.ts",
        "file.look({mood:'warm',ArtLine:{width:1,color:'#ff4000'}})",
    );
    write(
        "looks/cold.ts",
        "file.look({mood:'cold',ArtLine:{width:1,color:'#0080ff'}})",
    );
    for suffix in ["a", "b"] {
        write(
            &format!("fx/em_{suffix}.ts"),
            "file.particles({rate:20,lifetime:[0.5,0.5],color:{kind:'lookOutline'}})",
        );
        write(
            &format!("fx/mat_{suffix}.ts"),
            "file.effect({color:{kind:'moodTinted',base:[1,1,1,1],moodWeight:1}})",
        );
        write(
            &format!("fx/vfx_{suffix}.ts"),
            "file.vfx({duration:2,looping:true,elements:[{life:2,node:{kind:'light',intensity:5,color:{kind:'lookOutline'}}}]})",
        );
    }
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    #[derive(Default)]
    struct ColorSnap {
        emitter_colors: Vec<[f32; 4]>,
        effect_colors: Vec<[f32; 4]>,
        light_colors: Vec<glam::Vec3>,
    }
    struct ColorRecorder(Rc<RefCell<ColorSnap>>);
    impl RenderBackend for ColorRecorder {
        fn tier(&self) -> String {
            "none".into()
        }
        fn size(&self) -> (u32, u32) {
            (64, 64)
        }
        fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
            let mut s = self.0.borrow_mut();
            s.emitter_colors = scene
                .effects
                .particles
                .iter()
                .filter_map(|p| scene.emitter(p.emitter).map(|e| e.color))
                .collect();
            s.effect_colors = scene.effect_materials().iter().map(|m| m.color).collect();
            s.light_colors = scene.lighting.lights.iter().map(|l| l.color).collect();
            Ok(())
        }
        fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
            None
        }
    }

    let seen = Seen::default();
    set_hooks(Rc::new(Game(seen)));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 7 }))));
    let options = wire(json!({ "root": root.to_str().unwrap() }));
    let engine = og_engine_create(game, &options).unwrap();
    let snap = Rc::new(RefCell::new(ColorSnap::default()));
    set_render_backend(engine, Some(Box::new(ColorRecorder(snap.clone())))).unwrap();
    ticks(engine, 1);

    // Load pair A BEFORE applying any look.
    let em_a = og_runtime::og_load_emitter(engine, "base/fx/em_a".into()).unwrap();
    let _mat_a = og_runtime::og_load_effect(engine, "base/fx/mat_a".into()).unwrap();
    let vfx_a = og_load_vfx(engine, "base/fx/vfx_a".into()).unwrap();
    let pe_a = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
    og_runtime::og_world_insert(
        engine,
        pe_a,
        "og.ParticleSystem".into(),
        Some(&wire(json!({ "emitter": em_a }))),
    )
    .unwrap();
    let _ve_a = og_vfx_spawn(engine, Some(&wire(json!({ "asset": vfx_a })))).unwrap();

    let warm = og_runtime::og_load_look(engine, "base/looks/warm".into()).unwrap();
    let cold = og_runtime::og_load_look(engine, "base/looks/cold".into()).unwrap();

    // Apply warm look: pair A updates to warm orange-red outline and warm mood.
    og_runtime::og_render_apply_look(engine, warm as f64).unwrap();
    ticks(engine, 2);
    {
        let s = snap.borrow();
        assert!(
            s.emitter_colors.iter().any(|c| c[0] > 0.8 && c[2] < 0.05),
            "warm look must update loaded emitter color, got {:?}",
            s.emitter_colors
        );
        assert!(
            s.effect_colors.iter().any(|c| c[0] > c[2]),
            "warm look must update loaded effect material color, got {:?}",
            s.effect_colors
        );
        assert!(
            s.light_colors.iter().any(|c| c.x > 0.8 && c.z < 0.05),
            "warm look must update loaded Vfx light color, got {:?}",
            s.light_colors
        );
    }

    // Switch to cold look: pair A updates dynamically to blue outline and cold mood.
    og_runtime::og_render_apply_look(engine, cold as f64).unwrap();
    ticks(engine, 2);
    {
        let s = snap.borrow();
        assert!(
            s.emitter_colors.iter().any(|c| c[2] > 0.8 && c[0] < 0.05),
            "cold look must re-resolve loaded emitter color, got {:?}",
            s.emitter_colors
        );
        assert!(
            s.effect_colors.iter().any(|c| c[2] > c[0]),
            "cold look must re-resolve loaded effect material color, got {:?}",
            s.effect_colors
        );
        assert!(
            s.light_colors.iter().any(|c| c.z > 0.8 && c.x < 0.05),
            "cold look must re-resolve loaded Vfx light color, got {:?}",
            s.light_colors
        );
    }

    // Load pair B AFTER cold look is already active: must resolve immediately on load.
    let em_b = og_runtime::og_load_emitter(engine, "base/fx/em_b".into()).unwrap();
    let _mat_b = og_runtime::og_load_effect(engine, "base/fx/mat_b".into()).unwrap();
    let vfx_b = og_load_vfx(engine, "base/fx/vfx_b".into()).unwrap();
    let pe_b = og_runtime::og_world_spawn(engine, None).unwrap() as f64;
    og_runtime::og_world_insert(
        engine,
        pe_b,
        "og.ParticleSystem".into(),
        Some(&wire(json!({ "emitter": em_b }))),
    )
    .unwrap();
    let _ve_b = og_vfx_spawn(engine, Some(&wire(json!({ "asset": vfx_b })))).unwrap();
    ticks(engine, 2);
    {
        let s = snap.borrow();
        assert_eq!(s.emitter_colors.len(), 2);
        assert!(
            s.emitter_colors.iter().all(|c| c[2] > 0.8 && c[0] < 0.05),
            "emitter loaded after applyLook must inherit active cold look: {:?}",
            s.emitter_colors
        );
        assert!(
            s.light_colors.len() >= 2 && s.light_colors.iter().all(|c| c.z > 0.8 && c.x < 0.05),
            "vfx loaded after applyLook must inherit active cold look: {:?}",
            s.light_colors
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sustain_inline_bone_and_ribbon_effect_parity() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("og-runtime-vfx-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    crate::init_project(&root);
    let write = |path: &str, body: &str| {
        let p = root.join("content").join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            p,
            format!(
                "import {{file,ref}} from '@origingame/engine/author';\nexport default {body};\n"
            ),
        )
        .unwrap();
    };
    write(
        "fx/mat.ts",
        "file.effect({fresnel:{power:2},alpha:{kind:'curve',keys:[[0,1],[1,0]]}})",
    );
    write(
        "fx/channel.ts",
        "file.vfx({\n\
           duration: 1.5,\n\
           sustain: [0.3, 0.9],\n\
           events: [\n\
             { time: 0.1, name: 'intro' },\n\
             { time: 0.6, name: 'pulse' },\n\
             { time: 1.2, name: 'outro' }\n\
           ],\n\
           elements: [\n\
             { node: { kind: 'emitter', asset: { rate: 30, lifetime: [0.1, 0.1] } } },\n\
             { at: 0.0, life: 1.5, node: { kind: 'mesh', shape: { kind: 'ring' }, effect: { fresnel: { power: 2 } } } },\n\
             { at: 0.0, life: 1.5, node: { kind: 'trail', color: [1, 0, 0, 1], tailColor: [0, 0, 1, 0], look: { kind: 'emissive', opacity: 0.5 } } },\n\
             { at: 0.0, life: 1.5, node: { kind: 'beam', to: [0, 2, 0], look: { kind: 'emissive', opacity: 0.25 } } }\n\
           ]\n\
         })",
    );
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    #[derive(Default)]
    struct ParitySnap {
        particles: usize,
        meshes: usize,
        ribbon_effects: Vec<bool>,
        beam_looks: Vec<og_render::FxLook>,
    }
    struct ParityRecorder(Rc<RefCell<ParitySnap>>);
    impl RenderBackend for ParityRecorder {
        fn tier(&self) -> String {
            "none".into()
        }
        fn size(&self) -> (u32, u32) {
            (64, 64)
        }
        fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
            let mut s = self.0.borrow_mut();
            s.particles = scene.effects.particles.len();
            s.meshes = scene.effects.effect_meshes.len();
            s.ribbon_effects = scene
                .effects
                .ribbons
                .iter()
                .map(|r| r.effect.is_some())
                .collect();
            s.beam_looks = scene.effects.beams.iter().map(|b| b.look).collect();
            Ok(())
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
    let ended = og_system_define_system(
        "WatchEnd".into(),
        &wire(json!({ "reads": [{ "kind": "event", "name": "og.VfxEnded" }], "writes": [] })),
        WATCH_END,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 9, "systems": [watch, ended] }))));
    let options = wire(json!({ "root": root.to_str().unwrap() }));
    let engine = og_engine_create(game, &options).unwrap();
    let snap = Rc::new(RefCell::new(ParitySnap::default()));
    set_render_backend(engine, Some(Box::new(ParityRecorder(snap.clone())))).unwrap();
    ticks(engine, 1);

    let channel = og_load_vfx(engine, "base/fx/channel".into()).unwrap();
    let mat = og_runtime::og_load_effect(engine, "base/fx/mat".into()).unwrap();

    // 1. VfxSpawnDesc.bone validation: without parent -> refused; with both bone and node -> refused.
    assert!(
        og_vfx_spawn(
            engine,
            Some(&wire(json!({ "asset": channel, "bone": "Hand_R" }))),
        )
        .is_err()
    );
    let parent = og_runtime::og_world_spawn(engine, None).unwrap();
    assert!(
        og_vfx_spawn(
            engine,
            Some(&wire(
                json!({ "asset": channel, "parent": parent, "bone": "Hand_R", "node": 0 })
            )),
        )
        .is_err()
    );

    // 2. Sustain lifecycle + inline emitter/effect + trail/beam look parity.
    let e = og_vfx_spawn(engine, Some(&wire(json!({ "asset": channel })))).unwrap() as f64;
    // Play intro (0..0.3) + ~2 sustain passes (~1.5s = 90 ticks).
    ticks(engine, 90);
    assert!(
        og_world_alive(engine, e),
        "sustaining VFX must stay alive until stopped"
    );
    {
        let s = snap.borrow();
        assert_eq!(s.particles, 1, "inline emitter must run");
        assert_eq!(s.meshes, 1, "inline effect mesh must draw");
        assert!(
            s.beam_looks.iter().any(|l| matches!(
                l,
                og_render::FxLook::Emissive { opacity, .. } if (*opacity - 0.25).abs() < 1e-5
            )),
            "beam look must reach RenderScene: {:?}",
            s.beam_looks
        );
    }
    // Release sustain into outro!
    let stop_tick = og_world_get_tick(engine);
    og_runtime::og_world_set(
        engine,
        e,
        "og.Vfx".into(),
        &wire(json!({ "stopTick": stop_tick })),
    )
    .unwrap();
    // Run 65 more ticks: outro (0.6s = 36 ticks) + trail tail (0.4s = 24 ticks) + 1 tick for WatchEnd to read og.VfxEnded.
    ticks(engine, 65);
    assert!(
        !og_world_alive(engine, e),
        "released sustain VFX must end after outro"
    );
    let names: Vec<String> = seen.borrow().iter().map(|s| s.1.clone()).collect();
    assert_eq!(
        names,
        vec!["intro", "pulse", "pulse", "outro", "ended"],
        "sustain events must fire intro once, pulse per wrap, outro once, then ended: {names:?}"
    );

    // 3. og.render.ribbon forwards `effect` to RenderScene.
    og_runtime::og_render_ribbon(
        engine,
        Some(&wire(json!({
            "points": [
                { "position": { "x": 0, "y": 0, "z": 0 }, "width": 0.2 },
                { "position": { "x": 0, "y": 1, "z": 0 }, "width": 0.1 }
            ],
            "effect": mat
        }))),
    )
    .unwrap();
    ticks(engine, 1);
    assert_eq!(
        snap.borrow().ribbon_effects,
        vec![true],
        "RibbonDesc.effect must forward EffectMaterialHandle to RenderScene"
    );

    let _ = std::fs::remove_dir_all(&root);
}
