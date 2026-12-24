//! Live synths (`og.audio.createLiveSynth`): a sound made as it plays, up to
//! [`MAX_LAYERS`] layers added up, each a source (an oscillator, noise, a row
//! of harmonics, bubbles) through a resonant filter, with an LFO on the
//! cutoff and the level. It is a sound in the bank like any other, so an
//! `og.AudioSource` plays it: placed, pitched and mixed as a recording is,
//! and never ending.
//!
//! The bank holds the patch, which never changes. Where its knobs
//! ([`knob`]) stand is world state (`system/synths.rs`): each tick glides
//! them and tells every voice (`Op::Synth`), which moves in a straight line
//! to the new value across the tick.
//!
//! What a voice plays is a function of the world's time, its voice id and
//! its knobs: noise, a random LFO's levels and bubbles are hashed from the
//! frame they fall on, never drawn from a running generator. A voice begun
//! in the middle, after a restore, plays on as the one before it. Only
//! arithmetic every host rounds alike is used, so native and web agree.

use crate::dsp::flush_denormal;
use og_core::math;

/// The most layers a live synth has.
pub const MAX_LAYERS: usize = 8;
/// The most harmonics a layer has.
pub const MAX_HARMONICS: usize = 32;
/// The most layers that sound at once, over all voices: past it voices are
/// culled as past `og.Audio.maxVoices`.
pub const MAX_SOUNDING_LAYERS: usize = 128;

/// The knobs a layer has: positions in its list.
pub mod knob {
    /// The layer's level.
    pub const VOLUME: usize = 0;
    /// The oscillator's pitch, the first harmonic's, the middle bubble's, Hz.
    pub const FREQUENCY: usize = 1;
    /// The filter's cutoff (a band-pass's centre), Hz.
    pub const CUTOFF: usize = 2;
    /// The filter's resonance, Q.
    pub const RESONANCE: usize = 3;
    /// The share of white noise beside the source, 0 to 1.
    pub const NOISE: usize = 4;
    /// The LFO's rate, Hz.
    pub const LFO_RATE: usize = 5;
    /// How far the LFO moves the cutoff either way, octaves.
    pub const LFO_CUTOFF: usize = 6;
    /// How far the LFO lowers the level at its trough, 0 to 1.
    pub const LFO_GAIN: usize = 7;
    /// The power of its number each harmonic is divided by.
    pub const TILT: usize = 8;
    /// Bubbles a second.
    pub const RATE: usize = 9;
    /// How far a bubble's pitch lies from the middle at most, octaves.
    pub const SPREAD: usize = 10;
    /// How much a bubble's pitch rises as it rings.
    pub const RISE: usize = 11;
    /// The knobs there are.
    pub const COUNT: usize = 12;
    /// Each knob's least and greatest value.
    pub const RANGE: [(f32, f32); COUNT] = [
        (0.0, 4.0),
        (1.0, 20_000.0),
        (20.0, 20_000.0),
        (0.5, 20.0),
        (0.0, 1.0),
        (0.0, 400.0),
        (0.0, 4.0),
        (0.0, 1.0),
        (0.0, 4.0),
        (0.0, super::MAX_RATE),
        (0.0, 4.0),
        (0.0, 1.0),
    ];
    /// Not a knob: what `Op::Synth` names the LFO's phase by.
    pub const LFO_PHASE: usize = COUNT;
}

/// The longest a turned knob glides over, seconds.
pub const MAX_GLIDE: f32 = 5.0;

/// What a layer's filter shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Sine,
    Triangle,
    Saw,
    Square,
    Noise,
    /// Sines at whole multiples of the frequency ([`Layer::harmonics`]).
    Harmonics,
    /// Short sines that ring and rise as bubbles in water do.
    Bubbles,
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

/// One layer of a patch: its fixed shape and where its knobs start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub source: Source,
    pub filter: Filter,
    pub lfo_shape: LfoShape,
    /// The level of each harmonic from the first; the rest are 0.
    pub harmonics: [f32; MAX_HARMONICS],
    /// The knobs, by [`knob`] position.
    pub knobs: [f32; knob::COUNT],
}

impl Default for Layer {
    fn default() -> Self {
        let mut harmonics = [0.0; MAX_HARMONICS];
        harmonics[0] = 1.0;
        Layer {
            source: Source::Sine,
            filter: Filter::Lowpass,
            lfo_shape: LfoShape::Sine,
            harmonics,
            knobs: [
                1.0, 220.0, 20_000.0, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 20.0, 1.0, 0.1,
            ],
        }
    }
}

/// A live synth as the bank holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveSynth {
    /// 1 to [`MAX_LAYERS`].
    pub layers: Vec<Layer>,
    /// The time a turned knob glides over, seconds.
    pub glide: f32,
}

impl Default for LiveSynth {
    fn default() -> Self {
        LiveSynth {
            layers: vec![Layer::default()],
            glide: 0.05,
        }
    }
}

/// `value` held to knob `i`'s range.
pub fn clamped(i: usize, value: f32) -> f32 {
    let (low, high) = knob::RANGE[i];
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        low
    }
}

/// Frames between two readings of the knobs, at frames of the world's time
/// divisible by it.
const RUN: usize = 16;

/// The level a full-scale layer plays at: room for a resonant peak under the
/// master limiter.
const LEVEL: f32 = 0.5;

/// The most bubbles a second. Time is cut into as many slots, each with one
/// bubble somewhere in it that is heard when the rate is above its own
/// threshold, so which are heard is known from the rate alone.
pub const MAX_RATE: f32 = 500.0;
/// The longest a bubble rings, seconds.
const RING: f32 = 0.1;
/// The bubbles that can ring at once: the slots [`RING`] spans, and the one
/// it begins in.
const RINGING: usize = 52;
/// The sizes a bubble comes in, across `spread`.
const SIZES: usize = 32;

/// 32 random bits for place `n` of stream `seed`.
#[inline]
fn hash(seed: u32, n: u64) -> u32 {
    let high = ((n >> 32) as u32).wrapping_mul(0x85eb_ca6b);
    let mut x = (n as u32).wrapping_mul(0x9e37_79b9) ^ high;
    x = x.wrapping_add(seed);
    x ^= x >> 16;
    x = x.wrapping_mul(0x21f0_aaad);
    x ^= x >> 15;
    x = x.wrapping_mul(0x735a_2d97);
    x ^ (x >> 15)
}

/// Bits as a number in 0..1.
#[inline]
fn unit(bits: u32) -> f32 {
    (bits >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// Uniform in -1..1.
#[inline]
fn white(seed: u32, n: u64) -> f32 {
    2.0 * unit(hash(seed, n)) - 1.0
}

/// The sine of `turns` whole turns, to 4e-6.
#[inline]
fn sine(turns: f32) -> f32 {
    let x = turns - (turns + 0.5).floor();
    let y = if x > 0.25 {
        0.5 - x
    } else if x < -0.25 {
        -0.5 - x
    } else {
        x
    };
    let z = y * y;
    y * (6.283_185_5 + z * (-41.341_7 + z * (81.605_25 + z * (-76.705_86 + z * 42.058_693))))
}

fn exp2(x: f32) -> f32 {
    math::exp(x * std::f32::consts::LN_2)
}

/// A ringing bubble where the last run of frames left it.
#[derive(Clone, Copy, Debug, Default)]
struct Ringing {
    /// 1 + its slot; 0 for none.
    slot: u64,
    phase: f32,
    level: f32,
}

/// One layer of one voice.
#[derive(Clone, Debug)]
pub(crate) struct LayerVoice {
    layer: Layer,
    seed: u32,
    /// The knobs as they stand, where they are going and how far they move
    /// a frame, for `left` more frames.
    cur: [f32; knob::COUNT],
    to: [f32; knob::COUNT],
    step: [f32; knob::COUNT],
    left: u32,
    phase: f32,
    /// The LFO's phase in whole periods since the synth was first used.
    lfo_phase: f64,
    ic1: f32,
    ic2: f32,
    /// As the last reading of the knobs left them.
    g: f32,
    damp: f32,
    turn: f32,
    noise: f32,
    /// The level now and how far it moves a frame.
    level: f32,
    level_step: f32,
    primed: bool,
    /// The harmonics' levels, tilted, or the bubbles' sizes, as ratios of
    /// the middle pitch; and the knob they were made for.
    table: [f32; MAX_HARMONICS],
    table_for: f32,
    bubbles: [Ringing; RINGING],
}

const _: () = assert!(SIZES == MAX_HARMONICS);

impl LayerVoice {
    /// A layer waiting in a mixer's pool.
    pub(crate) fn idle() -> LayerVoice {
        LayerVoice::new(&Layer::default(), 0, 0)
    }

    /// Layer `index` of voice `voice`, on the patch's own knobs.
    pub(crate) fn new(layer: &Layer, voice: u32, index: usize) -> LayerVoice {
        LayerVoice {
            layer: *layer,
            seed: hash(voice, index as u64 + 1),
            cur: layer.knobs,
            to: layer.knobs,
            step: [0.0; knob::COUNT],
            left: 0,
            phase: 0.0,
            lfo_phase: 0.0,
            ic1: 0.0,
            ic2: 0.0,
            g: 0.0,
            damp: 1.0,
            turn: 0.0,
            noise: 0.0,
            level: 0.0,
            level_step: 0.0,
            primed: false,
            table: [0.0; MAX_HARMONICS],
            table_for: f32::NAN,
            bubbles: [Ringing::default(); RINGING],
        }
    }

    /// Turns knob `i` to `value` in a straight line over `frames`; at once
    /// before the first of them is heard.
    fn turn(&mut self, i: usize, value: f32, frames: u32) {
        self.to[i] = value;
        if !self.primed || frames == 0 {
            self.cur[i] = value;
            self.step[i] = 0.0;
            return;
        }
        self.left = frames;
        for k in 0..knob::COUNT {
            self.step[k] = (self.to[k] - self.cur[k]) / frames as f32;
        }
    }

    /// Moves the knobs `frames` on.
    fn glide(&mut self, frames: u32) {
        if self.left == 0 {
            return;
        }
        if frames >= self.left {
            self.cur = self.to;
            self.left = 0;
        } else {
            for k in 0..knob::COUNT {
                self.cur[k] += self.step[k] * frames as f32;
            }
            self.left -= frames;
        }
    }

    /// The LFO, -1..1.
    fn lfo(&self) -> f32 {
        let whole = self.lfo_phase.floor();
        let t = (self.lfo_phase - whole) as f32;
        match self.layer.lfo_shape {
            LfoShape::Sine => sine(t),
            LfoShape::Random => {
                let at = |n: u64| white(self.seed ^ 0x5bd1_e995, n);
                let (from, to) = (at(whole as u64), at(whole as u64 + 1));
                from + (to - from) * math::smoothstep01(t)
            }
        }
    }

    /// Reads the knobs for the next `frames`, and moves them on.
    fn control(&mut self, rate: f32, pitch: f32, frames: usize) {
        // The level the LFO's trough lowers by its depth.
        let level = |s: &Self, lfo: f32| {
            s.cur[knob::VOLUME] * (1.0 - s.cur[knob::LFO_GAIN] * (0.5 - 0.5 * lfo)) * LEVEL
        };
        let lfo = self.lfo();
        if !self.primed {
            self.primed = true;
            self.level = level(self, lfo);
        }
        let octaves = lfo * self.cur[knob::LFO_CUTOFF];
        let cutoff = (self.cur[knob::CUTOFF] * exp2(octaves)).clamp(20.0, 0.45 * rate);
        let (sin, cos) = math::sin_cos(std::f32::consts::PI * cutoff / rate);
        self.g = sin / cos;
        self.damp = 1.0 / self.cur[knob::RESONANCE].max(0.5);
        self.turn = (self.cur[knob::FREQUENCY] * pitch / rate).clamp(0.0, 0.45);
        self.noise = match self.layer.source {
            Source::Noise => 1.0,
            _ => self.cur[knob::NOISE],
        };
        match self.layer.source {
            Source::Harmonics if self.table_for != self.cur[knob::TILT] => {
                self.table_for = self.cur[knob::TILT];
                for (n, t) in self.table.iter_mut().enumerate() {
                    *t = match self.layer.harmonics[n] {
                        0.0 => 0.0,
                        level => level * math::pow((n + 1) as f32, -self.table_for),
                    };
                }
            }
            Source::Bubbles if self.table_for != self.cur[knob::SPREAD] => {
                self.table_for = self.cur[knob::SPREAD];
                for (n, t) in self.table.iter_mut().enumerate() {
                    let off = 2.0 * n as f32 / (SIZES - 1) as f32 - 1.0;
                    *t = exp2(off * self.table_for);
                }
            }
            _ => {}
        }
        let was = self.cur[knob::LFO_RATE];
        self.glide(frames as u32);
        let mean = 0.5 * (was + self.cur[knob::LFO_RATE]);
        self.lfo_phase += f64::from(mean) * frames as f64 / f64::from(rate);
        let to = level(self, self.lfo());
        self.level_step = (to - self.level) / frames as f32;
    }

    /// Adds the bubbles of the run of frames that starts at `clock`: each
    /// frame a straight line between where its two ends put every bubble.
    fn bubble(&mut self, clock: u64, rate: f32, pitch: f32, out: &mut [f32]) {
        let slots = f64::from(MAX_RATE) / f64::from(rate);
        let end = clock + out.len() as u64;
        // The slots whose bubble could sound before `end`.
        let last = (end as f64 * slots) as u64;
        let first = last.saturating_sub(RINGING as u64 - 1);
        let (heard, rise) = (self.cur[knob::RATE], self.cur[knob::RISE]);
        let middle = self.cur[knob::FREQUENCY] * pitch;
        for slot in first..=last {
            let b = &mut self.bubbles[(slot % RINGING as u64) as usize];
            let bits = hash(self.seed ^ 0x27d4_eb2f, slot);
            // Heard while the rate is above its threshold, all of it once
            // the rate is one a second above.
            let share = (heard - unit(bits) * MAX_RATE).clamp(0.0, 1.0);
            if share == 0.0 && (b.slot != slot + 1 || b.level == 0.0) {
                b.slot = 0;
                continue;
            }
            let more = hash(self.seed ^ 0x1656_67b1, slot);
            let born = (slot as f64 + f64::from(unit(more))) / slots;
            let hz =
                (middle * self.table[(bits & (SIZES as u32 - 1)) as usize]).clamp(20.0, 0.4 * rate);
            // A bubble of radius 3/hz metres loses its ring to the water
            // and the sound it sends out: faster the smaller it is.
            let decay = 0.043 * hz + 0.0014 * hz * hz.sqrt();
            let loud = {
                let r = unit(more.wrapping_mul(0x9e37_79b9));
                0.2 + 0.8 * r * r
            };
            let at = |frame: u64| {
                let t = ((frame as f64 - born) / f64::from(rate)) as f32;
                if t <= 0.0 {
                    return (0.0, 0.0);
                }
                let fade = (1.0 - t / RING).max(0.0);
                let level = share * loud * math::exp(-decay * t) * fade;
                (hz * t * (1.0 + 0.5 * rise * decay * t), level)
            };
            if b.slot != slot + 1 {
                let (phase, level) = at(clock);
                *b = Ringing {
                    slot: slot + 1,
                    phase,
                    level,
                };
            }
            let (phase, level) = at(end);
            if level > 0.0 || b.level > 0.0 {
                let n = 1.0 / out.len() as f32;
                let (turn, fall) = ((phase - b.phase) * n, (level - b.level) * n);
                for (i, o) in out.iter_mut().enumerate() {
                    let i = i as f32;
                    *o += sine(b.phase + turn * i) * (b.level + fall * i);
                }
            }
            (b.phase, b.level) = (phase, level);
        }
    }

    /// Adds the next frames, at frame `clock` of the world's time, to `out`:
    /// at most a run, never past a run's end.
    fn render(&mut self, clock: u64, rate: f32, pitch: f32, out: &mut [f32]) {
        let mut x = [0.0f32; RUN];
        let x = &mut x[..out.len()];
        let step = self.turn;
        let mut phase = self.phase;
        let mut turn = || {
            phase += step;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            phase
        };
        match self.layer.source {
            Source::Noise => {}
            Source::Sine => x.iter_mut().for_each(|x| *x = sine(turn())),
            Source::Triangle => {
                (x.iter_mut()).for_each(|x| *x = 1.0 - 4.0 * (turn() - 0.5).abs());
            }
            Source::Saw => x.iter_mut().for_each(|x| {
                let p = turn();
                *x = 2.0 * p - 1.0 - blep(p, step);
            }),
            Source::Square => x.iter_mut().for_each(|x| {
                let p = turn();
                let half = if p < 0.5 { p + 0.5 } else { p - 0.5 };
                let raw = if p < 0.5 { 1.0 } else { -1.0 };
                *x = raw + blep(p, step) - blep(half, step);
            }),
            Source::Harmonics => {
                // Those near the end of hearing fade before they fold back.
                let mut level = self.table;
                let mut count = 0;
                for (n, l) in level.iter_mut().enumerate() {
                    *l *= ((0.45 - (n + 1) as f32 * step) * 20.0).clamp(0.0, 1.0);
                    if *l != 0.0 {
                        count = n + 1;
                    }
                }
                for x in x.iter_mut() {
                    let p = turn();
                    // sin(nt) = 2 cos(t) sin((n - 1)t) - sin((n - 2)t)
                    let (mut s, twice) = (sine(p), 2.0 * sine(p + 0.25));
                    let mut before = 0.0;
                    for l in &level[..count] {
                        *x += l * s;
                        (before, s) = (s, twice * s - before);
                    }
                }
            }
            Source::Bubbles => {}
        }
        self.phase = phase;
        if self.layer.source == Source::Bubbles {
            self.bubble(clock, rate, pitch, x);
        }
        if self.noise > 0.0 {
            for (i, x) in x.iter_mut().enumerate() {
                let hiss = white(self.seed, clock + i as u64);
                *x = *x * (1.0 - self.noise) + hiss * self.noise;
            }
        }
        // The filter (Cytomic's trapezoidal state-variable filter: stable to
        // Nyquist, so the LFO may sweep it freely).
        let (g, damp) = (self.g, self.damp);
        let a1 = 1.0 / (1.0 + g * (g + damp));
        let a2 = g * a1;
        let a3 = g * a2;
        for (o, &x) in out.iter_mut().zip(&*x) {
            let v3 = x - self.ic2;
            let v1 = a1 * self.ic1 + a2 * v3;
            let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
            self.ic1 = 2.0 * v1 - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;
            let y = match self.layer.filter {
                Filter::Lowpass => v2,
                Filter::Bandpass => v1 * damp,
                Filter::Highpass => x - damp * v1 - v2,
            };
            *o += y * self.level;
            self.level += self.level_step;
        }
        self.ic1 = flush_denormal(self.ic1);
        self.ic2 = flush_denormal(self.ic2);
    }
}

/// The layers of a mixer no voice plays. Boxed: a voice of a recording
/// carries only where they would be.
#[allow(clippy::vec_box)]
pub(crate) type LayerPool = Vec<Box<LayerVoice>>;

/// One voice of a live synth: its layers, from the mixer's pool, and the
/// frame of the world's time it is at.
#[derive(Debug, Default)]
pub(crate) struct SynthVoice {
    layers: [Option<Box<LayerVoice>>; MAX_LAYERS],
    clock: u64,
    fresh: bool,
}

impl SynthVoice {
    /// Starts voice `voice` of `synth` at frame `clock` of the world's time,
    /// on layers from `pool`: as many as the synth has must be there.
    pub(crate) fn start(
        &mut self,
        synth: &LiveSynth,
        voice: u32,
        clock: u64,
        pool: &mut LayerPool,
    ) {
        for (i, (own, layer)) in self.layers.iter_mut().zip(&synth.layers).enumerate() {
            *own = pool.pop().map(|mut l| {
                *l = LayerVoice::new(layer, voice, i);
                l
            });
        }
        self.clock = clock;
        self.fresh = true;
    }

    /// Gives its layers back to `pool`.
    pub(crate) fn stop(&mut self, pool: &mut LayerPool) {
        for l in &mut self.layers {
            if let Some(l) = l.take() {
                pool.push(l);
            }
        }
    }

    /// Turns knob `i` of layer `layer` ([`LayerVoice::turn`]).
    pub(crate) fn turn(&mut self, layer: usize, i: usize, value: f32, frames: u32) {
        if let Some(Some(l)) = self.layers.get_mut(layer)
            && i < knob::COUNT
        {
            l.turn(i, value, frames);
        }
    }

    /// Puts the LFO of layer `layer` at `phase`, unless it is heard already.
    pub(crate) fn lfo(&mut self, layer: usize, phase: f64) {
        if let Some(Some(l)) = self.layers.get_mut(layer)
            && !l.primed
        {
            l.lfo_phase = phase.max(0.0);
        }
    }

    /// The next frames at `rate` a second, into both channels of `out`: its
    /// pitches at `pitch` times theirs. No allocation, no lock.
    pub(crate) fn render(&mut self, rate: f32, pitch: f32, out: &mut [(f32, f32)]) {
        let mut done = 0;
        while done < out.len() {
            let into = (self.clock % RUN as u64) as usize;
            let n = (RUN - into).min(out.len() - done);
            let mut sum = [0.0f32; RUN];
            for l in self.layers.iter_mut().flatten() {
                if into == 0 || self.fresh {
                    l.control(rate, pitch, RUN - into);
                }
                l.render(self.clock, rate, pitch, &mut sum[..n]);
            }
            self.fresh = false;
            for (o, s) in out[done..done + n].iter_mut().zip(sum) {
                *o = (s, s);
            }
            self.clock += n as u64;
            done += n;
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
