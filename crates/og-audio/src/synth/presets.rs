//! Named arrangements shared by existing games, the author API and audio briefs.

use super::{L, Layer, WHITE_NOISE_FREQ, Wave};

/// Built-in preset catalogue: `(name, description)`.
pub const PRESETS: &[(&str, &str)] = &[
    ("coin", "a bright two-note pickup chime"),
    ("pickup", "a short rising blip for items"),
    ("powerup", "a rising vibrato sweep with an arpeggio"),
    ("jump", "a quick upward square chirp"),
    ("land", "a soft low thud"),
    ("footstep", "a short filtered noise tick"),
    ("hit", "a punchy noise crack with a low body"),
    ("hurt", "a falling buzzy saw"),
    ("explosion", "a long low-passed noise boom"),
    ("laser", "a falling square zap"),
    ("whoosh", "a band-passed noise swell"),
    ("door", "a low creak and thump"),
    ("death", "a long falling buzz"),
    ("click", "a tiny UI tick"),
    ("select", "a two-step UI confirm"),
    ("back", "a falling UI cancel"),
    ("error", "a low double buzz"),
    ("levelup", "a three-note rising fanfare"),
];

/// Built-in preset layers by name.
pub fn preset_layers(name: &str) -> Option<Vec<Layer>> {
    use Wave::*;
    Some(match name {
        "coin" => vec![Layer {
            freq: 988.0,
            arp_at: 0.06,
            arp: 1.335,
            sustain: 0.05,
            decay: 0.22,
            punch: 0.4,
            duty: 0.25,
            gain: 0.35,
            ..L
        }],
        "pickup" => vec![Layer {
            freq: 660.0,
            slide: 2.5,
            sustain: 0.03,
            decay: 0.09,
            duty: 0.3,
            gain: 0.35,
            ..L
        }],
        "powerup" => vec![Layer {
            freq: 330.0,
            slide: 2.2,
            vib_depth: 0.04,
            vib_rate: 18.0,
            arp_at: 0.18,
            arp: 1.5,
            sustain: 0.25,
            decay: 0.25,
            duty: 0.4,
            gain: 0.3,
            ..L
        }],
        "jump" => vec![Layer {
            freq: 280.0,
            slide: 3.5,
            sustain: 0.05,
            decay: 0.12,
            duty: 0.35,
            lowpass: 5000.0,
            gain: 0.35,
            ..L
        }],
        "land" => vec![
            Layer {
                wave: Sine,
                freq: 120.0,
                slide: -3.0,
                sustain: 0.01,
                decay: 0.12,
                gain: 0.6,
                ..L
            },
            Layer {
                wave: Noise,
                freq: WHITE_NOISE_FREQ,
                sustain: 0.0,
                decay: 0.06,
                lowpass: 900.0,
                gain: 0.25,
                ..L
            },
        ],
        "footstep" => vec![Layer {
            wave: Noise,
            freq: WHITE_NOISE_FREQ,
            attack: 0.001,
            sustain: 0.0,
            decay: 0.05,
            lowpass: 2200.0,
            highpass: 300.0,
            gain: 0.45,
            ..L
        }],
        "hit" => vec![
            Layer {
                wave: Noise,
                freq: WHITE_NOISE_FREQ,
                attack: 0.0005,
                sustain: 0.02,
                decay: 0.12,
                punch: 0.6,
                lowpass: 6000.0,
                lp_slide: -4.0,
                gain: 0.32,
                ..L
            },
            Layer {
                wave: Sine,
                freq: 180.0,
                slide: -2.0,
                sustain: 0.02,
                decay: 0.12,
                punch: 0.5,
                gain: 0.36,
                ..L
            },
        ],
        "hurt" => vec![Layer {
            wave: Saw,
            freq: 440.0,
            slide: -2.8,
            sustain: 0.06,
            decay: 0.2,
            punch: 0.3,
            lowpass: 3500.0,
            gain: 0.35,
            ..L
        }],
        "explosion" => vec![
            Layer {
                wave: Noise,
                freq: WHITE_NOISE_FREQ,
                attack: 0.002,
                sustain: 0.1,
                decay: 0.9,
                punch: 0.5,
                lowpass: 2500.0,
                lp_slide: -2.0,
                gain: 0.45,
                ..L
            },
            Layer {
                wave: Sine,
                freq: 70.0,
                slide: -1.0,
                sustain: 0.1,
                decay: 0.5,
                gain: 0.4,
                ..L
            },
        ],
        "laser" => vec![Layer {
            freq: 1500.0,
            slide: -5.0,
            sustain: 0.04,
            decay: 0.16,
            duty: 0.2,
            gain: 0.3,
            ..L
        }],
        "whoosh" => vec![Layer {
            wave: Noise,
            freq: WHITE_NOISE_FREQ,
            attack: 0.15,
            sustain: 0.05,
            decay: 0.25,
            lowpass: 900.0,
            lp_slide: 2.5,
            highpass: 250.0,
            gain: 0.5,
            ..L
        }],
        "door" => vec![
            Layer {
                wave: Saw,
                freq: 95.0,
                slide: 0.6,
                vib_depth: 0.08,
                vib_rate: 11.0,
                attack: 0.05,
                sustain: 0.25,
                decay: 0.15,
                lowpass: 900.0,
                gain: 0.3,
                ..L
            },
            Layer {
                wave: Sine,
                freq: 90.0,
                slide: -2.0,
                sustain: 0.02,
                decay: 0.15,
                delay: 0.42,
                gain: 0.6,
                ..L
            },
        ],
        "death" => vec![Layer {
            freq: 520.0,
            slide: -1.6,
            vib_depth: 0.05,
            vib_rate: 9.0,
            sustain: 0.4,
            decay: 0.5,
            duty: 0.4,
            lowpass: 3000.0,
            gain: 0.3,
            ..L
        }],
        "click" => vec![Layer {
            wave: Triangle,
            freq: 1800.0,
            attack: 0.0005,
            sustain: 0.0,
            decay: 0.025,
            gain: 0.35,
            ..L
        }],
        "select" => vec![Layer {
            wave: Triangle,
            freq: 880.0,
            arp_at: 0.05,
            arp: 1.5,
            sustain: 0.05,
            decay: 0.08,
            gain: 0.35,
            ..L
        }],
        "back" => vec![Layer {
            wave: Triangle,
            freq: 880.0,
            arp_at: 0.05,
            arp: 0.75,
            sustain: 0.05,
            decay: 0.08,
            gain: 0.35,
            ..L
        }],
        "error" => vec![
            Layer {
                freq: 150.0,
                sustain: 0.08,
                decay: 0.03,
                duty: 0.5,
                lowpass: 1800.0,
                gain: 0.3,
                ..L
            },
            Layer {
                freq: 150.0,
                sustain: 0.08,
                decay: 0.05,
                duty: 0.5,
                lowpass: 1800.0,
                delay: 0.14,
                gain: 0.3,
                ..L
            },
        ],
        "levelup" => vec![
            Layer {
                freq: 523.25,
                sustain: 0.08,
                decay: 0.05,
                duty: 0.3,
                gain: 0.25,
                ..L
            },
            Layer {
                freq: 659.25,
                sustain: 0.08,
                decay: 0.05,
                duty: 0.3,
                delay: 0.12,
                gain: 0.25,
                ..L
            },
            Layer {
                freq: 783.99,
                sustain: 0.2,
                decay: 0.3,
                duty: 0.3,
                vib_depth: 0.01,
                vib_rate: 6.0,
                delay: 0.24,
                gain: 0.3,
                ..L
            },
        ],
        _ => return None,
    })
}
