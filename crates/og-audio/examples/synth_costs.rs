//! What mixing live synths costs: one voice of 1 layer and of 8, of each
//! source, 20 s each, in milliseconds of mixing per second of audio.
//!
//!     cargo run --release -p og-audio --example synth_costs
// A benchmark: it times real work with the wall clock.
#![allow(clippy::disallowed_methods)]

use og_audio::live_synth::{Layer, LiveSynth, Source, knob};
use og_audio::{AudioDesc, AudioSource, HeadlessMode, HeadlessSink, install};
use og_ecs::{World, WorldDesc};
use std::time::Instant;

/// Milliseconds a second of audio takes to mix, the best of three runs.
fn cost(layer: Option<(Layer, usize)>) -> f64 {
    let run = || {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let link = install(&mut world, &AudioDesc::default()).unwrap();
        if let Some((layer, count)) = layer {
            let synth = link.bank().insert_synth(
                "synth",
                LiveSynth {
                    layers: vec![layer; count],
                    ..LiveSynth::default()
                },
            );
            world.spawn((AudioSource::new(synth),)).unwrap();
        }
        let mut sink = HeadlessSink::new(
            &link,
            HeadlessMode::Capture {
                sample_rate: 48_000,
            },
        );
        let mut spent = 0.0;
        for _ in 0..20 * 60 {
            world.step().unwrap();
            let t = Instant::now();
            sink.pump();
            spent += t.elapsed().as_secs_f64() * 1000.0;
        }
        spent / 20.0
    };
    (0..3).map(|_| run()).fold(f64::INFINITY, f64::min)
}

fn main() {
    println!("silence {:.3}", cost(None));
    for (name, source) in [
        ("sine", Source::Sine),
        ("saw", Source::Saw),
        ("noise", Source::Noise),
        ("harmonics (32)", Source::Harmonics),
        ("bubbles (500 a second)", Source::Bubbles),
    ] {
        let mut layer = Layer {
            source,
            harmonics: [0.1; 32],
            ..Layer::default()
        };
        layer.knobs[knob::RATE] = 500.0;
        layer.knobs[knob::LFO_RATE] = 5.0;
        layer.knobs[knob::LFO_CUTOFF] = 1.0;
        let (one, eight) = (cost(Some((layer, 1))), cost(Some((layer, 8))));
        println!("{name}: 1 layer {one:.3}, 8 layers {eight:.3}");
    }
}
