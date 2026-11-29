//! og.flow snapshot and restore determinism: a flow restored mid-window
//! (with its queued ops, gestures, transcript and music) gives the same
//! `tick`, world hash, `FlowView` and `og.flow.history` as an uninterrupted
//! run.

use og_runtime::wire::{self, WireValue};
use og_runtime::{
    Dispatch, Fetch, Hooks, og_engine_create, og_engine_frame, og_engine_probe_dump,
    og_flow_choose, og_flow_history, og_flow_inspect, og_flow_load, og_flow_set_fit,
    og_flow_set_music, og_flow_set_speed, og_flow_start, og_flow_view, og_game_game,
    og_host_begin_bundle, og_load_sound, og_story_load, og_system_define_system, og_world_events,
    og_world_find, og_world_get, og_world_get_tick, og_world_restore, og_world_snapshot, set_hooks,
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
            .join(format!("og-runtime-flow-accept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, bytes: &str| {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };

        write("og-project.json", r#"{"name":"FlowAccept","engine":"0.9.0"}"#);
        write("project.ts", "import {defineProject} from '@origingame/engine/author'; export default defineProject({id:'flow-accept',entry:'src/main.ts'});");
        write("src/main.ts", "export default {};\n");
        write(
            "content/scenes/room.ts",
            "import {file,ref} from '@origingame/engine/author';export default file.scene({entities:[{name:'stage',prefab:ref('base/prefabs/stage'),components:{'og.Transform':{position:[2,3,7]},'og.AudioSource':{volume:0.375}}}]});",
        );
        write(
            "content/prefabs/stage.ts",
            "import {file,ref} from '@origingame/engine/author';export default file.prefab({entity:{name:'stage',components:{'og.AudioSource':{sound:ref('base/sounds/chime'),playing:false,volume:0.25}}}});",
        );
        write(
            "content/sounds/chime.ts",
            "import {file} from '@origingame/engine/author';export default file.sound({rate:8000,channels:1,samples:[0,0.25,-0.5]});",
        );

        let pcm: Vec<f32> = (0..12_000)
            .map(|i| og_core::math::sin(i as f32 * 0.05) * 0.2)
            .collect();
        let bgm = root.join("assets/bgm/theme.wav");
        std::fs::create_dir_all(bgm.parent().unwrap()).unwrap();
        std::fs::write(bgm, og_audio::wav(&pcm, 1, 48_000)).unwrap();
        write(
            "content/bgm/theme.ts",
            "import {file} from '@origingame/engine/author';export default file.import({kind:'sound',source:'assets/bgm/theme.wav'});",
        );

        write(
            "assets/subs/intro.vtt",
            "WEBVTT\n\n\
             00:00.000 --> 00:01.000 line:0%\n\
             <v Lin><i>Watch</i> <font color=\"#ffdd66\"><b>closely</b></font>!\n",
        );

        // Intro: idle choice loop 0.3..0.6, circle inspect hotspot, choice hotspot.
        write(
            "content/timelines/intro.ts",
            r#"import {file, ref} from '@origingame/engine/author';
export default file.timeline({name:'Intro',duration:2,tracks:[
    {kind:'scene',keys:[{time:0,value:{scene:ref('base/scenes/room')}}]},
    {kind:'caption',imports:[{source:'assets/subs/intro.vtt'}]},
    {kind:'marker',keys:[
        {time:0.1,value:{name:'flow.open'}},
        {time:0.25,value:{name:'flow.loopStart'}},
        {time:0.5,value:{name:'flow.loopEnd'}},
        {time:1.4,value:{name:'flow.lock'}},
        {time:1.8,value:{name:'flow.cut'}}
    ]},
    {kind:'hotspot',keys:[
        {time:0,value:{id:'clue_letter',kind:'inspect',shape:'circle',label:'Letter',rect:[0.2,0.3,0.1,0.1]}},
        {time:0.1,value:{id:'door',kind:'choice',shape:'rect',rect:[0.6,0.2,0.2,0.4]}}
    ]}
]});"#,
        );

        // QTE scene: swipe + drag + default.
        write(
            "content/timelines/qte.ts",
            r#"import {file, ref} from '@origingame/engine/author';
export default file.timeline({name:'Qte',duration:1.5,tracks:[
    {kind:'scene',keys:[{time:0,value:{scene:ref('base/scenes/room')}}]},
    {kind:'marker',keys:[
        {time:0.05,value:{name:'flow.open'}},
        {time:1.1,value:{name:'flow.lock'}},
        {time:1.3,value:{name:'flow.cut'}}
    ]}
]});"#,
        );

        // Dissolve scene: 0.3s dissolve, caption, chapter.
        write(
            "content/timelines/dissolve.ts",
            r#"import {file, ref} from '@origingame/engine/author';
export default file.timeline({name:'Dissolve',duration:1.2,tracks:[
    {kind:'scene',keys:[{time:0,value:{scene:ref('base/scenes/room')}}]},
    {kind:'caption',keys:[{time:0,value:{end:1,text:'Fresh scene line'}}]}
]});"#,
        );

        // Ending scene.
        write(
            "content/timelines/ending.ts",
            r#"import {file, ref} from '@origingame/engine/author';
export default file.timeline({name:'Ending',duration:0.5,tracks:[
    {kind:'scene',keys:[{time:0,value:{scene:ref('base/scenes/room')}}]}
]});"#,
        );

        // Short segment for decks:1 self-loop check.
        write(
            "content/timelines/loop_one.ts",
            r#"import {file, ref} from '@origingame/engine/author';
export default file.timeline({name:'LoopOne',duration:0.4,tracks:[
    {kind:'scene',keys:[{time:0,value:{scene:ref('base/scenes/room')}}]},
    {kind:'marker',keys:[{time:0.3,value:{name:'flow.cut'}}]}
]});"#,
        );

        write(
            "content/story/film.ts",
            "import {file,input,ref} from '@origingame/engine/author';export default file.dialogue({yarn:input.text('sources/story/film.yarn'),assets:{'bgm/theme.wav':ref('base/bgm/theme'),'base/timelines/intro':ref('base/timelines/intro'),'base/timelines/qte':ref('base/timelines/qte'),'base/timelines/dissolve':ref('base/timelines/dissolve'),'base/timelines/ending':ref('base/timelines/ending'),'base/timelines/loop_one':ref('base/timelines/loop_one')}});",
        );
        write(
            "sources/story/film.yarn",
            "#og-profile:yarn-spinner-3.2.2\n\
             #og-name:film\n\
             title: Intro\n\
             og-flow: base/timelines/intro\n\
             og-flow-title: Prologue\n\
             og-flow-music: bgm/theme.wav volume=0.8 fade=0.1 duck=0.35\n\
             ---\n\
             <<declare $trust = 1>>\n\
             -> Rush out #line:rush #immediate\n\
                 <<set $trust = 2>>\n\
                 <<jump DissolveNext>>\n\
             -> Inspect door #line:door #hotspot:door #default\n\
                 <<jump QteScene>>\n\
             ===\n\
             title: QteScene\n\
             og-flow: base/timelines/qte\n\
             og-flow-title: Rooftop\n\
             ---\n\
             -> Leap up #line:leap #qte:swipe:up #immediate\n\
                 <<jump DissolveNext>>\n\
             -> Pull lever #line:pull #qte:drag:right\n\
                 <<jump Ending>>\n\
             -> Wait #line:wait #default\n\
                 <<jump Ending>>\n\
             ===\n\
             title: DissolveNext\n\
             og-flow: base/timelines/dissolve\n\
             og-flow-title: Chapter Two\n\
             og-flow-chapter: ch2\n\
             og-flow-dissolve: 0.3\n\
             og-flow-music: bgm/theme.wav volume=0.7 fade=0.1 duck=0.35\n\
             ---\n\
             <<jump Ending>>\n\
             ===\n\
             title: Ending\n\
             og-flow: base/timelines/ending\n\
             og-flow-ending: true_end\n\
             og-flow-music: none fade=0.1\n\
             ---\n\
             ===\n\
             title: LoopOne\n\
             og-flow: base/timelines/loop_one\n\
             ---\n\
             <<jump LoopOne>>\n\
             ===\n",
        );

        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        root
    })
}

#[derive(Default)]
struct Events {
    segments: Vec<String>,
    chapters: Vec<String>,
    inspected: Vec<(String, String)>,
    qte_results: Vec<(String, u32, String)>,
    ended: Vec<String>,
}

struct TestHost(Rc<RefCell<Events>>);

fn fields(value: WireValue) -> std::collections::BTreeMap<String, WireValue> {
    let WireValue::Object(fields) = value else {
        panic!("expected record fields, got {value:?}");
    };
    fields
}

impl Hooks for TestHost {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind == 0 && call.id == WATCH {
            let read_ev = |name: &str| {
                og_world_events(call.engine, name.into())
                    .into_iter()
                    .map(fields)
            };
            let text = |e: &std::collections::BTreeMap<String, WireValue>, k: &str| match &e[k] {
                WireValue::String(s) => s.clone(),
                value => panic!("expected string {k}, got {value:?}"),
            };
            let mut ev = self.0.borrow_mut();
            for e in read_ev("og.FlowSegment") {
                ev.segments.push(text(&e, "node"));
            }
            for e in read_ev("og.FlowChapter") {
                ev.chapters.push(text(&e, "chapter"));
            }
            for e in read_ev("og.FlowInspected") {
                ev.inspected.push((text(&e, "node"), text(&e, "hotspot")));
            }
            for e in read_ev("og.FlowQteResult") {
                let WireValue::Number(choice) = e["choice"] else {
                    panic!("expected numeric choice");
                };
                ev.qte_results
                    .push((text(&e, "node"), choice as u32, text(&e, "grade")));
            }
            for e in read_ev("og.FlowEnded") {
                ev.ended.push(text(&e, "ending"));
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

fn setup_engine(events: Rc<RefCell<Events>>) -> u32 {
    set_hooks(Rc::new(TestHost(events)));
    og_host_begin_bundle();
    let watch = og_system_define_system(
        "WatchFlow".into(),
        &wire(json!({
            "reads": [
                { "kind": "event", "name": "og.FlowSegment" },
                { "kind": "event", "name": "og.FlowChapter" },
                { "kind": "event", "name": "og.FlowInspected" },
                { "kind": "event", "name": "og.FlowQteResult" },
                { "kind": "event", "name": "og.FlowEnded" }
            ],
            "writes": []
        })),
        WATCH,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 17, "systems": [watch] }))));
    let options = wire(json!({ "root": project().to_str().unwrap() }));
    let engine = og_engine_create(game, &options).unwrap();
    og_story_load(engine, "base/story/film".into()).unwrap();
    og_flow_load(engine, "film".into()).unwrap();
    engine
}

fn world_hash(engine: u32) -> String {
    let wire::DumpResult::World(world) = og_engine_probe_dump(engine, None).unwrap() else {
        panic!("expected a world dump");
    };
    world.hash
}

#[test]
fn flow_snapshot_restore_determinism() {
    let ev_a = Rc::new(RefCell::new(Events::default()));
    let a = setup_engine(ev_a);
    let flow = og_flow_start(a, Some(&wire(json!({ "dialogue": "film" })))).unwrap() as f64;

    // Advance into Intro's idle loop, inspect clue, set speed & music, queue choice.
    ticks(a, 24);
    let stage = og_world_find(a, "stage".into()).expect("timeline placed the TS scene") as f64;
    let audio = fields(og_world_get(a, stage, "og.AudioSource".into()).unwrap());
    assert_eq!(
        audio["sound"],
        WireValue::Number(og_load_sound(a, "base/sounds/chime".into()).unwrap() as f64)
    );
    assert_eq!(audio["volume"], WireValue::Number(0.375));
    assert_eq!(
        fields(og_world_get(a, stage, "og.Transform".into()).unwrap())["position"],
        WireValue::from(json!({"x":2.0,"y":3.0,"z":7.0}))
    );
    let source = project().join("content/scenes/room.ts");
    let before = std::fs::read(&source).unwrap();
    let info = wire::ToJson::to_json(
        &og_engine_probe_dump(a, Some(&wire(json!({"what":"entity","id":"stage"})))).unwrap(),
    );
    assert_eq!(info["prefab"]["prefab"], "base/prefabs/stage", "{info}");
    let commands = og_runtime::og_commands_help(a);
    for removed in ["save_scene", "apply_prefab"] {
        assert!(!commands.iter().any(|c| c.name == removed));
    }
    og_runtime::og_engine_probe_commands(a, "0:revert_prefab:stage:AudioSource.volume".into());
    ticks(a, 1);
    assert_eq!(
        fields(og_world_get(a, stage, "og.AudioSource".into()).unwrap())["volume"],
        WireValue::Number(0.25)
    );
    let set = og_runtime::og_engine_probe_set(
        a,
        "stage.og.AudioSource.playbackRate".into(),
        &wire(json!(1.75)),
    );
    assert!(set.ok, "{set:?}");
    assert_eq!(
        fields(og_world_get(a, stage, "og.AudioSource".into()).unwrap())["playbackRate"],
        WireValue::Number(1.75)
    );
    og_runtime::og_engine_probe_commands(a, "0:revert_prefab:stage".into());
    ticks(a, 1);
    assert_eq!(
        fields(og_world_get(a, stage, "og.AudioSource".into()).unwrap())["playbackRate"],
        WireValue::Number(1.0)
    );
    let set = og_runtime::og_engine_probe_set(
        a,
        "stage.og.AudioSource.volume".into(),
        &wire(json!(0.375)),
    );
    assert!(set.ok, "{set:?}");
    assert_eq!(std::fs::read(&source).unwrap(), before);
    og_flow_inspect(a, flow, "clue_letter".into()).unwrap();
    og_flow_set_speed(a, flow, 1.5).unwrap();
    og_flow_set_music(
        a,
        flow,
        Some(&wire(
            json!({ "sound": "base/bgm/theme", "volume": 0.6, "fade": 0.2, "duck": 0.5 }),
        )),
    )
    .unwrap();
    ticks(a, 2);
    og_flow_choose(a, flow, 0).unwrap();

    // Snapshot mid-window with queued op, inspected clue, history, and persistent BGM!
    let snap = og_world_snapshot(a, None).unwrap();

    // Continue engine A through DissolveNext to Ending.
    ticks(a, 110);
    let hash_a = world_hash(a);
    let tick_a = og_world_get_tick(a);
    let view_a = og_flow_view(a, flow).unwrap();
    let hist_a = og_flow_history(a, flow);
    assert!(view_a.ended && view_a.ending == "true_end", "{view_a:?}");
    assert_eq!(view_a.dialogue, "film");

    // Restore snapshot into fresh engine B and advance the exact same 110 ticks.
    let ev_b = Rc::new(RefCell::new(Events::default()));
    let b = setup_engine(ev_b);
    og_world_restore(b, snap, None).unwrap();
    // Immediate post-restore view must already be valid before the next tick.
    assert!(og_flow_view(b, flow).is_some());
    // Viewport fit is presentation-only and must not perturb simulation determinism.
    og_flow_set_fit(b, flow, "contain".into()).unwrap();
    ticks(b, 110);

    assert_eq!(og_world_get_tick(b), tick_a);
    assert_eq!(world_hash(b), hash_a, "restored flow world hash diverged");
    let view_b = og_flow_view(b, flow).unwrap();
    assert_eq!(view_b.dialogue, view_a.dialogue);
    assert_eq!(view_b.node, view_a.node);
    assert_eq!(view_b.time, view_a.time);
    assert_eq!(view_b.ended, view_a.ended);
    assert_eq!(view_b.ending, view_a.ending);
    assert_ne!(view_b.fit, view_a.fit);
    assert_eq!(og_flow_history(b, flow), hist_a);
}
