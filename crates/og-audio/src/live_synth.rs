//! Live synths (`og.audio.createLiveSynth`): a sound made as it plays, an
//! oscillator and white noise through a resonant filter, with an LFO on the
//! cutoff and the level. It is a sound in the bank like any other, so an
//! `og.AudioSource` plays it: placed, pitched (its playback rate, its
//! Doppler shift) and mixed as a recording is, and never ending.
//!
//! Its parameters are knobs ([`param`]) the game turns as it plays
//! (`og.audio.setLiveSynth`): each is one atomic the mixer reads at every
//! run of frames and glides to, so a turn neither clicks nor waits for a
//! command. Every voice of a synth hears the same knobs and keeps its own
//! phase, filter state and noise. Presentation: what it plays is not world
//! state, and nothing here is read by the simulation.
#![allow(clippy::disallowed_methods)]

use std::sync::atomic::{AtomicU32, Ordering};

/// The knobs a live synth has: positions in its parameter list.
pub mod param {
    /// The oscillator's pitch, Hz.
    pub const FREQUENCY: usize = 0;
    /// The filter's cutoff (a band-pass's centre), Hz.
    pub const CUTOFF: usize = 1;
    /// The filter's resonance, Q.
    pub const RESONANCE: usize = 2;
    /// The share of white noise beside the oscillator, 0 to 1.
    pub const NOISE: usize = 3;
    /// The LFO's rate, Hz.
    pub const LFO_RATE: usize = 4;
    /// How far the LFO moves the cutoff either way, octaves.
    pub const LFO_CUTOFF: usize = 5;
    /// How far the LFO lowers the level at its trough, 0 to 1.
    pub const LFO_GAIN: usize = 6;
    /// The time a turned knob glides over, seconds.
    pub const GLIDE: usize = 7;
    /// The knobs there are.
    pub const COUNT: usize = 8;
    /// Each knob's least and greatest value.
    pub const RANGE: [(f32, f32); COUNT] = [
        (1.0, 20_000.0),
        (20.0, 20_000.0),
        (0.5, 20.0),
        (0.0, 1.0),
        (0.0, 40.0),
        (0.0, 4.0),
        (0.0, 1.0),
        (0.0, 5.0),
    ];
}

/// The oscillator's shape; `Noise` is white noise alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
    Noise,
}

/// What the filter passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Lowpass,
    Bandpass,
    Highpass,
}

/// How the LFO moves: a sine, or a smooth wander between random levels (a
/// gusting wind, a flame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Random,
}

/// A live synth's patch: its fixed shape and where its knobs start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveSynthDesc {
    pub wave: Wave,
    pub filter: Filter,
    pub lfo_shape: LfoShape,
    /// The knobs, by [`param`] position.
    pub params: [f32; param::COUNT],
}

impl Default for LiveSynthDesc {
    fn default() -> Self {
        LiveSynthDesc {
            wave: Wave::Sine,
            filter: Filter::Lowpass,
            lfo_shape: LfoShape::Sine,
            params: [220.0, 20_000.0, 0.7, 0.0, 0.0, 0.0, 0.0, 0.05],
        }
    }
}

/// A live synth in the bank: its shape and its knobs as they stand.
#[derive(Debug)]
pub struct LiveSynth {
    wave: Wave,
    filter: Filter,
    lfo_shape: LfoShape,
    params: [AtomicU32; param::COUNT],
}

fn clamped(i: usize, value: f32) -> f32 {
    let (low, high) = param::RANGE[i];
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        low
    }
}

impl LiveSynth {
    pub fn new(desc: &LiveSynthDesc) -> LiveSynth {
        LiveSynth {
            wave: desc.wave,
            filter: desc.filter,
            lfo_shape: desc.lfo_shape,
            params: std::array::from_fn(|i| AtomicU32::new(clamped(i, desc.params[i]).to_bits())),
        }
    }

    /// Turns knob `i` ([`param`]) to `value`, held to its range; false for
    /// no such knob.
    pub fn set(&self, i: usize, value: f32) -> bool {
        let Some(knob) = self.params.get(i) else {
            return false;
        };
        knob.store(clamped(i, value).to_bits(), Ordering::Relaxed);
        true
    }

    /// Where knob `i` stands.
    pub fn get(&self, i: usize) -> Option<f32> {
        self.params
            .get(i)
            .map(|k| f32::from_bits(k.load(Ordering::Relaxed)))
    }
}

/// Frames between two readings of the filter's coefficients.
const FILTER_RUN: usize = 16;

/// The level a full-scale oscillator plays at: room for a resonant peak
/// under the master limiter.
const LEVEL: f32 = 0.5;

/// One voice of a live synth: where its knobs have glided to and its own
/// phases, filter and noise. No heap, so a voice makes it on the audio
/// thread.
#[derive(Clone, Copy, Debug)]
pub struct SynthVoice {
    /// The knobs as this voice hears them now (the glide's state).
    cur: [f32; param::COUNT],
    /// False until its first frame, which starts on the knobs as they stand.
    primed: bool,
    phase: f32,
    lfo_phase: f32,
    /// A random LFO's level at its period's start and end.
    lfo_from: f32,
    lfo_to: f32,
    rng: u32,
    ic1: f32,
    ic2: f32,
    /// The filter's coefficients, read every [`FILTER_RUN`] frames.
    g: f32,
    damp: f32,
    until_filter: usize,
}

impl SynthVoice {
    /// A voice whose noise starts from `seed` (its voice id: two voices of
    /// one synth never play the same noise).
    pub fn new(seed: u32) -> SynthVoice {
        SynthVoice {
            cur: [0.0; param::COUNT],
            primed: false,
            phase: 0.0,
            lfo_phase: 0.0,
            lfo_from: 0.0,
            lfo_to: 0.0,
            rng: seed.wrapping_mul(0x9e37_79b9) | 1,
            ic1: 0.0,
            ic2: 0.0,
            g: 0.0,
            damp: 1.0,
            until_filter: 0,
        }
    }

    /// Uniform in -1..1 (xorshift32).
    #[inline]
    fn white(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0
    }

    /// The next frames of `synth` at `sample_rate`, its oscillator at
    /// `pitch` times its frequency, into both channels of `out`.
    pub fn render(
        &mut self,
        synth: &LiveSynth,
        sample_rate: f32,
        pitch: f32,
        out: &mut [(f32, f32)],
    ) {
        let target: [f32; param::COUNT] =
            std::array::from_fn(|i| f32::from_bits(synth.params[i].load(Ordering::Relaxed)));
        if !self.primed {
            self.cur = target;
            self.primed = true;
            self.lfo_to = self.white();
        }
        let glide = target[param::GLIDE];
        // One pole towards the knob: 63% of the way in `glide` seconds.
        let k = if glide * sample_rate <= 1.0 {
            1.0
        } else {
            1.0 - (-1.0 / (glide * sample_rate)).exp()
        };
        let nyquist = 0.45 * sample_rate;
        for o in out.iter_mut() {
            for i in 0..param::GLIDE {
                self.cur[i] += (target[i] - self.cur[i]) * k;
            }
            // The LFO, -1..1.
            self.lfo_phase += self.cur[param::LFO_RATE] / sample_rate;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= self.lfo_phase.floor();
                self.lfo_from = self.lfo_to;
                self.lfo_to = self.white();
            }
            let lfo = match synth.lfo_shape {
                LfoShape::Sine => (std::f32::consts::TAU * self.lfo_phase).sin(),
                LfoShape::Random => {
                    let t = self.lfo_phase;
                    let s = t * t * (3.0 - 2.0 * t);
                    self.lfo_from + (self.lfo_to - self.lfo_from) * s
                }
            };
            // The source: the oscillator beside its share of noise.
            let step = (self.cur[param::FREQUENCY] * pitch / sample_rate).clamp(0.0, 0.45);
            self.phase += step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let p = self.phase;
            let tone = match synth.wave {
                Wave::Sine => (std::f32::consts::TAU * p).sin(),
                Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
                Wave::Saw => 2.0 * p - 1.0 - blep(p, step),
                Wave::Square => {
                    let raw = if p < 0.5 { 1.0 } else { -1.0 };
                    raw + blep(p, step) - blep((p + 0.5).fract(), step)
                }
                Wave::Noise => 0.0,
            };
            let noise = if synth.wave == Wave::Noise {
                1.0
            } else {
                self.cur[param::NOISE]
            };
            let x = tone * (1.0 - noise) + self.white() * noise;
            // The filter (Cytomic's trapezoidal state-variable filter:
            // stable to Nyquist, so the LFO may sweep it freely).
            if self.until_filter == 0 {
                self.until_filter = FILTER_RUN;
                let octaves = lfo * self.cur[param::LFO_CUTOFF];
                let cutoff = (self.cur[param::CUTOFF] * octaves.exp2()).clamp(20.0, nyquist);
                self.g = (std::f32::consts::PI * cutoff / sample_rate).tan();
                self.damp = 1.0 / self.cur[param::RESONANCE].max(0.5);
            }
            self.until_filter -= 1;
            let (g, damp) = (self.g, self.damp);
            let a1 = 1.0 / (1.0 + g * (g + damp));
            let a2 = g * a1;
            let a3 = g * a2;
            let v3 = x - self.ic2;
            let v1 = a1 * self.ic1 + a2 * v3;
            let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
            self.ic1 = 2.0 * v1 - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;
            let y = match synth.filter {
                Filter::Lowpass => v2,
                Filter::Bandpass => v1 * damp,
                Filter::Highpass => x - damp * v1 - v2,
            };
            // The LFO's trough lowers the level by its depth.
            let level = 1.0 - self.cur[param::LFO_GAIN] * (0.5 - 0.5 * lfo);
            let s = y * level * LEVEL;
            *o = (s, s);
        }
    }
}

/// The polynomial band-limited step at phase `t` of an oscillator moving
/// `dt` a frame: what a saw's or a square's edge is rounded by.
#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let u = t / dt;
        u + u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        u * u + u + u + 1.0
    } else {
        0.0
    }
}
