//! og.ContactResponse plays its sound and its effect once for each
//! og.SurfaceContact, in the tick that reads it, however time runs: many
//! ticks a frame, slow motion, a hit stop on the contact, a save loaded by
//! the same engine or by another.

use og_audio::{HeadlessMode, HeadlessSink};
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

/// The ticks a system read each contact, effect's start and sound's start.
#[derive(Clone, Debug, Default, PartialEq)]
struct Heard {
    contacts: Vec<u32>,
    effects: Vec<u32>,
    sounds: Vec<u32>,
}

#[derive(Default)]
struct Game {
    heard: RefCell<Heard>,
    /// Ticks of hit stop asked for at each contact.
    stop: u32,
}

impl Hooks for Game {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != og_api::host::DISPATCH_SYSTEM {
            return Ok(Value::Null);
        }
        let tick = og_world_get_tick(call.engine);
        let count = |name: &str| og_world_events(call.engine, name.into());
        let mut heard = self.heard.borrow_mut();
        let contacts = count("og.SurfaceContact").len();
        if contacts > 0 && self.stop > 0 {
            og_time_hit_stop(call.engine, self.stop)?;
        }
        heard.contacts.extend(vec![tick; contacts]);
        let started = |e: &WireValue| {
            let WireValue::Object(e) = e else {
                panic!("expected VfxEvent fields");
            };
            matches!(&e["name"], WireValue::String(n) if n == "start")
        };
        let effects = count("og.VfxEvent").iter().filter(|e| started(e)).count();
        heard.effects.extend(vec![tick; effects]);
        let sounds = count("og.SoundStarted").len();
        heard.sounds.extend(vec![tick; sounds]);
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        std::fs::read(path).map_or_else(|e| Fetch::Failed(format!("{path}: {e}")), Fetch::Ready)
    }
}

/// Three balls bouncing on a floor, answered by one response, and one no
/// contact is for.
fn world() -> u32 {
    og_host_begin_bundle();
    let reads: Vec<Value> = ["og.SurfaceContact", "og.VfxEvent", "og.SoundStarted"]
        .map(|name| json!({ "kind": "event", "name": name }))
        .to_vec();
    let hear = og_system_define_system(
        "Hear".into(),
        &wire(json!({ "reads": reads, "writes": [] })),
        1,
    );
    let game = og_game_game(Some(&wire(json!({ "seed": 5, "systems": [hear] }))));
    let root = crate::vfx::project().to_str().unwrap();
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    let spawn = |name: &str, at: [f32; 3], parts: &[(&str, Value)]| {
        let at = json!({ "name": name, "position": { "x": at[0], "y": at[1], "z": at[2] } });
        let e = og_world_spawn(engine, Some(&wire(at))).unwrap() as f64;
        for (part, value) in parts {
            og_world_insert(engine, e, (*part).into(), Some(&wire(value.clone()))).unwrap();
        }
    };
    let floor = json!({ "shape": "box", "size": { "x": 60, "y": 1, "z": 60 }, "surfaceTag": 9 });
    spawn("floor", [0.0, -0.5, 0.0], &[("og.Collider", floor)]);
    for (i, y) in [1.0, 1.7, 2.6].into_iter().enumerate() {
        let ball = json!({ "shape": "sphere", "radius": 0.3, "restitution": 0.6, "surfaceTag": 1 });
        spawn(
            &format!("ball-{i}"),
            [i as f32 * 3.0, y, 0.0],
            &[("og.RigidBody", json!({})), ("og.Collider", ball)],
        );
    }
    let click = json!({ "samples": vec![0.25; 480], "rate": 48000, "channels": 1 });
    let click = og_audio_create_sound(engine, Some(&wire(click))).unwrap();
    let vfx = og_load_vfx(engine, "base/fx/contact".into()).unwrap();
    for (name, tag) in [("answers", 9), ("other", 4)] {
        let response = json!({ "kind": 0, "surfaceTag": tag, "vfx": vfx, "strongest": 5,
            "volume": { "x": 0.2, "y": 1 }, "scale": { "x": 0.5, "y": 2 } });
        let event = json!({ "sounds": [click] });
        spawn(
            name,
            [0.0, 0.0, 0.0],
            &[("og.AudioEvent", event), ("og.ContactResponse", response)],
        );
    }
    engine
}

/// A number of component `part` on the entity called `name`.
fn number(engine: u32, name: &str, part: &str, field: &str) -> u32 {
    let e = og_world_find(engine, name.into()).unwrap() as f64;
    let WireValue::Object(v) = og_world_get(engine, e, part.into()).unwrap() else {
        panic!("{part} is a record");
    };
    let WireValue::Number(n) = v[field] else {
        panic!("{part}.{field} is a number");
    };
    n as u32
}

/// Runs to `until`, `step` ticks a frame. The plays the sink was sent.
fn run(engine: u32, until: u32, step: u32) -> u64 {
    let mut sink = HeadlessSink::new(&og_audio::link(engine).unwrap(), HeadlessMode::Null);
    while og_world_get_tick(engine) < until {
        let left = until - og_world_get_tick(engine);
        let answer = og_engine_advance(engine, step.min(left));
        assert!(answer.ok, "{answer:?}");
        sink.pump();
    }
    sink.stats().plays
}

/// Each contact was answered by one sound and one effect, both started in
/// the tick that read it, and the counts the game reads say so.
fn once(engine: u32, heard: &Heard, plays: u64, what: &str) {
    let next: Vec<u32> = heard.contacts.iter().map(|t| t + 1).collect();
    assert_eq!(heard.effects, next, "{what}: effects");
    assert_eq!(heard.sounds, next, "{what}: sounds");
    assert_eq!(plays, next.len() as u64, "{what}: plays the sink was sent");
    let n = next.len() as u32;
    let counts = |who| {
        [
            number(engine, who, "og.ContactResponse", "answered"),
            number(engine, who, "og.ContactResponse", "effects"),
            number(engine, who, "og.AudioEvent", "played"),
        ]
    };
    assert_eq!(counts("answers"), [n; 3], "{what}");
    assert_eq!(counts("other"), [0; 3], "{what}");
}

#[test]
fn a_contact_is_answered_by_one_sound_and_one_effect_however_time_runs() {
    const END: u32 = 200;
    let hear = |stop| {
        let game = Rc::new(Game {
            stop,
            ..Game::default()
        });
        set_hooks(game.clone());
        game
    };
    let game = hear(0);
    let engine = world();
    let plays = run(engine, END, 1);
    let plain = game.heard.take();
    // Each ball bounces more than once; all settle before END.
    assert!(plain.contacts.len() >= 6, "{plain:?}");
    once(engine, &plain, plays, "a tick a frame");
    og_engine_destroy(engine);

    let engine = world();
    let plays = run(engine, END, 7);
    assert_eq!(game.heard.take(), plain, "seven ticks a frame");
    once(engine, &plain, plays, "seven ticks a frame");
    og_engine_destroy(engine);

    let engine = world();
    og_time_set_scale(engine, 0.2).unwrap();
    let plays = run(engine, END * 5, 1);
    let slow = game.heard.take();
    assert!(slow.contacts.len() >= 6, "{slow:?}");
    once(engine, &slow, plays, "slow motion");
    og_engine_destroy(engine);

    let game = hear(7);
    let engine = world();
    let plays = run(engine, END * 2, 1);
    let stopped = game.heard.take();
    assert!(stopped.contacts.len() >= 6, "{stopped:?}");
    once(engine, &stopped, plays, "a hit stop at each contact");
    og_engine_destroy(engine);

    // Saved between the contact being sent and being answered, then loaded twice.
    let game = hear(0);
    let engine = world();
    let at = plain.contacts[2] - 1;
    let early = run(engine, at, 1);
    let save = og_world_snapshot(engine, None).unwrap();
    let before = game.heard.take();
    run(engine, END, 1);
    let rest = game.heard.take();
    let whole = |rest: Heard| Heard {
        contacts: [before.contacts.clone(), rest.contacts].concat(),
        effects: [before.effects.clone(), rest.effects].concat(),
        sounds: [before.sounds.clone(), rest.sounds].concat(),
    };
    assert_eq!(whole(rest), plain);
    for load in [engine, world()] {
        og_world_restore(load, save.clone(), None).unwrap();
        let plays = run(load, END, 1);
        let heard = whole(game.heard.take());
        assert_eq!(heard, plain);
        once(load, &plain, early + plays, "a loaded save");
    }
    og_engine_destroy(engine);
}
