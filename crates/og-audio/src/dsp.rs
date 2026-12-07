//! The mixer's signal processing: filters, dynamics and the reverb. Plain
//! f32 arithmetic with coefficients computed when a parameter changes, so a
//! given command stream renders the same samples every run on a host.
#![allow(clippy::disallowed_methods)]

use std::f32::consts::PI;

/// The cutoffs a filter accepts, in Hz.
pub const MIN_CUTOFF: f32 = 20.0;
pub const MAX_CUTOFF: f32 = 20_000.0;

/// Flushes non-finite values (`NaN`/`±Inf`) and subnormal floats (`|x| < 1e-20`)
/// to `0.0` so IIR/reverb feedback loops neither latch permanently onto `NaN` nor
/// trigger x86_64 denormal CPU spikes on decaying silence.
#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

fn clamp_cutoff(hz: f32, rate: f32) -> f32 {
    hz.clamp(MIN_CUTOFF, MAX_CUTOFF.min(rate * 0.45))
}

/// A one-pole low-pass per channel (6 dB/octave): a voice's distance,
/// occlusion and `lowpass` filter. Its coefficient glides over a ramp, so a
/// cutoff change does not click.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePole {
    a: f32,
    target: f32,
    step: f32,
    ramp: u32,
    zl: f32,
    zr: f32,
    on: bool,
}

/// The one-pole coefficient of a cutoff (1: open).
pub fn one_pole_coefficient(cutoff: f32, rate: f32) -> f32 {
    if cutoff <= 0.0 {
        return 1.0;
    }
    1.0 - (-2.0 * PI * clamp_cutoff(cutoff, rate) / rate).exp()
}

impl OnePole {
    /// Sets the cutoff (0: open), gliding over `ramp` frames.
    pub fn set(&mut self, cutoff: f32, rate: f32, ramp: u32) {
        let a = one_pole_coefficient(cutoff, rate);
        if !self.on {
            if a >= 1.0 {
                return;
            }
            // Opening from bypass: start from the open coefficient.
            self.on = true;
            self.a = 1.0;
        }
        self.target = a;
        if ramp == 0 {
            self.a = a;
            self.ramp = 0;
        } else {
            self.ramp = ramp;
            self.step = (a - self.a) / ramp as f32;
        }
    }

    /// Whether it filters (else it passes its input through).
    #[inline]
    pub fn on(&self) -> bool {
        self.on
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.on {
            return (l, r);
        }
        if self.ramp > 0 {
            self.a += self.step;
            self.ramp -= 1;
            if self.ramp == 0 {
                self.a = self.target;
            }
        }
        let l = flush_denormal(l);
        let r = flush_denormal(r);
        self.zl = flush_denormal(self.zl + self.a * (l - self.zl));
        self.zr = flush_denormal(self.zr + self.a * (r - self.zr));
        (self.zl, self.zr)
    }
}

/// An RBJ biquad, stereo (12 dB/octave, Q 0.707): a bus's low- and
/// high-pass inserts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    l: [f32; 4],
    r: [f32; 4],
    on: bool,
}

impl Biquad {
    /// A low-pass (`high` false) or high-pass at `cutoff` Hz; 0 bypasses.
    pub fn set(&mut self, cutoff: f32, high: bool, rate: f32) {
        if cutoff <= 0.0 {
            self.on = false;
            self.l = [0.0; 4];
            self.r = [0.0; 4];
            return;
        }
        let w = 2.0 * PI * clamp_cutoff(cutoff, rate) / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high {
            ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0)
        } else {
            ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0)
        };
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [(-2.0 * c) / a0, (1.0 - alpha) / a0];
        self.on = true;
    }

    #[inline]
    fn run(b: &[f32; 3], a: &[f32; 2], z: &mut [f32; 4], x: f32) -> f32 {
        // z: x1, x2, y1, y2
        let x = flush_denormal(x);
        let y = flush_denormal(b[0] * x + b[1] * z[0] + b[2] * z[1] - a[0] * z[2] - a[1] * z[3]);
        z[1] = z[0];
        z[0] = x;
        z[3] = z[2];
        z[2] = y;
        y
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.on {
            return (l, r);
        }
        (
            Self::run(&self.b, &self.a, &mut self.l, l),
            Self::run(&self.b, &self.a, &mut self.r, r),
        )
    }
}

/// The shapes of an equaliser band ([`Biquad::set_band`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    /// A low shelf (RBJ, slope 1): gain below the corner.
    LowShelf,
    /// A peak or notch (RBJ peaking EQ) of a given Q at the centre.
    Peak,
    /// A high shelf (RBJ, slope 1): gain above the corner.
    HighShelf,
}

impl Biquad {
    /// An equaliser band (Robert Bristow-Johnson's cookbook): `gain_db` at
    /// `freq` Hz (a shelf's corner, a peak's centre, with `q` for a peak);
    /// 0 dB bypasses.
    pub fn set_band(&mut self, band: Band, freq: f32, gain_db: f32, q: f32, rate: f32) {
        if gain_db == 0.0 || freq <= 0.0 {
            self.on = false;
            self.l = [0.0; 4];
            self.r = [0.0; 4];
            return;
        }
        let a = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * PI * clamp_cutoff(freq, rate) / rate;
        let (s, c) = w.sin_cos();
        let (b0, b1, b2, a0, a1, a2) = match band {
            Band::Peak => {
                let alpha = s / (2.0 * q.max(0.05));
                (
                    1.0 + alpha * a,
                    -2.0 * c,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * c,
                    1.0 - alpha / a,
                )
            }
            Band::LowShelf | Band::HighShelf => {
                // Slope S = 1: alpha = sin(w)/2 * sqrt(2).
                let alpha = s / 2.0 * std::f32::consts::SQRT_2;
                let k = 2.0 * a.sqrt() * alpha;
                if band == Band::LowShelf {
                    (
                        a * ((a + 1.0) - (a - 1.0) * c + k),
                        2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                        a * ((a + 1.0) - (a - 1.0) * c - k),
                        (a + 1.0) + (a - 1.0) * c + k,
                        -2.0 * ((a - 1.0) + (a + 1.0) * c),
                        (a + 1.0) + (a - 1.0) * c - k,
                    )
                } else {
                    (
                        a * ((a + 1.0) + (a - 1.0) * c + k),
                        -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                        a * ((a + 1.0) + (a - 1.0) * c - k),
                        (a + 1.0) - (a - 1.0) * c + k,
                        2.0 * ((a - 1.0) - (a + 1.0) * c),
                        (a + 1.0) - (a - 1.0) * c - k,
                    )
                }
            }
        };
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
        self.on = true;
    }

    /// Whether it filters (else it passes its input through).
    pub fn on(&self) -> bool {
        self.on
    }
}

/// A stereo echo: each frame adds `mix` × what went in `frames` ago, and
/// what goes in is the input plus `feedback` × that echo. With feedback 0
/// the output is `x[n] + mix·x[n − frames]`.
#[derive(Clone, Debug, Default)]
pub struct Delay {
    buf: Vec<[f32; 2]>,
    at: usize,
    feedback: f32,
    mix: f32,
}

impl Delay {
    /// `seconds` of delay (0: off; at most 2 s), its feedback and mix.
    pub fn set(&mut self, seconds: f32, feedback: f32, mix: f32, rate: f32) {
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let frames = (seconds * rate).round() as usize;
        if frames != self.buf.len() {
            self.buf = vec![[0.0; 2]; frames];
            self.at = 0;
        }
        self.feedback = if feedback.is_finite() {
            feedback.clamp(0.0, 0.95)
        } else {
            0.0
        };
        self.mix = if mix.is_finite() {
            mix.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn on(&self) -> bool {
        !self.buf.is_empty() && self.mix > 0.0
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.buf.is_empty() {
            return (l, r);
        }
        let l = flush_denormal(l);
        let r = flush_denormal(r);
        let [wl, wr] = self.buf[self.at];
        self.buf[self.at] = [
            flush_denormal(l + self.feedback * wl),
            flush_denormal(r + self.feedback * wr),
        ];
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
        (
            flush_denormal(l + self.mix * wl),
            flush_denormal(r + self.mix * wr),
        )
    }
}

/// A tanh waveshaper: `y = tanh(k·x) / tanh(k)` with `k = 1 + 19·amount`,
/// mixed with the clean signal by `mix`. Amount 0 bypasses.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    k: f32,
    norm: f32,
    mix: f32,
}

impl Drive {
    pub fn set(&mut self, amount: f32, mix: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if amount <= 0.0 {
            self.k = 0.0;
            return;
        }
        self.k = 1.0 + 19.0 * amount;
        self.norm = 1.0 / self.k.tanh();
        self.mix = if mix.is_finite() {
            mix.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn on(&self) -> bool {
        self.k > 0.0
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.k <= 0.0 {
            return (l, r);
        }
        let shape = |x: f32| {
            let x = flush_denormal(x);
            flush_denormal(x + ((self.k * x).tanh() * self.norm - x) * self.mix)
        };
        (shape(l), shape(r))
    }
}

/// A smoothing coefficient for a time constant in seconds.
pub fn time_coefficient(seconds: f32, rate: f32) -> f32 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * rate)).exp()
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn gain_to_db(g: f32) -> f32 {
    20.0 * g.max(1e-9).log10()
}

/// A stereo-linked feed-forward compressor: a peak detector with attack and
/// release, a hard knee at `threshold` dB with `ratio`, then `makeup` dB.
#[derive(Clone, Copy, Debug)]
pub struct Compressor {
    pub threshold: f32,
    pub ratio: f32,
    attack: f32,
    release: f32,
    makeup: f32,
    env: f32,
    on: bool,
    /// The gain reduction of the last frame, in dB (≤ 0).
    pub reduction: f32,
}

impl Default for Compressor {
    fn default() -> Self {
        Compressor {
            threshold: 0.0,
            ratio: 4.0,
            attack: 0.0,
            release: 0.0,
            makeup: 1.0,
            env: 0.0,
            on: false,
            reduction: 0.0,
        }
    }
}

impl Compressor {
    /// Threshold 0 dB or above turns it off.
    pub fn set(
        &mut self,
        threshold: f32,
        ratio: f32,
        attack: f32,
        release: f32,
        makeup: f32,
        rate: f32,
    ) {
        self.on = threshold.is_finite() && threshold < 0.0;
        self.threshold = if threshold.is_finite() {
            threshold.clamp(-120.0, 0.0)
        } else {
            0.0
        };
        self.ratio = if ratio.is_finite() {
            ratio.clamp(1.0, 100.0)
        } else {
            1.0
        };
        let attack = if attack.is_finite() {
            attack.clamp(0.0005, 10.0)
        } else {
            0.0005
        };
        let release = if release.is_finite() {
            release.clamp(0.005, 10.0)
        } else {
            0.005
        };
        let makeup = if makeup.is_finite() {
            makeup.clamp(-60.0, 60.0)
        } else {
            0.0
        };
        self.attack = time_coefficient(attack, rate);
        self.release = time_coefficient(release, rate);
        self.makeup = db_to_gain(makeup);
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.on {
            return (l, r);
        }
        let l = flush_denormal(l);
        let r = flush_denormal(r);
        let peak = l.abs().max(r.abs());
        let k = if peak > self.env {
            self.attack
        } else {
            self.release
        };
        self.env = flush_denormal(peak + (self.env - peak) * k);
        let level = gain_to_db(self.env);
        let over = level - self.threshold;
        let reduction = if over > 0.0 {
            -over * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        };
        self.reduction = flush_denormal(reduction);
        let g = flush_denormal(db_to_gain(self.reduction) * self.makeup);
        (flush_denormal(l * g), flush_denormal(r * g))
    }
}

/// A side-chain ducker: while the key bus is above `threshold` dB the bus
/// is turned down by `depth` dB, easing in over `attack` and out over
/// `release` seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ducker {
    pub key: Option<usize>,
    threshold: f32,
    depth: f32,
    attack: f32,
    release: f32,
    env: f32,
    gain: f32,
}

impl Ducker {
    pub fn set(
        &mut self,
        key: Option<usize>,
        threshold: f32,
        depth: f32,
        attack: f32,
        release: f32,
        rate: f32,
    ) {
        self.key = key;
        self.threshold = db_to_gain(threshold);
        self.depth = db_to_gain(-depth.abs());
        self.attack = time_coefficient(attack.max(0.001), rate);
        self.release = time_coefficient(release.max(0.005), rate);
        if self.gain == 0.0 {
            self.gain = 1.0;
        }
    }

    /// The gain for this frame given the key's peak.
    #[inline]
    pub fn gain(&mut self, key_peak: f32) -> f32 {
        // A 10 ms peak follower on the key.
        self.env = if key_peak > self.env {
            key_peak
        } else {
            self.env * 0.9995
        };
        let target = if self.env > self.threshold {
            self.depth
        } else {
            1.0
        };
        let k = if target < self.gain {
            self.attack
        } else {
            self.release
        };
        self.gain = target + (self.gain - target) * k;
        self.gain
    }

    pub fn current(&self) -> f32 {
        if self.gain == 0.0 { 1.0 } else { self.gain }
    }
}

const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
const SPREAD: usize = 23;

#[derive(Clone, Debug)]
struct Comb {
    buf: Vec<f32>,
    at: usize,
    store: f32,
}

impl Comb {
    #[inline]
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let x = flush_denormal(x);
        let y = flush_denormal(self.buf[self.at]);
        self.store = flush_denormal(y * (1.0 - damp) + self.store * damp);
        self.buf[self.at] = flush_denormal(x + self.store * feedback);
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
        y
    }
}

#[derive(Clone, Debug)]
struct Allpass {
    buf: Vec<f32>,
    at: usize,
}

impl Allpass {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let x = flush_denormal(x);
        let b = flush_denormal(self.buf[self.at]);
        let y = flush_denormal(-x + b);
        self.buf[self.at] = flush_denormal(x + b * 0.5);
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
        y
    }
}

/// A Schroeder–Moorer reverb (the Freeverb tunings, scaled to the rate):
/// eight damped combs and four all-passes per channel, the right channel's
/// lines 23 samples longer. The buses' reverb sends feed it; its wet output
/// returns into master.
#[derive(Clone, Debug)]
pub struct Reverb {
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
    feedback: f32,
    damp: f32,
    /// Frames of silence fed since the last input (the tail is skipped once it has died).
    quiet: u32,
    tail: u32,
}

impl Reverb {
    pub fn new(rate: u32) -> Reverb {
        let scale = rate as f32 / 44_100.0;
        let len = |n: usize, ch: usize| (((n + ch * SPREAD) as f32 * scale) as usize).max(1);
        let combs = [0, 1].map(|ch| {
            COMBS
                .iter()
                .map(|&n| Comb {
                    buf: vec![0.0; len(n, ch)],
                    at: 0,
                    store: 0.0,
                })
                .collect()
        });
        let allpasses = [0, 1].map(|ch| {
            ALLPASSES
                .iter()
                .map(|&n| Allpass {
                    buf: vec![0.0; len(n, ch)],
                    at: 0,
                })
                .collect()
        });
        let mut r = Reverb {
            combs,
            allpasses,
            feedback: 0.0,
            damp: 0.0,
            quiet: u32::MAX,
            tail: rate * 8,
        };
        r.set(0.6, 0.4);
        r
    }

    /// Room size and damping, 0..1 each.
    pub fn set(&mut self, room: f32, damping: f32) {
        self.feedback = 0.7 + 0.28 * room.clamp(0.0, 1.0);
        self.damp = 0.4 * damping.clamp(0.0, 1.0);
    }

    /// Adds the wet signal of `input` (interleaved stereo) into `out`.
    pub fn process_add(&mut self, input: &[f32], out: &mut [f32]) {
        for (i, o) in input
            .as_chunks::<2>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<2>().0.iter_mut())
        {
            if i[0] != 0.0 || i[1] != 0.0 {
                self.quiet = 0;
            } else if self.quiet >= self.tail {
                continue;
            } else {
                self.quiet += 1;
            }
            let x = (i[0] + i[1]) * 0.015;
            for ((combs, allpasses), o) in self
                .combs
                .iter_mut()
                .zip(&mut self.allpasses)
                .zip(o.iter_mut())
            {
                let mut acc = 0.0;
                for c in combs {
                    acc += c.process(x, self.feedback, self.damp);
                }
                for a in allpasses {
                    acc = a.process(acc);
                }
                *o += acc;
            }
        }
    }
}

/// The head's radius the HRTF model assumes, metres (Brown and Duda's
/// average adult head).
pub const HEAD_RADIUS: f32 = 0.0875;
/// The speed of sound inside the head model, m/s.
pub const HEAD_SPEED_OF_SOUND: f32 = 343.0;
/// Brown and Duda's head-shadow constants: the shadowed ear's zero falls to
/// `ALPHA_MIN` at `THETA_MIN` from the ear's axis (150°).
const ALPHA_MIN: f32 = 0.1;
const THETA_MIN: f32 = 5.0 * PI / 6.0;
/// Frames of the HRTF's delay line (a power of two): the farthest ear's
/// delay, (a/c)(1 + π/2) = 0.66 ms, is 126 frames at 192 kHz.
const HRTF_LINE: usize = 128;

/// The HRTF panner of one voice, for headphones: Brown and Duda's
/// spherical-head model ("A Structural Model for Binaural Sound Synthesis",
/// IEEE Trans. Speech and Audio Processing 6(5), 1998), its head part. For
/// each ear, with θ the angle between the source's direction and the ear's
/// axis (the listener's ±X):
///
/// - **ITD** (Woodworth's formula, offset so the near ear has none):
///   `(a/c)(1 − cos θ)` for θ < π/2, `(a/c)(1 + θ − π/2)` past it, read
///   from a delay line with linear interpolation;
/// - **head shadow** (ILD): the one-pole, one-zero filter
///   `H(s) = (1 + α(θ)·s/2ω₀) / (1 + s/2ω₀)`, `ω₀ = c/a`,
///   `α(θ) = (1 + α_min/2) + (1 − α_min/2)·cos(θ/θ_min·π)` with α_min 0.1
///   and θ_min 150°, by the bilinear transform: flat at low frequencies, up
///   to +6 dB above about 1 kHz at the near ear, down to −20 dB at the far
///   one (with the bright spot behind the head).
///
/// The pinna and shoulder echoes of the paper are not modelled, so a source
/// moves between the ears convincingly but front and back, and up and down,
/// are not told apart (as with the stereo panner). The output is scaled by
/// √½ so a centred source carries the low-frequency power of the
/// equal-power panner's. Coefficients and delays glide linearly over the
/// ramp a direction change asks for; the angle is og-core's deterministic
/// `atan2` and `cos`, the rest plain f32 arithmetic.
#[derive(Clone, Debug)]
pub struct Hrtf {
    line: [f32; HRTF_LINE],
    at: usize,
    /// Per ear (left, right): the delay in frames, the zero's b0 and b1,
    /// and their targets and per-frame steps.
    delay: [f32; 2],
    b0: [f32; 2],
    b1: [f32; 2],
    delay_to: [f32; 2],
    b0_to: [f32; 2],
    b1_to: [f32; 2],
    delay_step: [f32; 2],
    b0_step: [f32; 2],
    b1_step: [f32; 2],
    ramp: u32,
    a1: f32,
    /// Filter state per ear: the last input and output.
    x1: [f32; 2],
    y1: [f32; 2],
    /// 2·rate·τ of the bilinear transform (`rate · a / c`).
    k: f32,
    rate: f32,
}

impl Hrtf {
    /// A panner at `rate`, looking straight ahead until `set`.
    pub fn new(rate: f32) -> Hrtf {
        let k = rate * HEAD_RADIUS / HEAD_SPEED_OF_SOUND;
        let mut h = Hrtf {
            line: [0.0; HRTF_LINE],
            at: 0,
            delay: [0.0; 2],
            b0: [1.0; 2],
            b1: [0.0; 2],
            delay_to: [0.0; 2],
            b0_to: [1.0; 2],
            b1_to: [0.0; 2],
            delay_step: [0.0; 2],
            b0_step: [0.0; 2],
            b1_step: [0.0; 2],
            ramp: 0,
            a1: (1.0 - k) / (1.0 + k),
            x1: [0.0; 2],
            y1: [0.0; 2],
            k,
            rate,
        };
        h.set([0.0, 0.0, -1.0], 0);
        h
    }

    /// One ear's (delay in frames, b0, b1) for a source in direction `dir`
    /// (listener frame, unit), the ear's axis being `side` (−1 left, 1 right).
    fn ear(&self, dir: [f32; 3], side: f32) -> (f32, f32, f32) {
        let c = (dir[0] * side).clamp(-1.0, 1.0);
        let theta = og_core::math::atan2((1.0 - c * c).max(0.0).sqrt(), c);
        let alpha = (1.0 + ALPHA_MIN * 0.5)
            + (1.0 - ALPHA_MIN * 0.5) * og_core::math::cos(theta / THETA_MIN * PI);
        let seconds = if theta < PI * 0.5 {
            (HEAD_RADIUS / HEAD_SPEED_OF_SOUND) * (1.0 - c)
        } else {
            (HEAD_RADIUS / HEAD_SPEED_OF_SOUND) * (1.0 + theta - PI * 0.5)
        };
        let delay = (seconds * self.rate).clamp(0.0, (HRTF_LINE - 2) as f32);
        let norm = 1.0 / (1.0 + self.k);
        (
            delay,
            (1.0 + alpha * self.k) * norm,
            (1.0 - alpha * self.k) * norm,
        )
    }

    /// Points the panner at `dir` (the listener's frame: x right, y up, z
    /// behind; normalised here), gliding there over `ramp` frames (0: at once).
    pub fn set(&mut self, dir: [f32; 3], ramp: u32) {
        let n = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        let dir = if n > 1e-6 {
            [dir[0] / n, dir[1] / n, dir[2] / n]
        } else {
            [0.0, 0.0, -1.0]
        };
        for (e, side) in [(0, -1.0), (1, 1.0)] {
            let (d, b0, b1) = self.ear(dir, side);
            self.delay_to[e] = d;
            self.b0_to[e] = b0;
            self.b1_to[e] = b1;
            if ramp == 0 {
                self.delay[e] = d;
                self.b0[e] = b0;
                self.b1[e] = b1;
            } else {
                let r = ramp as f32;
                self.delay_step[e] = (d - self.delay[e]) / r;
                self.b0_step[e] = (b0 - self.b0[e]) / r;
                self.b1_step[e] = (b1 - self.b1[e]) / r;
            }
        }
        self.ramp = ramp;
    }

    /// One mono frame in, (left, right) out.
    #[inline]
    pub fn process(&mut self, x: f32) -> (f32, f32) {
        const MASK: usize = HRTF_LINE - 1;
        self.line[self.at] = x;
        if self.ramp > 0 {
            self.ramp -= 1;
            for e in 0..2 {
                if self.ramp == 0 {
                    self.delay[e] = self.delay_to[e];
                    self.b0[e] = self.b0_to[e];
                    self.b1[e] = self.b1_to[e];
                } else {
                    self.delay[e] += self.delay_step[e];
                    self.b0[e] += self.b0_step[e];
                    self.b1[e] += self.b1_step[e];
                }
            }
        }
        let mut out = [0.0f32; 2];
        for (e, o) in out.iter_mut().enumerate() {
            let d = self.delay[e];
            let i = d as usize;
            let f = d - i as f32;
            let s0 = self.line[(self.at + HRTF_LINE - i) & MASK];
            let s1 = self.line[(self.at + HRTF_LINE - i - 1) & MASK];
            let delayed = flush_denormal(s0 + (s1 - s0) * f);
            let y = flush_denormal(
                self.b0[e] * delayed + self.b1[e] * self.x1[e] - self.a1 * self.y1[e],
            );
            self.x1[e] = delayed;
            self.y1[e] = y;
            *o = y * std::f32::consts::FRAC_1_SQRT_2;
        }
        self.at = (self.at + 1) & MASK;
        (out[0], out[1])
    }
}

#[cfg(test)]
mod dsp_stability_tests {
    use super::*;

    #[test]
    fn filters_and_reverb_recover_from_nan_inf_and_denormals() {
        let mut op = OnePole::default();
        op.set(1000.0, 48_000.0, 0);
        assert_eq!(op.process(f32::NAN, f32::INFINITY), (0.0, 0.0));
        assert_eq!(op.process(1e-39, -1e-40), (0.0, 0.0));
        let (l, r) = op.process(1.0, 1.0);
        assert!(l.is_finite() && l > 0.0 && r.is_finite() && r > 0.0);

        let mut bq = Biquad::default();
        bq.set(1000.0, false, 48_000.0);
        assert_eq!(bq.process(f32::NAN, f32::NEG_INFINITY), (0.0, 0.0));
        assert_eq!(bq.process(1e-39, 1e-41), (0.0, 0.0));
        let (l, r) = bq.process(1.0, 1.0);
        assert!(l.is_finite() && r.is_finite());

        let mut rev = Reverb::new(48_000);
        rev.set(0.8, 0.5);
        let mut out = [0.0f32; 4096];
        let mut bad_in = vec![0.0f32; 4096];
        bad_in[0] = f32::NAN;
        bad_in[1] = f32::INFINITY;
        bad_in[2] = 1e-39;
        bad_in[3] = -1e-40;
        rev.process_add(&bad_in, &mut out);
        for &s in &out {
            assert!(s.is_finite());
            assert!(s == 0.0 || s.abs() >= 1e-20);
        }
    }
}
