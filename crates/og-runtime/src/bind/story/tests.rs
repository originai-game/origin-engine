//! og.story's contracts with the rest of the engine: a bark reads og.play's
//! facts, a rule answers a concept, a line the game says shows as it is and
//! is saved, and a voiced line plays on the voice bus at its speaker.

use super::*;
use crate::host::wire::{ToJson, WireValue, encode_value};
use crate::{
    Dispatch, Fetch, Hooks, og_audio_create_sound, og_engine_advance, og_engine_create,
    og_game_game, og_host_begin_bundle, og_play_fact_set, og_play_rule_add, og_world_get,
    og_world_insert, og_world_restore, og_world_snapshot, og_world_spawn, set_hooks,
};
use std::rc::Rc;

struct NoHooks;
impl Hooks for NoHooks {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

fn wire(v: Value) -> Vec<u8> {
    encode_value(&WireValue::from(v))
}

fn make_engine() -> u32 {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    og_engine_create(game, &wire(json!({}))).unwrap()
}

fn spawn(world: u32, desc: Value) -> u64 {
    og_world_spawn(world, Some(&wire(desc))).unwrap()
}

fn tick(world: u32) {
    let answer = og_engine_advance(world, 1);
    assert!(answer.ok, "{answer:?}");
}

fn component(world: u32, entity: u64, name: &str) -> Value {
    og_world_get(world, entity as f64, name.into())
        .unwrap()
        .to_json()
}

const WATCH: &str = "#og-profile:yarn-spinner-3.2.2
#og-name:watch
title: Start
---
Guard: Move along. #line:watch.start
===
title: Quiet
og-topic: watch
og-when: fact.alarm == false
---
All quiet. #line:watch.quiet
===
title: Alarm
og-topic: watch
og-priority: 5
og-when: fact.alarm
---
Intruder! #line:watch.alarm
===
title: Grudge
og-topic: mood
og-when: self.fact.mood == \"angry\"
---
Leave me be. #line:watch.grudge
===
";

fn load_watch(world: u32) {
    let dialogue = og_story::yarn::compile(WATCH).unwrap();
    let bytes = og_story::asset::Asset::Dialogue(dialogue)
        .to_bytes()
        .unwrap();
    load::insert(world, &bytes).unwrap();
}

fn bark(world: u32, entity: u64, topic: &str) {
    og_story_bark(
        world,
        Some(&wire(json!({ "entity": entity, "topic": topic }))),
    )
    .unwrap();
}

#[test]
fn a_bark_reads_the_facts_and_a_rule_answers_a_concept() {
    let world = make_engine();
    let guard = spawn(world, json!({ "name": "guard" }));
    let grump = spawn(world, json!({ "name": "grump" }));
    let other = spawn(world, json!({ "name": "other" }));
    load_watch(world);

    // A global fact, read as `fact.<key>`.
    og_play_fact_set(world, 0.0, "alarm".into(), &wire(json!(false))).unwrap();
    bark(world, guard, "watch");
    tick(world);
    let said = og_story_barks(world);
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].bark, "Quiet");

    og_play_fact_set(world, 0.0, "alarm".into(), &wire(json!(true))).unwrap();
    bark(world, guard, "watch");
    tick(world);
    assert_eq!(og_story_barks(world)[0].bark, "Alarm");

    // An entity's own fact, read as `self.fact.<key>`: the other has none.
    og_play_fact_set(world, grump as f64, "mood".into(), &wire(json!("angry"))).unwrap();
    bark(world, other, "mood");
    bark(world, grump, "mood");
    tick(world);
    let said = og_story_barks(world);
    assert!(said.iter().all(|b| b.entity != other), "{said:?}");
    assert!(
        said.iter().any(|b| b.entity == grump && b.bark == "Grudge"),
        "{said:?}"
    );

    // The most specific rule that matches answers; no rule, no answer.
    og_play_rule_add(
        world,
        Some(&wire(json!({
            "id": "greet", "concept": "greet", "response": "Hello.",
        }))),
    )
    .unwrap();
    og_play_rule_add(
        world,
        Some(&wire(json!({
            "id": "greet-angry", "concept": "greet", "response": "What do you want?",
            "criteria": [{ "key": "mood", "op": "eq", "value": "angry" }],
        }))),
    )
    .unwrap();
    assert_eq!(
        og_story_respond(world, grump as f64, "greet".into()).as_deref(),
        Some("What do you want?")
    );
    assert_eq!(
        og_story_respond(world, other as f64, "greet".into()).as_deref(),
        Some("Hello.")
    );
    assert_eq!(
        og_story_respond(world, guard as f64, "farewell".into()),
        None
    );
}

#[test]
fn a_line_said_shows_as_it_is_ends_on_advance_and_is_saved() {
    let world = make_engine();
    let merchant = spawn(world, json!({ "name": "merchant" }));
    // No dialogue is loaded: the first line said registers the story.
    let say = |conversation: u32, text: &str| {
        og_story_say(
            world,
            conversation,
            Some(&wire(json!({
                "speaker": "merchant", "text": text, "expression": "smile",
                "cast": { "merchant": merchant },
            }))),
        )
    };
    let conversation = say(0, "Fresh bread, {still} warm!").unwrap();
    assert!(say(0, "").is_err(), "a line needs its text");
    let view = og_story_view(world, conversation).unwrap();
    assert_eq!(view.text, "Fresh bread, {still} warm!");
    assert_eq!(view.key, "");
    assert!(view.spans.is_empty() && view.choices.is_empty());
    assert_eq!(view.speaker.id, "merchant");
    assert_eq!(view.speaker.name, "merchant");
    assert_eq!(view.speaker.entity, merchant);
    assert_eq!(view.speaker.expression, "smile");
    assert!(!view.ended);

    assert_eq!(
        say(conversation, "Two coins a loaf.").unwrap(),
        conversation
    );
    let history = og_story_history(world, conversation);
    assert_eq!(
        history.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["Fresh bread, {still} warm!", "Two coins a loaf."]
    );

    og_story_say_bark(world, merchant as f64, "Nice weather.".into(), None).unwrap();
    assert!(og_story_say_bark(world, 0.0, "x".into(), None).is_err());
    tick(world);
    let barks = og_story_barks(world);
    assert_eq!(barks.len(), 1);
    assert_eq!(barks[0].text, "Nice weather.");
    assert_eq!(barks[0].entity, merchant);
    // Three seconds of ticks from the tick it was said in.
    let rate = engine(world).unwrap().state.borrow().rate;
    assert_eq!(barks[0].ticks_left, rate * 3);

    // The line's own words are the story's: a save keeps them.
    let save = og_world_snapshot(world, None).unwrap();
    let restored = make_engine();
    og_world_restore(restored, save, None).unwrap();
    let view = og_story_view(restored, conversation).unwrap();
    assert_eq!(view.text, "Two coins a loaf.");
    assert_eq!(og_story_barks(restored)[0].text, "Nice weather.");

    og_story_advance(world, conversation).unwrap();
    assert!(og_story_view(world, conversation).unwrap().ended);
    assert!(say(conversation, "Come again.").is_err());
}

#[test]
fn a_voiced_line_plays_on_the_voice_bus_at_its_speaker_who_looks_at_the_listener() {
    let world = make_engine();
    let speaker = spawn(
        world,
        json!({ "name": "speaker", "position": { "x": 1, "y": 0, "z": 0 } }),
    );
    let listener = spawn(
        world,
        json!({ "name": "listener", "position": { "x": 3, "y": 0, "z": 4 } }),
    );
    let ghost = spawn(world, json!({ "name": "ghost", "bare": true }));
    og_world_insert(world, speaker as f64, "og.LookAt".into(), None).unwrap();
    // A constraint on an entity of its own that turns the speaker's
    // skeleton (its eyes), and one that turns another's.
    let aim = |name: &str, skeleton: u64| {
        let e = spawn(world, json!({ "name": name, "bare": true }));
        let at = wire(json!({ "skeleton": skeleton }));
        og_world_insert(world, e as f64, "og.LookAt".into(), Some(&at)).unwrap();
        e
    };
    let (eyes, others) = (aim("eyes", speaker), aim("others", listener));

    // A clip the engine already holds, as og.story.load leaves a dialogue's.
    let sound = og_audio_create_sound(
        world,
        Some(&wire(
            json!({ "samples": vec![0.25; 8000], "rate": 8000, "channels": 1 }),
        )),
    )
    .unwrap();
    let rate = engine(world).unwrap().state.borrow().rate;
    with(world, |rt| {
        rt.voices.insert("voices/hello".into(), sound);
        rt.lib.voice_ticks.insert("voices/hello".into(), rate);
    });

    let say = |who: &str| {
        og_story_say(
            world,
            0,
            Some(&wire(json!({
                "speaker": who, "text": "Hello.", "voice": "voices/hello",
                "cast": { "a": speaker, "b": listener, "ghost": ghost },
            }))),
        )
        .unwrap()
    };
    let placed = say("a");
    tick(world);
    let voice = |conversation: u32| {
        with(world, |rt| {
            rt.story.as_ref().unwrap().voices[&format!("c{conversation}")].1
        })
    };
    let source = component(world, voice(placed), "og.AudioSource");
    assert_eq!(source["bus"], "voice");
    assert_eq!(source["spatial"], true);
    assert_eq!(source["sound"], json!(sound));
    assert_eq!(
        component(world, voice(placed), "og.Parent")["entity"],
        json!(speaker)
    );
    // The speaker turns to whom it speaks to, with every constraint that
    // turns its skeleton.
    for e in [speaker, eyes] {
        assert_eq!(
            component(world, e, "og.LookAt")["target"],
            json!({ "x": 3, "y": 0, "z": 4 })
        );
    }
    assert_eq!(
        component(world, others, "og.LookAt")["target"],
        json!({ "x": 0, "y": 0, "z": 0 })
    );

    // A speaker with no place is heard everywhere.
    let unplaced = say("ghost");
    tick(world);
    let source = component(world, voice(unplaced), "og.AudioSource");
    assert_eq!(source["bus"], "voice");
    assert_eq!(source["spatial"], false);
    assert!(og_world_get(world, voice(unplaced) as f64, "og.Parent".into()).is_err());
}

#[test]
fn a_shot_blends_over_the_seconds_the_game_set_and_the_counters_keep_them() {
    let world = make_engine();
    let actor = spawn(world, json!({ "name": "actor" }));
    let camera = spawn(world, json!({ "name": "closeup" }));
    og_world_insert(world, camera as f64, "og.VirtualCamera".into(), None).unwrap();
    load_watch(world);
    // The game's own write of og.Story, as its resource handle makes it.
    {
        let eng = engine(world).unwrap();
        let layout = eng.state.borrow().layouts.get(STORY).cloned().unwrap();
        let mut w = eng.world().unwrap();
        let id = w.id_by_name(STORY).unwrap();
        let now = w.resource_bytes(id).unwrap();
        let next = layout
            .encode(Some(&now), Some(&json!({ "shotBlend": 0.5 })))
            .unwrap();
        w.insert_resource_bytes(id, &next).unwrap();
    }
    og_story_say(
        world,
        0,
        Some(&wire(json!({
            "speaker": "actor", "text": "Look.", "shot": "closeup",
            "cast": { "actor": actor },
        }))),
    )
    .unwrap();
    tick(world);
    let brain = crate::og_world_resource(world, BRAIN.into())
        .unwrap()
        .to_json();
    assert_eq!(brain["solo"], json!(camera));
    assert_eq!(brain["soloBlend"], json!(0.5));
    let story = crate::og_world_resource(world, STORY.into())
        .unwrap()
        .to_json();
    assert_eq!(story["shotBlend"], json!(0.5));
    assert_eq!(story["lines"], json!(1));
    assert_eq!(story["conversations"], json!(1));
}
