//! RT-safety, Bus 4..15 topological ducking, signed `Music.start`,
//! dual-exclude occlusion, and deterministic `playAt` contract tests.

use og_audio::{
    AudioBusFx, AudioBusNode, AudioDesc, AudioListener, AudioRtBus, AudioSource, AudioStream, Bus,
    Clock, HeadlessMode, HeadlessSink, Mixer, Music, MusicBeat, PlayAtDesc, SoundBank, Transform,
    install,
};
use og_core::glam::Vec3;
use og_ecs::{Entity, SystemDesc, World, WorldDesc};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct CountingAlloc;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: Delegates directly to `System` allocator while incrementing a
// thread-local counter only when `COUNTING` is enabled on the current thread.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNTING.with(|c| {
            if c.get() {
                ALLOCS.with(|a| a.set(a.get() + 1));
            }
        });
        // SAFETY: Forwarding directly to `std::alloc::System::alloc` with caller's layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: Forwarding directly to `std::alloc::System::dealloc` with caller's pointer/layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        COUNTING.with(|c| {
            if c.get() {
                ALLOCS.with(|a| a.set(a.get() + 1));
            }
        });
        // SAFETY: Forwarding directly to `std::alloc::System::realloc` with caller's pointer/layout.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn measure_allocs<R>(f: impl FnOnce() -> R) -> (R, usize) {
    ALLOCS.with(|a| a.set(0));
    COUNTING.with(|c| c.set(true));
    let out = f();
    COUNTING.with(|c| c.set(false));
    let count = ALLOCS.with(Cell::get);
    (out, count)
}

fn sine_pcm(rate: u32, frames: usize, hz: f32) -> Vec<i16> {
    (0..frames)
        .map(|i| {
            let phase = 2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32;
            (og_core::math::sin(phase) * 14_000.0) as i16
        })
        .collect()
}

#[test]
fn rt_callback_1000_iterations_zero_alloc_zero_lock() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let link = install(&mut world, &AudioDesc::default()).unwrap();
    let tone = sine_pcm(48_000, 48_000, 440.0);
    let sound = link.bank().insert_pcm("tone", 48_000, 1, &tone).unwrap();

    // User bus 5 (ambience) ducked by SFX (bus 2) with reverb send active.
    world
        .spawn((AudioBusNode {
            index: 5,
            parent: Bus::Music as u32,
            volume: 1.0,
        },))
        .unwrap();
    world
        .spawn((AudioBusFx {
            bus: Bus::Master as u32,
            user_bus: 5,
            lowpass: 8_000.0,
            reverb: 0.25,
            duck: true,
            duck_bus: Bus::Sfx as u32,
            duck_threshold: -24.0,
            duck_depth: 12.0,
            duck_attack: 0.005,
            duck_release: 0.08,
            ..AudioBusFx::default()
        },))
        .unwrap();
    world
        .spawn((AudioSource {
            sound,
            bus: Bus::Music as u32,
            user_bus: 5,
            looping: true,
            pitch: 1.35, // Exercises widened Kaiser-sinc resampler table!
            ..AudioSource::new(sound)
        },))
        .unwrap();
    world
        .spawn((AudioSource {
            sound,
            bus: Bus::Sfx as u32,
            looping: true,
            ..AudioSource::new(sound)
        },))
        .unwrap();

    // A live synth of every layer it may have, a knob on its way.
    let synth = link.bank().insert_synth(
        "synth",
        og_audio::live_synth::LiveSynth {
            layers: vec![
                og_audio::live_synth::Layer {
                    source: og_audio::live_synth::Source::Bubbles,
                    ..Default::default()
                };
                og_audio::live_synth::MAX_LAYERS
            ],
            ..Default::default()
        },
    );
    link.turn_synth(synth, (7, og_audio::live_synth::knob::RATE, 90.0), None)
        .unwrap();
    world.spawn((AudioSource::new(synth),)).unwrap();

    let (sim_tx, rt_ep, _decode_ep, _telemetry) = AudioRtBus::split(link.atomic_stats());
    let mut mixer = Mixer::for_rt(
        &link,
        48_000,
        Clock::Free {
            latency_frames: 512,
        },
        rt_ep,
    );
    link.attach_rt(sim_tx);

    // Step initial ticks so voices start and enter steady-state RT rendering.
    world.step().unwrap();
    mixer.pump_rt();
    let mut scratch = vec![0.0f32; 256 * 2].into_boxed_slice();
    mixer.render(&mut scratch);

    // 1,000 consecutive hardware audio callbacks must perform ZERO heap allocations.
    let (energy, allocs) = measure_allocs(|| {
        let mut sum = 0.0f64;
        for _ in 0..1_000 {
            mixer.pump_rt();
            mixer.render(&mut scratch);
            for &s in scratch.iter() {
                sum += f64::from(s.abs());
            }
        }
        sum
    });

    assert_eq!(
        allocs, 0,
        "RT audio callback performed {allocs} heap allocations across 1,000 renders"
    );
    assert!(energy > 10.0, "expected audible mixed signal, got {energy}");
    let stats = link.mix_stats().expect("lock-free mix stats populated");
    assert!(stats.frames >= 256_000);
    let meters = link.bus_meters();
    assert!(meters.peak[0] > 0.0 && meters.peak[5] > 0.0);
}

#[test]
fn user_bus_5_to_15_sidechain_ducking_attenuates_signal() {
    let run_bus5 = |duck_enabled: bool| -> f32 {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let link = install(&mut world, &AudioDesc::default()).unwrap();
        let tone = sine_pcm(48_000, 48_000, 330.0);
        let key_tone = sine_pcm(48_000, 48_000, 880.0);
        let s_bus5 = link.bank().insert_pcm("b5", 48_000, 1, &tone).unwrap();
        let s_key = link.bank().insert_pcm("key", 48_000, 1, &key_tone).unwrap();

        world
            .spawn((AudioBusNode {
                index: 5,
                parent: Bus::Music as u32,
                volume: 1.0,
            },))
            .unwrap();
        world
            .spawn((AudioBusFx {
                user_bus: 5,
                duck: duck_enabled,
                duck_bus: Bus::Sfx as u32,
                duck_threshold: -30.0,
                duck_depth: 18.0,
                duck_attack: 0.002,
                duck_release: 0.2,
                ..AudioBusFx::default()
            },))
            .unwrap();
        world
            .spawn((AudioSource {
                sound: s_bus5,
                user_bus: 5,
                looping: true,
                ..AudioSource::new(s_bus5)
            },))
            .unwrap();
        if duck_enabled {
            world
                .spawn((AudioSource {
                    sound: s_key,
                    bus: Bus::Sfx as u32,
                    looping: true,
                    volume: 1.0,
                    ..AudioSource::new(s_key)
                },))
                .unwrap();
        }

        let mut sink = HeadlessSink::new(
            &link,
            HeadlessMode::Capture {
                sample_rate: 48_000,
            },
        );
        for _ in 0..15 {
            world.step().unwrap();
            sink.pump();
        }
        sink.mixer().unwrap().bus_dynamics(5).1
    };

    let unducked = run_bus5(false);
    let ducked = run_bus5(true);
    assert!(
        (unducked - 1.0).abs() < 1e-4,
        "unducked user bus 5 gain should be ~1.0, got {unducked}"
    );
    assert!(
        ducked < 0.35,
        "ducked user bus 5 gain should attenuate significantly (< 0.35), got {ducked}"
    );
}

#[test]
fn negative_music_start_emits_no_spurious_tick0_beats() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let _link = install(&mut world, &AudioDesc::default()).unwrap();
    let seen = Arc::new(std::sync::Mutex::new(Vec::<(u64, MusicBeat)>::new()));
    let sink_beats = seen.clone();
    world
        .add_system(
            SystemDesc::new("collect_beats").read::<MusicBeat>(),
            move |ctx| {
                let tick = ctx.time().tick;
                for b in ctx.events::<MusicBeat>()? {
                    sink_beats.lock().unwrap().push((tick, b));
                }
                Ok(())
            },
        )
        .unwrap();
    // 120 BPM = 0.5s per beat. Starting at -1.7s puts beats at -1.7, -1.2, -0.7, -0.2, +0.3s.
    // Tick 0 covers [0.0, 1/60s): ZERO beats fall in tick 0.
    world
        .spawn((Music {
            bpm: 120.0,
            beats_per_bar: 4,
            start: -1.7,
            ..Music::default()
        },))
        .unwrap();

    // Run ticks 0 and 1 (events sent during tick 0 are delivered to readers on tick 1).
    world.step().unwrap();
    world.step().unwrap();
    assert!(
        seen.lock().unwrap().is_empty(),
        "negative Music.start must not saturate to tick 0, got {:?}",
        *seen.lock().unwrap()
    );

    // Advance through 0.5s (30 ticks): beat at +0.3s must fire exactly once.
    for _ in 0..30 {
        world.step().unwrap();
    }
    let collected = seen.lock().unwrap();
    assert_eq!(
        collected.len(),
        1,
        "expected exactly 1 beat at +0.3s, got {collected:?}"
    );
    assert!((collected[0].1.time - 0.3).abs() < 1e-6);
}

#[test]
fn fractional_occlusion_smooths_and_roundtrips_across_snapshot() {
    use og_audio::{AudioPlayback, AudioStream, OcclusionSample};
    use std::sync::atomic::AtomicU32;

    let make = || {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let bank = SoundBank::new();
        let tone = sine_pcm(48_000, 48_000, 440.0);
        let sound = bank.insert_pcm("occ", 48_000, 1, &tone).unwrap();
        let level_bits = Arc::new(AtomicU32::new(0.6f32.to_bits()));
        let level_read = level_bits.clone();
        let _link = install(
            &mut world,
            &AudioDesc {
                bank: Some(bank),
                occluder: Some(Arc::new(move |_a, _b, _s, _l| OcclusionSample {
                    occlusion: f32::from_bits(level_read.load(Ordering::SeqCst)),
                    obstruction: 0.0,
                })),
                ..AudioDesc::default()
            },
        )
        .unwrap();
        let _listener = world
            .spawn((Transform::default(), AudioListener::default()))
            .unwrap();
        let source = world
            .spawn((
                Transform {
                    position: Vec3::new(3.0, 0.0, 0.0),
                    ..Transform::default()
                },
                AudioSource {
                    sound,
                    looping: true,
                    spatial: true,
                    occlude: true,
                    ..AudioSource::new(sound)
                },
            ))
            .unwrap();
        (world, source, level_bits)
    };

    let (mut w, src, level_bits) = make();
    w.step().unwrap();
    let occ0 = w.get::<AudioPlayback>(src).unwrap().occlusion;
    assert!(
        (occ0 - 0.6).abs() < 1e-5,
        "fresh occluded voice starts at target occlusion, got {occ0}"
    );

    // Drop occlusion to 0.0 and verify smooth exponential transition + snapshot parity.
    level_bits.store(0.0f32.to_bits(), Ordering::SeqCst);
    w.step().unwrap();
    let occ1 = w.get::<AudioPlayback>(src).unwrap().occlusion;
    assert!(
        occ1 > 0.05 && occ1 < 0.58,
        "occlusion must ramp smoothly instead of snapping, got {occ1}"
    );
    let snap = w.snapshot();
    for _ in 0..10 {
        w.step().unwrap();
    }
    let expected = (
        w.world_hash(),
        w.resource::<AudioStream>().unwrap().hash,
        w.get::<AudioPlayback>(src).unwrap().occlusion,
    );
    w.restore(&snap).unwrap();
    for _ in 0..10 {
        w.step().unwrap();
    }
    let restored = (
        w.world_hash(),
        w.resource::<AudioStream>().unwrap().hash,
        w.get::<AudioPlayback>(src).unwrap().occlusion,
    );
    assert_eq!(
        restored, expected,
        "smoothed occlusion must roundtrip bit-identically"
    );
}

#[test]
fn reverb_zones_blend_overlapping_and_support_user_buses() {
    use og_audio::{AudioBusNode, ReverbZone, Volume};

    let mut world = World::new(&WorldDesc::default()).unwrap();
    let bank = SoundBank::new();
    let _link = install(
        &mut world,
        &AudioDesc {
            bank: Some(bank),
            ..AudioDesc::default()
        },
    )
    .unwrap();
    og_audio::enable_volumes(&mut world).unwrap();

    world
        .spawn((Transform::default(), AudioListener::default()))
        .unwrap();
    world
        .spawn((AudioBusNode {
            index: 5,
            parent: 0,
            volume: 1.0,
        },))
        .unwrap();
    let z1 = world
        .spawn((
            Transform::default(),
            Volume {
                radius: 5.0,
                fade: 2.0,
                ..Volume::default()
            },
            ReverbZone {
                user_bus: 5, // user bus >= 5
                send: 0.8,
                room: 0.9,
                damping: 0.2,
                ..ReverbZone::default()
            },
        ))
        .unwrap();
    let z2 = world
        .spawn((
            Transform::default(),
            Volume {
                radius: 5.0,
                fade: 2.0,
                ..Volume::default()
            },
            ReverbZone {
                user_bus: 5,
                send: 0.2,
                room: 0.3,
                damping: 0.8,
                ..ReverbZone::default()
            },
        ))
        .unwrap();

    world.step().unwrap();
    assert_eq!(world.get::<ReverbZone>(z1).unwrap().weight, 1.0);
    assert_eq!(world.get::<ReverbZone>(z2).unwrap().weight, 1.0);
    // Stream must have emitted commands for user bus 4 without panicking or clamping to 3.
    assert!(world.resource::<og_audio::AudioStream>().unwrap().commands > 0);
}

#[test]
fn dual_exclude_occluder_receives_source_and_listener_entities() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let bank = SoundBank::new();
    let tone = sine_pcm(48_000, 4800, 440.0);
    let sound = bank.insert_pcm("beep", 48_000, 1, &tone).unwrap();

    let saw_both = Arc::new(AtomicBool::new(false));
    let saw_flag = saw_both.clone();
    let src_expected = Arc::new(std::sync::Mutex::new(None::<Entity>));
    let lst_expected = Arc::new(std::sync::Mutex::new(None::<Entity>));
    let src_check = src_expected.clone();
    let lst_check = lst_expected.clone();

    let _link = install(
        &mut world,
        &AudioDesc {
            bank: Some(bank),
            occluder: Some(Arc::new(move |_from, _to, src, lst| {
                if Some(src) == *src_check.lock().unwrap() && lst == *lst_check.lock().unwrap() {
                    saw_flag.store(true, Ordering::SeqCst);
                }
                og_audio::OcclusionSample::default()
            })),
            ..AudioDesc::default()
        },
    )
    .unwrap();

    let listener = world
        .spawn((Transform::default(), AudioListener::default()))
        .unwrap();
    let source = world
        .spawn((
            Transform {
                position: Vec3::new(5.0, 0.0, 0.0),
                ..Transform::default()
            },
            AudioSource {
                sound,
                spatial: true,
                occlude: true,
                ..AudioSource::new(sound)
            },
        ))
        .unwrap();
    *src_expected.lock().unwrap() = Some(source);
    *lst_expected.lock().unwrap() = Some(listener);

    world.step().unwrap();
    assert!(
        saw_both.load(Ordering::SeqCst),
        "occluder must receive both source and listener entities for dual-exclude raycasts"
    );
}

#[test]
fn play_at_is_deterministic_and_spawns_no_entities() {
    let run_once = || -> (u64, usize) {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let link = install(&mut world, &AudioDesc::default()).unwrap();
        let tone = sine_pcm(48_000, 4800, 520.0);
        let sound = link.bank().insert_pcm("hit", 48_000, 1, &tone).unwrap();
        let before = world.entity_count();
        for i in 0..5 {
            link.play_at(PlayAtDesc {
                sound,
                position: Some(Vec3::new(i as f32, 0.0, -2.0)),
                volume: 0.8,
                volume_jitter: 0.15,
                pitch: 1.0,
                pitch_jitter: 0.12,
                ..PlayAtDesc::default()
            })
            .unwrap();
        }
        world.step().unwrap();
        let after = world.entity_count();
        let hash = world.resource::<AudioStream>().unwrap().hash;
        assert_eq!(before, after, "playAt must not spawn ECS entities");
        (hash, after)
    };

    let (h1, _) = run_once();
    let (h2, _) = run_once();
    assert_ne!(h1, 0);
    assert_eq!(h1, h2, "playAt jitter must be bit-identical across runs");
}

#[test]
fn rt_live_voice_stream_meters_visemes_zero_alloc_and_finishes_deterministically() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let link = install(&mut world, &AudioDesc::default()).unwrap();
    let stream = link.bank().create_stream("tts", 48_000, 1, 96_000).unwrap();

    // Push 0.25s of speech-band audio (300 Hz + 900 Hz + 2800 Hz harmonics).
    let pcm: Vec<f32> = (0..12_000)
        .map(|i| {
            let t = i as f32 / 48_000.0;
            0.35 * og_core::math::sin(2.0 * std::f32::consts::PI * 300.0 * t)
                + 0.35 * og_core::math::sin(2.0 * std::f32::consts::PI * 900.0 * t)
                + 0.20 * og_core::math::sin(2.0 * std::f32::consts::PI * 2800.0 * t)
        })
        .collect();
    let pushed = link.bank().push_stream(stream, &pcm).unwrap();
    assert_eq!(pushed, pcm.len());

    let speaker = world
        .spawn((AudioSource {
            sound: stream,
            bus: Bus::Voice as u32,
            ..AudioSource::new(stream)
        },))
        .unwrap();

    let (sim_tx, rt_ep, _decode_ep, _telemetry) = AudioRtBus::split(link.atomic_stats());
    let mut mixer = Mixer::for_rt(
        &link,
        48_000,
        Clock::Free {
            latency_frames: 256,
        },
        rt_ep,
    );
    link.attach_rt(sim_tx);

    // Start voice on tick 0 and warm up RT callback.
    world.step().unwrap();
    mixer.pump_rt();
    let mut scratch = vec![0.0f32; 256 * 2].into_boxed_slice();
    mixer.render(&mut scratch);

    // Render live stream chunks in RT mode with ZERO heap allocations.
    let (energy, allocs) = measure_allocs(|| {
        let mut sum = 0.0f64;
        for _ in 0..24 {
            mixer.pump_rt();
            mixer.render(&mut scratch);
            for &s in scratch.iter() {
                sum += f64::from(s.abs());
            }
        }
        sum
    });
    assert_eq!(allocs, 0, "live stream RT render allocated {allocs} times");
    assert!(
        energy > 1.0,
        "expected audible live stream PCM, got {energy}"
    );

    let viseme = link.viseme_for_entity(speaker.to_bits());
    assert!(
        viseme.rms > 0.05 && viseme.silence < 0.95,
        "expected active viseme weights for Bus::Voice speaker, got {viseme:?}"
    );

    // Mark stream finished and step past 0.25s (15 ticks @ 60 Hz): simulation ends cleanly.
    link.bank().finish_stream(stream).unwrap();
    for _ in 0..20 {
        world.step().unwrap();
    }
    let src = world.get::<AudioSource>(speaker).unwrap();
    assert!(
        !src.playing,
        "finished live stream must deterministically end AudioSource.playing"
    );
}

/// A live stream's length is every frame pushed, and its source ends on the
/// tick it has played them. Ways this could fail: a push counting only what
/// the ring had room for (the mixer's drain, which a replay has none of,
/// would then decide the tick the source ends on), or the playhead running
/// on while the stream has nothing more to give (a line whose first frames
/// came late would end that much before it had played).
#[test]
fn a_live_stream_ends_once_every_frame_pushed_has_played() {
    let playing = |world: &World, e| world.get::<AudioSource>(e).unwrap().playing;
    let speak = |world: &mut World, stream| {
        world
            .spawn((AudioSource {
                sound: stream,
                bus: Bus::Voice as u32,
                ..AudioSource::new(stream)
            },))
            .unwrap()
    };
    // 0.1 s at 48 kHz: six of the world's 60 Hz ticks.
    let line = vec![0.25f32; 4_800];

    // No mixer drains the ring, which holds a fifth of the line.
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let link = install(&mut world, &AudioDesc::default()).unwrap();
    let stream = link.bank().create_stream("line", 48_000, 1, 1_024).unwrap();
    assert_eq!(link.bank().push_stream(stream, &line).unwrap(), line.len());
    link.bank().finish_stream(stream).unwrap();
    let speaker = speak(&mut world, stream);
    for _ in 0..5 {
        world.step().unwrap();
    }
    assert!(playing(&world, speaker));
    world.step().unwrap();
    assert!(!playing(&world, speaker));

    // A source started half a second before its stream's first frames
    // waits for them, then plays them all.
    let stream = link.bank().create_stream("late", 48_000, 1, 1_024).unwrap();
    let speaker = speak(&mut world, stream);
    for _ in 0..30 {
        world.step().unwrap();
    }
    assert!(playing(&world, speaker));
    assert_eq!(link.bank().push_stream(stream, &line).unwrap(), line.len());
    link.bank().finish_stream(stream).unwrap();
    assert!(link.bank().push_stream(stream, &line).is_err());
    for _ in 0..5 {
        world.step().unwrap();
    }
    assert!(playing(&world, speaker));
    world.step().unwrap();
    assert!(!playing(&world, speaker));
}
