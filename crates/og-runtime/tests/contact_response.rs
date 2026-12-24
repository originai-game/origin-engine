//! og.ContactResponse plays its sound and its effect once for each
//! og.SurfaceContact, in the tick that reads it, however time runs: many
//! ticks a frame, slow motion, a hit stop on the contact, a save loaded by
//! the same engine or by another, a rollback that takes the contact back.

use og_audio::{HeadlessMode, HeadlessSink};
use og_runtime::wire::{RoomHostOp, ToJson, WireValue};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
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

/// What each tick of an engine read as it last ran: the contacts, effects
/// started and sounds started, and what the agent heard.
#[derive(Clone, Debug, Default, PartialEq)]
struct Read {
    counts: [usize; 3],
    heard: Option<String>,
}

/// Two peers over one floor that each lowers and lifts.
#[derive(Default)]
struct Rollback {
    ticks: RefCell<BTreeMap<(u32, u32), Read>>,
    /// By engine: the contacts a tick answered that it did not have when it ran
    /// again.
    withdrawn: RefCell<BTreeMap<u32, usize>>,
}

impl Hooks for Rollback {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != og_api::host::DISPATCH_SYSTEM {
            return Ok(Value::Null);
        }
        let engine = call.engine;
        let field = |name: &str, part: &str| {
            let e = og_world_find(engine, name.into()).unwrap() as f64;
            let WireValue::Object(v) = og_world_get(engine, e, part.into()).unwrap() else {
                panic!("{part} is a record");
            };
            v
        };
        let low: f64 = ["seat-0", "seat-1"]
            .map(|seat| match field(seat, "og.PlayerInput")["x"] {
                WireValue::Number(x) => x,
                _ => panic!("a number"),
            })
            .iter()
            .sum();
        let floor = og_world_find(engine, "floor".into()).unwrap() as f64;
        let at = json!({ "position": { "x": 0, "y": -0.5 - low, "z": -3 } });
        og_world_set(engine, floor, "og.Transform".into(), &wire(at))?;

        let events = |name: &str| og_world_events(engine, name.into());
        let started = |e: &WireValue| {
            matches!(e, WireValue::Object(e)
                if matches!(&e["name"], WireValue::String(n) if n == "start"))
        };
        let ear = field("ear", "og.Perception");
        let read = Read {
            counts: [
                events("og.SurfaceContact").len(),
                events("og.VfxEvent").iter().filter(|e| started(e)).count(),
                events("og.SoundStarted").len(),
            ],
            heard: matches!(ear["heard"], WireValue::Bool(true))
                .then(|| format!("{:?}", ear["heardAt"])),
        };
        let key = (engine, og_world_get_tick(engine));
        let contacts = read.counts[0];
        if let Some(was) = self.ticks.borrow_mut().insert(key, read) {
            *self.withdrawn.borrow_mut().entry(engine).or_default() +=
                was.counts[0].saturating_sub(contacts);
        }
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        std::fs::read(path).map_or_else(|e| Fetch::Failed(format!("{path}: {e}")), Fetch::Ready)
    }
}

/// How long a contact's sound lasts, in ticks.
const RINGS: u32 = 30;

/// Balls bouncing on the floor the seats move and on one that stands still, each contact answered by a sound,
/// an effect and a noise that an agent hears.
fn peer() -> u32 {
    og_host_begin_bundle();
    let event = |name: &str| json!({ "kind": "event", "name": name });
    let part = |name: &str| json!({ "kind": "component", "name": name });
    let hear = og_system_define_system(
        "Hear".into(),
        &wire(json!({
            "reads": [event("og.SurfaceContact"), event("og.VfxEvent"), event("og.SoundStarted"),
                part("og.PlayerInput"), part("og.Perception")],
            "writes": [part("og.Transform")],
        })),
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
    let floor = json!({ "shape": "box", "size": { "x": 90, "y": 1, "z": 5 }, "surfaceTag": 9 });
    spawn(
        "floor",
        [0.0, -0.5, -3.0],
        &[("og.Collider", floor.clone())],
    );
    spawn("still", [0.0, -0.5, 3.0], &[("og.Collider", floor)]);
    for i in 0..18 {
        let ball = json!({ "shape": "sphere", "radius": 0.3, "restitution": 0.6 });
        spawn(
            &format!("ball-{i}"),
            [i as f32 - 9.0, 2.0 + 0.55 * i as f32, [-3.0, 3.0][i % 2]],
            &[("og.RigidBody", json!({})), ("og.Collider", ball)],
        );
    }
    for seat in 0..2 {
        let input = json!({ "player": seat });
        spawn(
            &format!("seat-{seat}"),
            [0.0; 3],
            &[("og.PlayerInput", input)],
        );
    }
    let senses = json!({ "sight": 0, "hearing": 200, "occlude": false });
    let ear = [("og.AiAgent", json!({})), ("og.Perception", senses)];
    spawn("ear", [0.0, 1.0, 9.0], &ear);
    let ring = json!({ "samples": vec![0.1; 800 * RINGS as usize], "rate": 48000, "channels": 1 });
    let ring = og_audio_create_sound(engine, Some(&wire(ring))).unwrap();
    let vfx = og_load_vfx(engine, "base/fx/contact".into()).unwrap();
    let response =
        json!({ "kind": 0, "vfx": vfx, "by": "approach", "loudness": { "x": 1, "y": 1 } });
    let sound = json!({ "sounds": [ring], "maxVoices": 60, "steal": false });
    let answers = [("og.AudioEvent", sound), ("og.ContactResponse", response)];
    spawn("answers", [0.0; 3], &answers);
    let lockstep = json!({ "enabled": true, "players": 2, "mode": "rollback",
        "maxPredictionTicks": 12, "stallTimeoutMs": 0 });
    og_engine_write_resource(engine, "og.Lockstep".into(), &wire(lockstep)).unwrap();
    let room = json!({ "host": "test", "join": "one" });
    og_room_set_host(engine, &wire(room)).unwrap();
    engine
}

/// Runs two peers whose messages arrive `late` loops after they were sent,
/// until both know tick `until` for good.
fn meet(late: usize, until: u32) -> [(u32, HeadlessSink); 2] {
    let peers = [peer(), peer()];
    let mode = HeadlessMode::Capture { sample_rate: 48000 };
    let mut sinks = peers.map(|e| HeadlessSink::new(&og_audio::link(e).unwrap(), mode));
    let mut post: VecDeque<(usize, usize, Value)> = VecDeque::new();
    let names = json!([{ "peer": 0, "name": "" }, { "peer": 1, "name": "" }]);
    for turn in 0.. {
        assert!(turn < 4000, "tick {until} never became final");
        for (k, &engine) in peers.iter().enumerate() {
            while post.front().is_some_and(|m| m.0 <= turn) {
                let (_, to, event) = post.pop_front().unwrap();
                og_room_deliver(peers[to], &wire(event)).unwrap();
            }
            let tick = og_world_get_tick(engine);
            // Each moves the floor in its own time, for as long as balls bounce.
            let down = tick < 300 && tick / [11, 13][k] % 2 == 1;
            let low = if down { 0.4 } else { 0.0 };
            og_net_submit(engine, Some(&wire(json!({ "x": low })))).unwrap();
            let answer = og_engine_advance(engine, 1);
            assert!(answer.ok, "{answer:?}");
            sinks[k].pump();
            for op in og_room_take(engine) {
                let send = match op {
                    RoomHostOp::Join(_) => {
                        let joined =
                            json!({ "type": "joined", "room": "one", "peer": k, "peers": names });
                        post.push_back((turn, k, joined));
                        continue;
                    }
                    RoomHostOp::Send(send) => send,
                    _ => panic!("tick {tick}: peer {k} left the room"),
                };
                let mut event = json!({ "type": "message", "from": k, "channel": send.channel,
                    "data": send.data.to_json() });
                if let Some(bytes) = send.bytes {
                    event["bytes"] = json!(bytes.to_vec());
                }
                post.push_back((turn + late, 1 - k, event));
            }
        }
        if peers
            .iter()
            .all(|&e| og_net_final_hash(e, f64::from(until)).is_some())
        {
            break;
        }
    }
    let [a, b] = sinks;
    [(peers[0], a), (peers[1], b)]
}

#[test]
fn a_contact_a_late_input_takes_back_leaves_no_sound_effect_or_noise() {
    const END: u32 = 420;
    let game = Rc::new(Rollback::default());
    set_hooks(game.clone());
    let met = meet(4, END);
    let ticks = game.ticks.borrow();
    let last = |engine: u32| -> Vec<Read> {
        let of = ticks.range((engine, 0)..(engine, END));
        of.map(|(_, r)| r.clone()).collect()
    };
    let told =
        |engine: u32, what: usize| -> usize { last(engine).iter().map(|r| r.counts[what]).sum() };
    let hash = |engine| og_net_final_hash(engine, f64::from(END)).unwrap();
    assert_eq!(hash(met[0].0), hash(met[1].0));
    assert_eq!(last(met[0].0), last(met[1].0), "both read the same ticks");
    let taken = game.withdrawn.borrow();
    // The one ahead guesses where the other holds the floor, and guesses wrong.
    assert!(taken.values().sum::<usize>() > 5, "{taken:?}");
    for (engine, sink) in &met {
        let n = told(*engine, 0);
        assert!(n > 60, "{n} contacts");
        for w in last(*engine).windows(2) {
            assert_eq!(w[1].counts[1..], [w[0].counts[0]; 2]);
        }
        assert!(last(*engine).iter().filter(|r| r.heard.is_some()).count() > 30);
        for part in ["answered", "effects"] {
            assert_eq!(
                number(*engine, "answers", "og.ContactResponse", part),
                n as u32
            );
        }
        assert_eq!(
            number(*engine, "answers", "og.AudioEvent", "played"),
            n as u32
        );
        // What was heard for a guess is cut, and nothing else plays again.
        let cut = taken.get(engine).copied().unwrap_or(0);
        assert_eq!(sink.stats().plays, (n + cut) as u64);
        assert_eq!(sink.stats().mix.voices, 0);
        og_engine_destroy(*engine);
    }
}

#[test]
fn an_agent_hears_the_noise_of_a_contact_across_a_save() {
    const END: u32 = 120;
    let game = Rc::new(Rollback::default());
    set_hooks(game.clone());
    let run = |engine: u32, to: u32| {
        while og_world_get_tick(engine) < to {
            assert!(og_engine_advance(engine, 1).ok);
        }
    };
    let reads = |engine: u32| -> Vec<Read> {
        let ticks = game.ticks.borrow();
        let of = ticks.range((engine, 0)..(engine, END));
        of.map(|(_, r)| r.clone()).collect()
    };
    let engine = peer();
    run(engine, END);
    let whole = reads(engine);
    let first = whole.iter().position(|r| r.counts[0] > 0).unwrap();
    let noise = whole.iter().position(|r| r.heard.is_some()).unwrap();
    assert!((first..first + 3).contains(&noise), "{first}, {noise}");
    // Saved as the contact is told, answered and heard.
    for at in first as u32..first as u32 + 4 {
        let engine = peer();
        run(engine, at);
        let save = og_world_snapshot(engine, None).unwrap();
        run(engine, END);
        assert_eq!(reads(engine), whole);
        for load in [engine, peer()] {
            og_world_restore(load, save.clone(), None).unwrap();
            run(load, END);
            let again = reads(load);
            let rest = (END - at) as usize;
            assert_eq!(
                again[again.len() - rest..],
                whole[at as usize..],
                "saved at {at}"
            );
        }
    }
}

#[test]
fn a_save_loaded_over_and_over_sounds_each_time_as_the_run_it_was_made_in() {
    const RATE: u32 = 48_000;
    const TICK: usize = RATE as usize / 60 * 2;
    set_hooks(Rc::new(Game::default()));
    let engine = world();
    // Bounces that ring on into the next, saved with some of them sounding.
    let ring: Vec<f32> = (0..RATE)
        .map(|i| 0.1 * og_core::math::sin(i as f32 * 0.06))
        .collect();
    let ring = json!({ "samples": ring, "rate": RATE, "channels": 1 });
    let ring = og_audio_create_sound(engine, Some(&wire(ring))).unwrap();
    let e = og_world_find(engine, "answers".into()).unwrap() as f64;
    let event = wire(json!({ "sounds": [ring] }));
    og_world_insert(engine, e, "og.AudioEvent".into(), Some(&event)).unwrap();
    let link = og_audio::link(engine).unwrap();
    let mode = HeadlessMode::Capture { sample_rate: RATE };
    let mut sink = HeadlessSink::new(&link, mode);
    let mut play = |ticks: usize, a_pump: usize| {
        let from = sink.pcm().len();
        for tick in 1..=ticks {
            assert!(og_engine_advance(engine, 1).ok);
            if tick % a_pump == 0 {
                sink.pump();
            }
        }
        (sink.stats().mix.voices, sink.pcm()[from..].to_vec())
    };
    let (sounding, _) = play(75, 1);
    assert!(sounding > 3, "{sounding}");
    let save = og_world_snapshot(engine, None).unwrap();
    let (voices, plain) = play(24, 1);
    // From a little on, from long after, and with several ticks a frame.
    for (on, a_pump) in [(0, 1), (0, 1), (0, 4), (300, 1), (0, 1)] {
        play(on, 1);
        og_world_restore(engine, save.clone(), None).unwrap();
        let (again, loaded) = play(24, a_pump);
        assert_eq!(again, voices, "voices sounding");
        assert_eq!(loaded.len(), plain.len(), "as much is heard");
        // Past the tick that fades the old voices out and the saved ones in.
        let far = plain[TICK..].iter().zip(&loaded[TICK..]);
        let worst = far.map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(worst < 1e-3, "{worst} off the run it was saved in");
    }
    og_engine_destroy(engine);
}
