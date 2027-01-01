//! The audio command stream through the public boundary: a world with
//! `og_audio::install`, stepped tick by tick, its stream read through a sink.
//!
//! Ways it could fail: the command stream depends on something outside the
//! world (a sink, iteration over a hash map, state in the system closure),
//! is left out of `world_hash`, or does not survive snapshot/restore.

use crate::support;

use og_audio::{AudioStream, HeadlessMode, HeadlessSink, SoundBank};
use og_core::glam::Vec3;
use og_ecs::World;
use support::*;

/// Ticks a world, pumping the sink after each tick.
fn run(world: &mut World, sink: &mut HeadlessSink, ticks: u64) {
    for _ in 0..ticks {
        world.step().expect("step");
        sink.pump();
    }
}

#[derive(Debug, PartialEq)]
struct Trace {
    stream_hash: u64,
    commands: u64,
    world_hash: u64,
    received_hash: u64,
    /// (tick, stream hash) every 60 ticks.
    checkpoints: Vec<(u64, u64)>,
}

fn trace(options: SceneOptions, ticks: u64, attach: bool) -> Trace {
    let bank = SoundBank::new();
    let sounds = scene_sounds(&bank);
    let (mut world, link) = scene(&bank, sounds, options);
    let mut sink = attach.then(|| HeadlessSink::new(&link, HeadlessMode::Null));
    let mut checkpoints = Vec::new();
    for _ in 0..ticks {
        world.step().unwrap();
        if let Some(s) = &mut sink {
            s.pump();
        }
        let t = world.time().tick;
        if t % 60 == 0 {
            checkpoints.push((t, world.resource::<AudioStream>().unwrap().hash));
        }
    }
    let stream = *world.resource::<AudioStream>().unwrap();
    Trace {
        stream_hash: stream.hash,
        commands: stream.commands,
        world_hash: world.world_hash(),
        received_hash: sink.map_or(0, |s| s.stats().received_hash),
        checkpoints,
    }
}

#[test]
fn command_stream_is_deterministic_and_in_the_world_hash() {
    let a = trace(SceneOptions::default(), 600, true);
    let b = trace(SceneOptions::default(), 600, true);
    assert_eq!(a, b, "two runs of the scripted scene");
    assert!(
        a.commands > 150,
        "the scene emits a stream: {} commands",
        a.commands
    );

    // The stream does not depend on whether a sink listens.
    let silent = trace(SceneOptions::default(), 600, false);
    assert_eq!(
        (silent.stream_hash, silent.world_hash),
        (a.stream_hash, a.world_hash)
    );

    // One different command (the music's volume at tick 300) changes the
    // stream hash from that tick on, and the world hash.
    let changed = trace(
        SceneOptions {
            music_change_at: Some(300),
        },
        600,
        true,
    );
    let split = a.checkpoints.iter().position(|c| c.0 > 300).unwrap();
    assert_eq!(
        a.checkpoints[..split],
        changed.checkpoints[..split],
        "identical before tick 300"
    );
    assert_ne!(
        a.checkpoints[split], changed.checkpoints[split],
        "different after tick 300"
    );
    assert_ne!(
        a.world_hash, changed.world_hash,
        "world_hash covers the stream"
    );

    // A snapshot at tick 300 restored into a fresh world continues the same stream.
    let bank = SoundBank::new();
    let sounds = scene_sounds(&bank);
    let (mut first, _) = scene(&bank, sounds, SceneOptions::default());
    for _ in 0..300 {
        first.step().unwrap();
    }
    let snap = first.snapshot();
    let (mut second, link) = scene(&bank, sounds, SceneOptions::default());
    second.restore(&snap).unwrap();
    let mut sink = HeadlessSink::new(&link, HeadlessMode::Null);
    run(&mut second, &mut sink, 300);
    assert_eq!(second.world_hash(), a.world_hash, "restored halfway");
    assert_eq!(
        second.resource::<AudioStream>().unwrap().hash,
        a.stream_hash
    );

    let report = serde_like(&[
        ("ticks", "600".into()),
        ("commands", a.commands.to_string()),
        ("stream_hash", format!("\"{:016x}\"", a.stream_hash)),
        ("world_hash", format!("\"{:016x}\"", a.world_hash)),
        ("received_hash", format!("\"{:016x}\"", a.received_hash)),
        (
            "second_run_world_hash",
            format!("\"{:016x}\"", b.world_hash),
        ),
        (
            "no_sink_world_hash",
            format!("\"{:016x}\"", silent.world_hash),
        ),
        (
            "restored_at_300_world_hash",
            format!("\"{:016x}\"", second.world_hash()),
        ),
        (
            "music_volume_changed_at_300_world_hash",
            format!("\"{:016x}\"", changed.world_hash),
        ),
        (
            "stream_hash_every_60_ticks",
            format!(
                "[{}]",
                a.checkpoints
                    .iter()
                    .map(|(t, h)| format!("[{t}, \"{h:016x}\"]"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
    ]);
    std::fs::write(evidence_dir().join("audio-determinism.json"), report).unwrap();
}

/// A flat JSON object from pre-rendered values.
fn serde_like(fields: &[(&str, String)]) -> String {
    let body: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("  \"{k}\": {v}"))
        .collect();
    format!("{{\n{}\n}}\n", body.join(",\n"))
}

#[test]
fn source_start_order_does_not_depend_on_its_start_path() {
    use og_audio::{AudioEvent, AudioPlayback, AudioSource, SoundStarted};
    use og_core::List;

    let bank = SoundBank::new();
    let music = insert(&bank, "music", 1, &[0; 4800]);
    let sfx = insert(&bank, "sfx", 1, &[0; 4800]);
    for reuse_earlier_slot in [false, true] {
        for mode in ["insert", "retrigger", "reinsert", "replace"] {
            let (mut world, _) = world_with(&bank, |_| {});
            let hole = world.spawn(()).unwrap();
            let source = world.spawn(()).unwrap();
            let event = world.spawn((AudioEvent::default(),)).unwrap();
            if mode != "insert" {
                world
                    .insert(
                        source,
                        AudioSource::new(if mode == "replace" { sfx } else { music }),
                    )
                    .unwrap();
                world.step().unwrap();
            }
            if reuse_earlier_slot {
                world.despawn(hole).unwrap();
            }
            // Reverse the author writes too: neither they nor the source's
            // archetype decide where its start lands among AudioEvent voices.
            let trigger = AudioEvent {
                sounds: List::from_slice(&[sfx]).unwrap(),
                trigger: true,
                ..AudioEvent::default()
            };
            if mode == "retrigger" {
                world.insert(event, trigger).unwrap();
            }
            if mode == "reinsert" {
                world.remove::<AudioSource>(source).unwrap();
            }
            world
                .insert(
                    source,
                    AudioSource {
                        retrigger: matches!(mode, "retrigger" | "reinsert"),
                        ..AudioSource::new(music)
                    },
                )
                .unwrap();
            if mode != "retrigger" {
                world.insert(event, trigger).unwrap();
            }
            world.step().unwrap();
            let started = world.pending_events::<SoundStarted>().unwrap();
            let expected = if reuse_earlier_slot {
                vec![sfx, music]
            } else {
                vec![music, sfx]
            };
            assert_eq!(
                started.iter().map(|s| s.sound).collect::<Vec<_>>(),
                expected,
                "{mode}, reused lower slot: {reuse_earlier_slot}"
            );
            let playback = world.get::<AudioPlayback>(source).unwrap();
            assert_eq!(playback.cursor, 800.0, "{mode}: starts from the top once");
            assert_eq!(started.len(), 2);
            assert_ne!(started[0].voice, started[1].voice);
        }
    }
}

/// A scatter's grains: its rate's count, a burst thinning out, never more
/// at once than its budget, no entity, and the same grains on a second run.
#[test]
fn a_sound_scatter_emits_its_grains_within_its_budget() {
    use og_audio::{Op, SoundScatter, Transform};
    use og_core::List;

    // What each of 60 ticks started, then the scatter and the stream's hash.
    let scatter = |budget: u32| {
        let bank = SoundBank::new();
        let short = insert(&bank, "short", 1, &[0; 4800]);
        let long = insert(&bank, "long", 1, &[0; 9600]);
        let (mut world, link) = world_with(&bank, |_| {});
        // A sink is listening: the link queues each tick's commands.
        link.attach();
        let rate = SoundScatter {
            sounds: List::from_slice(&[short, long]).unwrap(),
            playing: true,
            rate: 30.0,
            extent: Vec3::splat(2.0),
            volume_jitter: 3.0,
            pitch_jitter: 2.0,
            offset_jitter: 0.3,
            max_voices: budget,
            ..SoundScatter::default()
        };
        let e = world
            .spawn((
                Transform {
                    position: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
                rate,
            ))
            .unwrap();
        let entities = world.entity_count();
        let mut plays = Vec::new();
        for tick in 0..60 {
            if tick == 30 {
                let now = world.get::<SoundScatter>(e).unwrap();
                world
                    .insert(
                        e,
                        SoundScatter {
                            playing: false,
                            burst: 20,
                            burst_time: 0.5,
                            ..now
                        },
                    )
                    .unwrap();
            }
            world.step().unwrap();
            plays.push(
                link.drain()
                    .iter()
                    .flat_map(|p| &p.commands)
                    .filter(|c| c.op == Op::Play)
                    .count(),
            );
        }
        assert_eq!(world.entity_count(), entities, "a grain is no entity");
        let sc = world.get::<SoundScatter>(e).unwrap();
        let hash = world.resource::<AudioStream>().unwrap().hash;
        (plays, sc.emitted, sc.dropped, hash)
    };

    let (plays, emitted, dropped, hash) = scatter(32);
    // 30 grains a second at 60 ticks a second: one every other tick.
    assert_eq!(plays[..30].iter().sum::<usize>(), 15);
    assert!(plays[..30].iter().all(|&n| n <= 1), "{plays:?}");
    // The burst: every grain within its time, densest first.
    assert_eq!(plays[30..].iter().sum::<usize>(), 20, "{plays:?}");
    assert!(plays[30] > 1 && plays[30] >= plays[40], "{plays:?}");
    assert_eq!((emitted, dropped), (35, 0));
    assert_eq!(scatter(32).3, hash, "the same grains on a second run");

    // The shortest grain lasts 3 ticks (0.1 s, 30% in, 2 semitones up):
    // a budget of 2 lets no 3 ticks start more than 2.
    let (plays, emitted, dropped, _) = scatter(2);
    assert!(
        dropped > 0 && emitted + dropped == 35,
        "{emitted} {dropped}"
    );
    assert_eq!(plays.iter().sum::<usize>(), emitted as usize);
    assert!(
        plays.windows(3).all(|w| w.iter().sum::<usize>() <= 2),
        "{plays:?}"
    );
}

/// Muting the score for a menu and fading a battle stem out and back in
/// must leave both on the same sample as if they had played throughout.
#[test]
fn stems_keep_the_bar_through_a_mix_change_and_repeated_loads() {
    use og_audio::{AudioSnapshot, AudioSource, Bus, Music, Transform};
    let bank = SoundBank::new();
    let bed = insert(&bank, "bed", 1, &synth(48_000, 1, sine(173.0, 0.15)));
    let battle = insert(&bank, "battle", 1, &synth(48_000, 1, sine(311.0, 0.15)));
    let (mut world, link) = world_with(&bank, |_| {});
    let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
    // A downbeat inside a tick, not on its boundary.
    let clock = world
        .spawn((Music {
            start: 0.125,
            ..Music::default()
        },))
        .unwrap();
    run(&mut world, &mut sink, 1);
    let start_at = world.get::<Music>(clock).unwrap().next_bar;
    assert_eq!(start_at, 0.125);
    let stem = |sound, volume| AudioSource {
        bus: Bus::Music as u32,
        looping: true,
        start_at,
        volume,
        fade: 0.05,
        ..AudioSource::new(sound)
    };
    world.spawn((Transform::default(), stem(bed, 1.0))).unwrap();
    let layer = world
        .spawn((Transform::default(), stem(battle, 1.0)))
        .unwrap();
    let mut menu = AudioSnapshot {
        fade: 0.1,
        ..AudioSnapshot::default()
    };
    menu.volume.push(1.0).unwrap();
    menu.volume.push(0.0).unwrap();
    let snapshot = world.spawn((menu,)).unwrap();
    run(&mut world, &mut sink, 76);
    let save = world.snapshot();
    let from = sink.pcm().len();
    run(&mut world, &mut sink, 60);
    let reference = sink.pcm()[from..].to_vec();
    assert!(rms(&reference) > 0.05);
    world.insert(layer, stem(battle, 0.0)).unwrap();
    menu.active = true;
    world.insert(snapshot, menu).unwrap();
    run(&mut world, &mut sink, 30);
    assert!(rms(&sink.pcm()[sink.pcm().len() - 1600..]) < 1e-5);
    menu = world.get::<AudioSnapshot>(snapshot).unwrap();
    menu.active = false;
    world.insert(snapshot, menu).unwrap();
    world.insert(layer, stem(battle, 1.0)).unwrap();
    run(&mut world, &mut sink, 30);
    for pass in 0..3 {
        if pass > 0 {
            world.restore(&save).unwrap();
        }
        let at = sink.pcm().len();
        run(&mut world, &mut sink, 60);
        // Leave the restore crossfade and limiter lookahead out of the phase check.
        let heard = &sink.pcm()[at..];
        assert_eq!(heard.len(), reference.len());
        let error = heard[3200..]
            .iter()
            .zip(&reference[3200..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(error < 1e-4, "pass {pass}: peak error {error}");
        run(&mut world, &mut sink, 17);
    }
}

/// A loading screen holds the world's clock: music plays on in real time, a
/// game sound stops where it is and is heard from there once the clock runs.
#[test]
fn music_plays_on_while_the_clock_stands() {
    use og_audio::{AudioSource, Bus, Clock, Mixer, Transform};
    let loud = |pcm: &[f32]| pcm.iter().any(|v| v.abs() > 1e-3);
    for bus in [Bus::Music, Bus::Sfx] {
        let bank = SoundBank::new();
        // Half a second, held for two.
        let sound = insert(
            &bank,
            "s",
            1,
            &synth(RATE as usize / 2, 1, sine(300.0, 0.5)),
        );
        let (mut world, link) = world_with(&bank, |_| {});
        let source = AudioSource {
            bus: bus as u32,
            looping: bus == Bus::Music,
            ..AudioSource::new(sound)
        };
        world.spawn((Transform::default(), source)).unwrap();
        link.attach();
        let mut mixer = Mixer::for_link(&link, RATE, Clock::Driven);
        let mut play = |mixer: &mut Mixer, ticks: u32| {
            for _ in 0..ticks {
                world.step().unwrap();
            }
            mixer.pump(&link);
            let mut out = Vec::new();
            mixer.render_until_tick(link.next_tick(), usize::MAX, &mut out);
            out
        };
        assert!(loud(&play(&mut mixer, 10)));
        link.hold(true);
        let mut held = Vec::new();
        mixer.render_held(link.next_tick(), 2 * RATE as usize, &mut held);
        let after_the_fade = &held[RATE as usize / 10 * 2..];
        assert_eq!(loud(after_the_fade), bus == Bus::Music, "{bus:?}");
        link.hold(false);
        let out = play(&mut mixer, 6);
        // As much as six ticks are: the wait is not made up for.
        assert_eq!(out.len() / 2, RATE as usize / 10);
        assert!(loud(&out[out.len() / 2..]), "{bus:?} did not go on");
    }
}

/// After a load a sound is heard as soon as before it, wherever the save
/// lies: on a mixer the ticks drive that had taken nothing yet, however long
/// it was left, and on one a device pulls.
#[test]
fn a_sound_is_heard_at_once_after_a_load() {
    use og_audio::{AudioSource, Clock, Mixer, Transform};
    // The frames of silence before the first sound in a mixer's output.
    let quiet = |pcm: &[f32]| pcm.iter().position(|v| v.abs() > 1e-3).unwrap_or(pcm.len()) / 2;
    let scene = || {
        let bank = SoundBank::new();
        let hum = insert(&bank, "hum", 1, &synth(RATE as usize, 1, sine(300.0, 0.5)));
        let (world, link) = world_with(&bank, |_| {});
        (world, link, hum)
    };
    let play = |world: &mut World, hum: u64| {
        let source = AudioSource {
            looping: true,
            ..AudioSource::new(hum)
        };
        world.spawn((Transform::default(), source)).unwrap();
    };

    for ticks in [1u64, 1500] {
        let (mut world, link, hum) = scene();
        play(&mut world, hum);
        let save = world.snapshot();
        link.attach();
        let mut mixer = Mixer::for_link(&link, RATE, Clock::Driven);
        for _ in 0..300 {
            world.step().unwrap();
        }
        world.restore(&save).unwrap();
        for _ in 0..ticks {
            world.step().unwrap();
        }
        mixer.pump(&link);
        let mut out = Vec::new();
        mixer.render_until_tick(link.next_tick(), 4800, &mut out);
        let waited = quiet(&out);
        assert!(waited < 400, "{ticks} ticks: {waited} frames of silence");
    }

    let latency = 1600;
    // From tick 100: to a save long before, just before, just after.
    for to in [120u64, 97, 10] {
        let save = {
            let (mut world, _, _) = scene();
            for _ in 0..to {
                world.step().unwrap();
            }
            world.snapshot()
        };
        let (mut world, link, hum) = scene();
        link.attach();
        let mut mixer = Mixer::for_link(
            &link,
            RATE,
            Clock::Free {
                latency_frames: latency,
            },
        );
        let mut out = vec![0.0; 1600];
        for _ in 0..100 {
            world.step().unwrap();
            mixer.pump(&link);
            mixer.render(&mut out);
        }
        world.restore(&save).unwrap();
        play(&mut world, hum);
        let mut heard = Vec::new();
        for _ in 0..60 {
            world.step().unwrap();
            mixer.pump(&link);
            mixer.render(&mut out);
            heard.extend_from_slice(&out);
        }
        let waited = quiet(&heard);
        assert!(
            (1600..2400).contains(&waited),
            "to tick {to}: heard {waited} frames after"
        );
    }
}

/// A late input that changes nothing heard: the ticks a rollback runs again
/// start the same sounds, and what sounds is, sample for sample, what a world
/// without the rollback plays.
#[test]
fn a_rollback_leaves_alone_a_sound_begun_in_the_ticks_it_runs_again() {
    use og_audio::{AudioSource, Transform};
    let bank = SoundBank::new();
    let note = insert(&bank, "note", 1, &synth(48_000, 1, sine(300.0, 0.2)));
    let hear = |rollback: bool| {
        let (mut world, link) = world_with(&bank, |_| {});
        let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
        let play = |world: &mut World| {
            let source = AudioSource::new(note);
            world.spawn((Transform::default(), source)).unwrap();
        };
        run(&mut world, &mut sink, 30);
        let save = world.snapshot();
        for again in [false, true] {
            if again {
                if !rollback {
                    break;
                }
                world.restore(&save).unwrap();
                link.rewound(30, 42, 6);
            }
            // One begins after the tick the world goes back to, one later.
            for _ in 0..2 {
                for _ in 0..4 {
                    world.step().unwrap();
                }
                play(&mut world);
            }
            for _ in 0..4 {
                world.step().unwrap();
            }
            sink.pump();
        }
        run(&mut world, &mut sink, 80);
        (sink.pcm().to_vec(), sink.stats().plays)
    };
    let ((whole, plays), (again, replayed)) = (hear(false), hear(true));
    assert!(rms(&whole) > 0.05);
    assert_eq!((plays, replayed), (2, 2));
    let apart = (whole.iter().zip(&again)).position(|(a, b)| (a - b).abs() > 1e-6);
    assert_eq!(apart.map(|i| i / 2), None, "the first frame that differs");
    assert_eq!(whole.len(), again.len());
}

/// An input that comes 15 ticks late starts sounds that far back. Once the
/// rollback has run the ticks again, a loop and a long line play from where
/// they are by then, a short blow is left out, and a loop that only the
/// mistaken run had stopped plays on.
#[test]
fn a_rollback_joins_what_still_plays() {
    use og_audio::{AudioSource, Transform};
    const LATE: u64 = 15;
    let bank = SoundBank::new();
    let note = |hz: f64, seconds: f64| {
        let frames = (seconds * f64::from(RATE)) as usize;
        insert(&bank, "note", 1, &synth(frames, 1, sine(hz, 0.2)))
    };
    // Whole periods, so that a loop's seam is silent.
    let (bed, loop_, line, blow) = (
        note(300.0, 1.0),
        note(500.0, 1.0),
        note(700.0, 5.0),
        note(900.0, 0.4),
    );
    // Half a second of what is heard from 0.1 s after the late input, which
    // the sink has first run without (`late`) or never missed.
    let hear = |late: bool| {
        let (mut world, link) = world_with(&bank, |_| {});
        let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
        let looped = |sound| AudioSource {
            looping: true,
            ..AudioSource::new(sound)
        };
        let source = world.spawn((Transform::default(), looped(bed))).unwrap();
        run(&mut world, &mut sink, 30);
        if late {
            let save = world.snapshot();
            let stopped = AudioSource {
                playing: false,
                ..looped(bed)
            };
            world.insert(source, stopped).unwrap();
            run(&mut world, &mut sink, LATE);
            world.restore(&save).unwrap();
            link.rewound(30, 30 + LATE, 6);
        }
        for s in [
            looped(loop_),
            AudioSource::new(line),
            AudioSource::new(blow),
        ] {
            world.spawn((Transform::default(), s)).unwrap();
        }
        for _ in 0..LATE {
            world.step().unwrap();
        }
        run(&mut world, &mut sink, 36);
        let left: Vec<f32> = sink.pcm().iter().step_by(2).copied().collect();
        let from = (30 + LATE as usize + 6) * 800;
        left[from..from + 24_000].to_vec()
    };
    let (on_time, late) = (hear(false), hear(true));
    let level = tone(&on_time, 300.0);
    assert!(level > 0.05, "{level}");
    for (hz, name) in [(300.0, "the bed"), (500.0, "the loop"), (700.0, "the line")] {
        let got = tone(&late, hz);
        assert!(
            (got - level).abs() < 0.02 * level,
            "{name}: {got} of {level}"
        );
    }
    // The blow rings on for its last 0.05 s in the run that had it in time.
    assert!(tone(&on_time[..2400], 900.0) > 0.5 * level);
    assert!(tone(&late[..2400], 900.0) < 0.05 * level);
    // In step: where the blow is over, the same samples.
    let (a, b) = (&on_time[4800..], &late[4800..]);
    let off: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    assert!(rms(&off) < 1e-3 * rms(a), "{} of {}", rms(&off), rms(a));
}

/// A live synth's patch of one layer.
fn one_layer(
    source: og_audio::live_synth::Source,
    knobs: &[(usize, f32)],
) -> og_audio::live_synth::LiveSynth {
    use og_audio::live_synth::{Layer, LiveSynth};
    let mut layer = Layer {
        source,
        ..Layer::default()
    };
    for &(i, v) in knobs {
        layer.knobs[i] = v;
    }
    LiveSynth {
        layers: vec![layer],
        glide: 0.01,
    }
}

/// The left channel of a second of `patch`, `turned` (layer, knob, value)
/// half way.
fn hear_synth(patch: og_audio::live_synth::LiveSynth, turned: (usize, usize, f32)) -> Vec<f32> {
    use og_audio::{AudioSource, Transform};
    let bank = SoundBank::new();
    let synth = bank.insert_synth("synth", patch);
    let (mut world, link) = world_with(&bank, |_| {});
    let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
    world
        .spawn((Transform::default(), AudioSource::new(synth)))
        .unwrap();
    for tick in 0..60 {
        if tick == 30 {
            link.turn_synth(synth, turned, None).unwrap();
        }
        world.step().unwrap();
        sink.pump();
    }
    let left: Vec<f32> = sink.pcm().iter().step_by(2).copied().collect();
    assert!(left.len() >= RATE as usize * 9 / 10, "{}", left.len());
    left
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// The amplitude of the sine at `hz` in `x`.
fn tone(x: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, &v) in x.iter().enumerate() {
        let (s, c) = og_core::math::double::sin_cos(
            std::f64::consts::TAU * f64::from(hz) * i as f64 / f64::from(RATE),
        );
        re += f64::from(v) * c;
        im += f64::from(v) * s;
    }
    (2.0 * (re * re + im * im).sqrt() / x.len() as f64) as f32
}

/// The two halves of a second whose knob turned between them, clear of the
/// turn: 0.3 s each.
fn halves(pcm: &[f32]) -> (&[f32], &[f32]) {
    let at = |s: f32| (s * RATE as f32) as usize;
    (&pcm[at(0.1)..at(0.4)], &pcm[at(0.65)..at(0.95)])
}

/// A live synth through an og.AudioSource, with no samples: its pitch is its
/// frequency knob, a turned knob is heard in its layer alone, its filter
/// shapes its noise, its harmonics are where and as loud as given, and it
/// does not end.
#[test]
fn a_live_synth_plays_its_knobs() {
    use og_audio::live_synth::{Source, knob};

    let mut two = one_layer(Source::Sine, &[(knob::FREQUENCY, 440.0)]);
    two.layers
        .extend(one_layer(Source::Sine, &[(knob::FREQUENCY, 1000.0)]).layers);
    let pcm = hear_synth(two, (1, knob::FREQUENCY, 1500.0));
    let (before, after) = halves(&pcm);
    let full = tone(before, 440.0);
    assert!(full > 0.1, "{full}");
    for (x, hz, want) in [
        (before, 1000.0, full),
        (before, 1500.0, 0.0),
        (after, 440.0, full),
        (after, 1000.0, 0.0),
        (after, 1500.0, full),
    ] {
        let got = tone(x, hz);
        assert!((got - want).abs() < 0.05 * full, "{hz}: {got} not {want}");
    }

    let hiss = one_layer(Source::Noise, &[(knob::CUTOFF, 300.0)]);
    let pcm = hear_synth(hiss, (0, knob::CUTOFF, 8000.0));
    // How bright noise is: its mean step against its mean level.
    let bright = |x: &[f32]| {
        let step: f32 = x.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        step / x.iter().map(|v| v.abs()).sum::<f32>()
    };
    let (dull, open) = halves(&pcm);
    assert!(
        bright(open) > 4.0 * bright(dull),
        "{} {}",
        bright(dull),
        bright(open)
    );
    assert!(rms(dull) > 0.005 && rms(open) > rms(dull));

    let mut orders = one_layer(Source::Harmonics, &[(knob::FREQUENCY, 100.0)]);
    orders.layers[0].harmonics[..5].copy_from_slice(&[0.0, 0.5, 0.0, 1.0, 0.25]);
    let pcm = hear_synth(orders, (0, knob::TILT, 1.0));
    let (given, tilted) = halves(&pcm);
    let fourth = tone(given, 400.0);
    for (n, level) in [(1.0, 0.0), (2.0, 0.5), (3.0, 0.0), (5.0, 0.25)] {
        let got = tone(given, 100.0 * n) / fourth;
        assert!((got - level).abs() < 0.01, "harmonic {n}: {got}");
        let got = tone(tilted, 100.0 * n) / tone(tilted, 400.0);
        assert!(
            (got - level * 4.0 / n).abs() < 0.02,
            "tilted harmonic {n}: {got}"
        );
    }
}

/// Bubbles come as often as their rate asks: the energy of many separate
/// ones grows with their number.
#[test]
fn a_live_synths_bubbles_come_at_their_rate() {
    use og_audio::live_synth::{Source, knob};
    let patch = one_layer(
        Source::Bubbles,
        &[(knob::FREQUENCY, 1500.0), (knob::RATE, 40.0)],
    );
    let pcm = hear_synth(patch, (0, knob::RATE, 400.0));
    let (few, many) = halves(&pcm);
    let louder = rms(many) / rms(few);
    let more = louder * louder;
    assert!((4.0..25.0).contains(&more), "{more} times the energy");
    let none = one_layer(Source::Bubbles, &[(knob::RATE, 0.0)]);
    let pcm = hear_synth(none, (0, knob::RATE, 100.0));
    let (silence, some) = halves(&pcm);
    assert_eq!(rms(silence), 0.0);
    assert!(rms(some) > 0.0);
}

/// A save holds where the knobs stand, a glide under way with them: loaded,
/// into the world that went on or into a new one, the sound goes on as if it
/// had never stopped, the same noise, bubbles and gusts at the same moments,
/// and nothing turned again.
#[test]
fn a_live_synth_goes_on_after_a_load() {
    use og_audio::live_synth::{LfoShape, LiveSynth, Source, knob};
    use og_audio::{AudioSource, Transform};

    let mut wind = one_layer(
        Source::Noise,
        &[
            (knob::CUTOFF, 300.0),
            (knob::LFO_RATE, 3.0),
            (knob::LFO_CUTOFF, 1.0),
            (knob::LFO_GAIN, 0.8),
        ],
    );
    wind.layers[0].lfo_shape = LfoShape::Random;
    let brook = one_layer(
        Source::Bubbles,
        &[(knob::FREQUENCY, 900.0), (knob::RATE, 5.0)],
    );
    let patch = LiveSynth {
        layers: [wind.layers, brook.layers].concat(),
        glide: 1.0,
    };
    let bank = SoundBank::new();
    let synth = bank.insert_synth("synth", patch);
    let play = |world: &mut World, link: &og_audio::AudioLink, ticks: u64| {
        let mut sink = HeadlessSink::new(link, HeadlessMode::Capture { sample_rate: RATE });
        run(world, &mut sink, ticks);
        let left: Vec<f32> = sink.pcm().iter().step_by(2).copied().collect();
        assert_eq!(left.len(), ticks as usize * 800);
        left
    };

    let (mut world, link) = world_with(&bank, |_| {});
    world
        .spawn((Transform::default(), AudioSource::new(synth)))
        .unwrap();
    world.step().unwrap();
    for turned in [(0, knob::CUTOFF, 4000.0), (1, knob::RATE, 300.0)] {
        link.turn_synth(synth, turned, None).unwrap();
    }
    for _ in 0..30 {
        world.step().unwrap();
    }
    let save = world.snapshot();
    let went_on = play(&mut world, &link, 60);
    let end = world.world_hash();

    world.restore(&save).unwrap();
    let same_world = play(&mut world, &link, 60);
    assert_eq!(world.world_hash(), end);
    let (mut fresh, fresh_link) = world_with(&bank, |_| {});
    fresh.restore(&save).unwrap();
    let new_world = play(&mut fresh, &fresh_link, 60);
    assert_eq!(fresh.world_hash(), end);
    for loaded in [&same_world, &new_world] {
        // Each is a sink attached at the same moment: the same samples.
        assert_eq!(&went_on, loaded);
    }

    // And against a sink that heard it from the start: the same but for the
    // filter's first moments and the fade in.
    let (mut whole, whole_link) = world_with(&bank, |_| {});
    whole
        .spawn((Transform::default(), AudioSource::new(synth)))
        .unwrap();
    let mut sink_of_whole =
        HeadlessSink::new(&whole_link, HeadlessMode::Capture { sample_rate: RATE });
    run(&mut whole, &mut sink_of_whole, 1);
    for turned in [(0, knob::CUTOFF, 4000.0), (1, knob::RATE, 300.0)] {
        whole_link.turn_synth(synth, turned, None).unwrap();
    }
    run(&mut whole, &mut sink_of_whole, 90);
    assert_eq!(whole.world_hash(), end);
    // A room's rollback runs ticks again that were heard: no knob goes back.
    world.restore(&save).unwrap();
    let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
    run(&mut world, &mut sink, 25);
    let before = world.snapshot();
    run(&mut world, &mut sink, 5);
    world.restore(&before).unwrap();
    link.rewound(world.time().tick, world.time().tick + 5, 6);
    for _ in 0..5 {
        world.step().unwrap();
    }
    run(&mut world, &mut sink, 30);
    let rolled: Vec<f32> = sink.pcm().iter().step_by(2).copied().collect();
    assert_eq!(rolled, went_on);

    let whole: Vec<f32> = sink_of_whole.pcm().iter().step_by(2).copied().collect();
    let (whole, loaded) = (&whole[31 * 800 + 2400..], &new_world[2400..]);
    let off: Vec<f32> = whole.iter().zip(loaded).map(|(a, b)| a - b).collect();
    assert!(
        rms(&off) < 0.01 * rms(whole),
        "{} of {}",
        rms(&off),
        rms(whole)
    );
}

/// A save made while a sound of this handle had fewer layers, or more: loaded,
/// the synth is as it is made now, and every layer it has turns and sounds.
#[test]
fn a_live_synth_made_with_other_layers_since_the_save_is_as_made_now() {
    use og_audio::live_synth::{LiveSynth, Source, knob};
    use og_audio::{AudioSource, Transform};
    // The synth of `n` layers, each a tone an octave above the last; a world
    // that plays it.
    let world_of = |n: usize| {
        let mut patch = LiveSynth {
            layers: Vec::new(),
            glide: 0.0,
        };
        for i in 0..n {
            let hz = 300.0 * (1 << i) as f32;
            patch
                .layers
                .extend(one_layer(Source::Sine, &[(knob::FREQUENCY, hz)]).layers);
        }
        let bank = SoundBank::new();
        let synth = bank.insert_synth("synth", patch);
        let (mut world, link) = world_with(&bank, |_| {});
        world
            .spawn((Transform::default(), AudioSource::new(synth)))
            .unwrap();
        (world, link, synth)
    };
    for (saved, made) in [(1, 3), (3, 1)] {
        let (mut old, link, synth) = world_of(saved);
        link.turn_synth(synth, (0, knob::VOLUME, 0.5), None)
            .unwrap();
        old.step().unwrap();
        let save = old.snapshot();
        for turn_first in [true, false] {
            let (mut world, link, synth) = world_of(made);
            world.restore(&save).unwrap();
            let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
            let turned = (made - 1, knob::FREQUENCY, 5000.0);
            if !turn_first {
                run(&mut world, &mut sink, 1);
            }
            link.turn_synth(synth, turned, None).unwrap();
            run(&mut world, &mut sink, 30);
            let left: Vec<f32> = sink.pcm().iter().step_by(2).copied().collect();
            let heard = &left[4800..];
            assert!(tone(heard, 5000.0) > 0.1, "{saved} to {made}");
            for i in 0..made - 1 {
                let hz = 300.0 * (1 << i) as f32;
                assert!(tone(heard, hz) > 0.1, "{saved} to {made}: {hz}");
            }
        }
    }
}

/// Live synths with more layers between them than sound at once: the source
/// that stands lowest is culled and says so, or goes virtual and is heard
/// once there is room.
#[test]
fn live_synths_past_the_most_layers_are_culled_by_priority() {
    use og_audio::live_synth::{LiveSynth, MAX_LAYERS, MAX_SOUNDING_LAYERS, Source, knob};
    use og_audio::{AudioPlayback, AudioSource, SoundEnded, Transform, end_reason};
    use std::sync::{Arc, Mutex};
    let bank = SoundBank::new();
    let quiet = one_layer(Source::Sine, &[(knob::VOLUME, 0.0)]).layers[0];
    let full = bank.insert_synth(
        "full",
        LiveSynth {
            layers: vec![quiet; MAX_LAYERS],
            glide: 0.0,
        },
    );
    let tone_of = |hz: f32| {
        let layers = [
            one_layer(Source::Sine, &[(knob::FREQUENCY, hz)]).layers,
            vec![quiet; MAX_LAYERS - 1],
        ];
        LiveSynth {
            layers: layers.concat(),
            glide: 0.0,
        }
    };
    let (low, asleep) = (
        bank.insert_synth("low", tone_of(500.0)),
        bank.insert_synth("asleep", tone_of(700.0)),
    );
    let ended = Arc::new(Mutex::new(Vec::new()));
    let seen = ended.clone();
    let (mut world, link) = world_with(&bank, |world| {
        let reads = og_ecs::SystemDesc::new("ended").read::<SoundEnded>();
        world
            .add_system(reads, move |ctx| {
                for e in ctx.events::<SoundEnded>()? {
                    seen.lock().unwrap().push((e.sound, e.reason));
                }
                Ok(())
            })
            .unwrap();
    });
    let mut sink = HeadlessSink::new(&link, HeadlessMode::Capture { sample_rate: RATE });
    let source = |sound, priority| AudioSource {
        priority,
        ..AudioSource::new(sound)
    };
    let many: Vec<_> = (0..MAX_SOUNDING_LAYERS / MAX_LAYERS)
        .map(|_| {
            world
                .spawn((Transform::default(), source(full, 200)))
                .unwrap()
        })
        .collect();
    let virtualised = AudioSource {
        virtualize: true,
        ..source(asleep, 100)
    };
    let sleeper = world.spawn((Transform::default(), virtualised)).unwrap();
    world
        .spawn((Transform::default(), source(low, 50)))
        .unwrap();
    run(&mut world, &mut sink, 30);
    assert_eq!(*ended.lock().unwrap(), [(low, end_reason::CULLED)]);
    assert!(world.get::<AudioPlayback>(sleeper).unwrap().is_virtual);
    world.despawn(many[0]).unwrap();
    run(&mut world, &mut sink, 30);
    assert!(!world.get::<AudioPlayback>(sleeper).unwrap().is_virtual);
    let left: Vec<f32> = sink.pcm().iter().step_by(2).copied().collect();
    let (before, after) = left.split_at(30 * 800);
    assert_eq!(rms(before), 0.0);
    assert!(tone(&after[2400..], 700.0) > 0.1 && tone(after, 500.0) < 0.01);
}

#[test]
fn chunked_opus_stream_encoder_matches_whole_decode() {
    use og_audio::opus;
    let channels = 2usize;
    let total_frames = 80_000usize; // 4 Opus blocks (23,040 frames each) -> 2 chunks of 2 blocks
    let pcm: Vec<i16> = (0..total_frames * channels)
        .map(|i| {
            let f = (i / channels) as f64;
            let c = (i % channels) as f64;
            let t = f / f64::from(opus::RATE);
            (10_000.0 * og_core::math::double::sin(std::f64::consts::TAU * (330.0 + 110.0 * c) * t))
                as i16
        })
        .collect();

    let whole_bytes = opus::encode(&pcm, channels, 96_000, 48_000).unwrap();
    let mut enc = opus::StreamEncoder::new(channels, 96_000).unwrap();
    for piece in pcm.chunks(1700 * channels) {
        enc.push(piece).unwrap();
    }
    let (blocks, encoded_frames) = enc.finish().unwrap();
    assert_eq!(encoded_frames, total_frames as u64);
    let chunks = opus::split_blocks(&blocks, channels, encoded_frames, 48_000, 96_000, 2).unwrap();
    assert_eq!(chunks.len(), 2);

    let render = |chunked: bool| -> Vec<f32> {
        let bank = SoundBank::new();
        let h = if chunked {
            let id = bank
                .insert_chunked_opus("chunked", &chunks[0], 2, chunks.len() as u32)
                .unwrap();
            assert!(bank.put_chunk(id, 1, &chunks[1]).unwrap());
            id
        } else {
            bank.insert_opus("whole", &whole_bytes).unwrap()
        };
        let mut world = World::new(&og_ecs::WorldDesc::default()).unwrap();
        let link = og_audio::install(
            &mut world,
            &og_audio::AudioDesc {
                bank: Some(bank),
                ..Default::default()
            },
        )
        .unwrap();
        world.spawn((og_audio::AudioSource::new(h),)).unwrap();
        let mut sink = HeadlessSink::new(
            &link,
            HeadlessMode::Capture {
                sample_rate: 48_000,
            },
        );
        for _ in 0..100 {
            world.step().unwrap();
            sink.pump();
        }
        sink.pcm().to_vec()
    };
    let whole_pcm = render(false);
    let chunked_pcm = render(true);
    assert_eq!(whole_pcm.len(), 100 * 800 * 2);
    assert!(
        whole_pcm.iter().any(|&s| s.abs() > 0.05),
        "non-silent output"
    );
    assert_eq!(whole_pcm, chunked_pcm);
}

#[test]
fn chunked_opus_decode_ahead_achieves_100_percent_hit_rate() {
    use og_audio::opus;
    let channels = 2usize;
    let total_frames = 80_000usize; // 4 Opus blocks (23,040 frames each) -> 2 chunks of 2 blocks
    let pcm: Vec<i16> = (0..total_frames * channels)
        .map(|i| {
            let f = (i / channels) as f64;
            let t = f / f64::from(opus::RATE);
            (8_000.0 * og_core::math::double::sin(std::f64::consts::TAU * 440.0 * t)) as i16
        })
        .collect();

    let mut enc = opus::StreamEncoder::new(channels, 96_000).unwrap();
    enc.push(&pcm).unwrap();
    let (blocks, encoded_frames) = enc.finish().unwrap();
    let chunks = opus::split_blocks(&blocks, channels, encoded_frames, 48_000, 96_000, 2).unwrap();

    let bank = SoundBank::new();
    let h = bank
        .insert_chunked_opus("chunked_ahead", &chunks[0], 2, chunks.len() as u32)
        .unwrap();
    assert!(bank.put_chunk(h, 1, &chunks[1]).unwrap());

    let mut world = World::new(&og_ecs::WorldDesc::default()).unwrap();
    let link = og_audio::install(
        &mut world,
        &og_audio::AudioDesc {
            bank: Some(bank.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    world.spawn((og_audio::AudioSource::new(h),)).unwrap();
    let mut sink = HeadlessSink::new(
        &link,
        HeadlessMode::Capture {
            sample_rate: 48_000,
        },
    );

    let mut decoded_packets = 0usize;
    for _ in 0..100 {
        world.step().unwrap();
        // Drive Web-style cooperative Opus pre-decoding before the mixer renders.
        loop {
            let n = bank.decode_opus_step(64);
            if n == 0 {
                break;
            }
            decoded_packets += n;
        }
        sink.pump();
    }

    let stats = bank.decode_stats();
    assert!(
        decoded_packets > 0,
        "chunked Opus blocks must be decoded by decode_opus_step()"
    );
    assert!(
        stats.ahead >= 4,
        "expected all 4 chunked Opus blocks decoded ahead, got {}",
        stats.ahead
    );
    assert_eq!(
        stats.misses, 0,
        "expected 0 synchronous mixer misses on chunked Opus, got {}",
        stats.misses
    );
}

/// A spatial source and no listener, heard from a camera at `camera`; a
/// shared world's mix is a function of its simulation alone.
fn camera_heard(camera: Vec3, shared: bool) -> (u64, AudioStream) {
    use og_audio::{AudioDesc, AudioSource, CameraPose, Transform};
    use std::sync::Arc;
    let bank = SoundBank::new();
    let tone = insert(&bank, "tone", 1, &synth(RATE as usize, 1, sine(220.0, 0.5)));
    let mut world = World::new(&og_ecs::WorldDesc {
        tick_rate: 60,
        seed: 7,
    })
    .unwrap();
    // og.Camera is each peer's own (StateScope::Session), as the runtime registers it.
    world
        .register_scoped::<CameraPose>(og_core::StateScope::Session)
        .unwrap();
    world
        .insert_resource(CameraPose {
            position: camera,
            quaternion: og_core::glam::Quat::IDENTITY,
        })
        .unwrap();
    og_audio::install(
        &mut world,
        &AudioDesc {
            bank: Some(bank),
            shared: shared.then(|| Arc::new(|| true) as og_audio::Shared),
            ..AudioDesc::default()
        },
    )
    .unwrap();
    world
        .spawn((
            Transform::at(Vec3::new(3.0, 0.0, -2.0)),
            AudioSource {
                spatial: true,
                looping: true,
                ..AudioSource::new(tone)
            },
        ))
        .unwrap();
    for _ in 0..10 {
        world.step().unwrap();
    }
    (
        world.world_hash(),
        *world.resource::<AudioStream>().unwrap(),
    )
}

#[test]
fn a_shared_world_does_not_hear_from_its_camera() {
    let near = Vec3::new(0.0, 0.0, 0.0);
    let far = Vec3::new(6.0, 1.0, 4.0);
    // Alone, the camera stands in for the missing listener.
    let (alone_near, stream) = camera_heard(near, false);
    let (alone_far, _) = camera_heard(far, false);
    assert_ne!(alone_near, alone_far, "the camera is heard from");
    assert_ne!(stream.listener, 0);
    // Shared, every peer's camera differs and none is heard from.
    let (shared_near, stream) = camera_heard(near, true);
    let (shared_far, _) = camera_heard(far, true);
    assert_eq!(
        shared_near, shared_far,
        "a shared world's hash must not depend on the peer's camera"
    );
    assert_eq!(stream.listener, 0);
    assert_eq!(stream.listener_at, Vec3::ZERO);
}
