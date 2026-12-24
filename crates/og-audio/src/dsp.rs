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
pub(crate) fn flush_denormal(x: f32) -> f32 {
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
    len: usize,
    at: usize,
    feedback: f32,
    mix: f32,
}

impl Delay {
    /// Pre-allocates a delay buffer for up to `max_frames` frames so runtime
    /// `set` calls within capacity never allocate on the audio RT thread.
    pub fn with_capacity(max_frames: usize) -> Self {
        Delay {
            buf: vec![[0.0; 2]; max_frames],
            len: 0,
            at: 0,
            feedback: 0.0,
            mix: 0.0,
        }
    }

    /// `seconds` of delay (0: off; at most 2 s), its feedback and mix.
    /// Changing the delay time keeps existing ring contents intact (no zeroing
    /// click) and never allocates on the RT thread when pre-allocated.
    pub fn set(&mut self, seconds: f32, feedback: f32, mix: f32, rate: f32) {
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let frames = (seconds * rate).round() as usize;
        if frames == 0 {
            self.len = 0;
        } else if !self.buf.is_empty() {
            self.len = frames.min(self.buf.len());
            if self.at >= self.buf.len() {
                self.at = 0;
            }
        } else {
            // Only reached when constructed via `Default::default()` without pre-allocation.
            self.buf = vec![[0.0; 2]; frames];
            self.len = frames;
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
        self.len > 0 && self.mix > 0.0
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let cap = self.buf.len();
        if self.len == 0 || cap == 0 {
            return (l, r);
        }
        let l = flush_denormal(l);
        let r = flush_denormal(r);
        let read = if self.at >= self.len {
            self.at - self.len
        } else {
            self.at + cap - self.len
        };
        let [wl, wr] = self.buf[read];
        self.buf[self.at] = [
            flush_denormal(l + self.feedback * wl),
            flush_denormal(r + self.feedback * wr),
        ];
        self.at += 1;
        if self.at == cap {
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
    threshold_lin: f32,
    slope: f32,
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
            threshold_lin: 1.0,
            slope: 0.75,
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
        self.threshold_lin = db_to_gain(self.threshold);
        self.slope = 1.0 - 1.0 / self.ratio;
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
        if self.env <= self.threshold_lin {
            self.reduction = 0.0;
            let g = self.makeup;
            return (flush_denormal(l * g), flush_denormal(r * g));
        }
        let level = gain_to_db(self.env);
        let over = level - self.threshold;
        let reduction = if over > 0.0 { -over * self.slope } else { 0.0 };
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
    env_release: f32,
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
        self.env_release = time_coefficient(0.010, rate);
        if self.gain == 0.0 {
            self.gain = 1.0;
        }
    }

    /// The gain for this frame given the key's peak.
    #[inline]
    pub fn gain(&mut self, key_peak: f32) -> f32 {
        // Sample-rate-independent 10 ms peak follower on the key.
        let env_k = if self.env_release > 0.0 {
            self.env_release
        } else {
            0.9995
        };
        self.env = flush_denormal(if key_peak > self.env {
            key_peak
        } else {
            self.env * env_k
        });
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
        self.gain = flush_denormal(target + (self.gain - target) * k);
        self.gain
    }

    pub fn current(&self) -> f32 {
        if self.gain == 0.0 { 1.0 } else { self.gain }
    }
}

/// Coprime 8-channel FDN delay lengths (in frames at 48 kHz) chosen for dense,
/// flutter-free modal spacing without metallic comb resonances.
const FDN_LENS_48K: [usize; 8] = [1487, 1699, 1933, 2179, 2447, 2741, 3067, 3433];
/// 6-tap stereo early reflection delays (milliseconds) and alternating polarity gains.
const ER_DELAYS_MS: [f32; 6] = [7.1, 11.3, 15.7, 19.9, 24.3, 30.7];
const ER_GAINS_L: [f32; 6] = [0.28, -0.14, 0.22, -0.10, 0.16, -0.08];
const ER_GAINS_R: [f32; 6] = [0.14, -0.26, 0.10, -0.20, 0.08, -0.15];
/// Unitary normalization `1 / sqrt(8)` for the 8×8 Walsh-Hadamard matrix.
const HADAMARD_8_NORM: f32 = 0.353_553_38;

#[derive(Clone, Debug)]
struct FdnLine {
    buf: Vec<f32>,
    at: usize,
    damp_state: f32,
}

impl FdnLine {
    fn new(len: usize) -> Self {
        FdnLine {
            buf: vec![0.0; len.max(1)],
            at: 0,
            damp_state: 0.0,
        }
    }

    #[inline]
    fn read(&self) -> f32 {
        flush_denormal(self.buf[self.at])
    }

    #[inline]
    fn write(&mut self, x: f32) {
        self.buf[self.at] = flush_denormal(x);
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
    }
}

/// Fast unitary 8×8 Walsh-Hadamard transform (`H_8 / sqrt(8)`): 3 butterfly stages,
/// orthogonal and energy-preserving (`||H x||_2 == ||x||_2`).
#[inline]
fn hadamard8(x: &mut [f32; 8]) {
    // Stage 1 (stride 1)
    for i in (0..8).step_by(2) {
        let (a, b) = (x[i], x[i + 1]);
        x[i] = a + b;
        x[i + 1] = a - b;
    }
    // Stage 2 (stride 2)
    for i in (0..8).step_by(4) {
        for j in 0..2 {
            let (a, b) = (x[i + j], x[i + j + 2]);
            x[i + j] = a + b;
            x[i + j + 2] = a - b;
        }
    }
    // Stage 3 (stride 4)
    for j in 0..4 {
        let (a, b) = (x[j], x[j + 4]);
        x[j] = (a + b) * HADAMARD_8_NORM;
        x[j + 4] = (a - b) * HADAMARD_8_NORM;
    }
}

/// True-stereo 8-channel unitary Hadamard Feedback Delay Network (FDN) reverb
/// with pre-delay and 6-tap stereo early reflections.
///
/// All buffers are pre-allocated in [`Reverb::new`] (zero RT allocations).
/// The unitary Hadamard feedback matrix with per-line damping and feedback
/// strictly `< 0.985` guarantees passive energy decay (`spectral radius < 1`)
/// with smooth, decorrelated stereo diffusion.
#[derive(Clone, Debug)]
pub struct Reverb {
    pre_delay: Vec<[f32; 2]>,
    pre_at: usize,
    er_buf: Vec<[f32; 2]>,
    er_at: usize,
    er_taps: [usize; 6],
    er_lp: [f32; 2],
    lines: [FdnLine; 8],
    feedback: f32,
    damp: f32,
    /// Frames of silence fed since the last input (the tail is skipped once it has died).
    quiet: u32,
    tail: u32,
}

impl Reverb {
    pub fn new(rate: u32) -> Reverb {
        let rate_f = rate.max(1) as f32;
        let scale = rate_f / 48_000.0;
        let pre_len = ((0.018 * rate_f).round() as usize).max(1);
        let er_taps = ER_DELAYS_MS.map(|ms| ((ms * 0.001 * rate_f).round() as usize).max(1));
        let er_len = er_taps.iter().copied().max().unwrap_or(1) + 2;
        let lines =
            FDN_LENS_48K.map(|n| FdnLine::new(((n as f32 * scale).round() as usize).max(1)));
        let mut r = Reverb {
            pre_delay: vec![[0.0; 2]; pre_len],
            pre_at: 0,
            er_buf: vec![[0.0; 2]; er_len],
            er_at: 0,
            er_taps,
            er_lp: [0.0; 2],
            lines,
            feedback: 0.0,
            damp: 0.0,
            quiet: u32::MAX,
            tail: rate.saturating_mul(8),
        };
        r.set(0.6, 0.4);
        r
    }

    /// Room size and damping, 0..1 each.
    pub fn set(&mut self, room: f32, damping: f32) {
        let room = if room.is_finite() {
            room.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let damping = if damping.is_finite() {
            damping.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Strictly < 0.985 so spectral radius < 1 even at room = 1.0.
        self.feedback = 0.68 + 0.28 * room;
        self.damp = 0.12 + 0.65 * damping;
    }

    /// Adds the true-stereo wet signal of `input` (interleaved stereo) into `out`.
    pub fn process_add(&mut self, input: &[f32], out: &mut [f32]) {
        let er_len = self.er_buf.len();
        let pre_len = self.pre_delay.len();
        let er_mix = 0.22f32;
        let late_scale = 0.14f32;
        let er_lp_a = 1.0 - self.damp * 0.5;

        for (i, o) in input
            .as_chunks::<2>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<2>().0.iter_mut())
        {
            let in_l = flush_denormal(i[0]);
            let in_r = flush_denormal(i[1]);
            if in_l != 0.0 || in_r != 0.0 {
                self.quiet = 0;
            } else if self.quiet >= self.tail {
                continue;
            } else {
                self.quiet += 1;
            }

            // 1. 6-tap stereo early reflections
            self.er_buf[self.er_at] = [in_l, in_r];
            let mut er_l = 0.0f32;
            let mut er_r = 0.0f32;
            for t in 0..6 {
                let idx = (self.er_at + er_len - self.er_taps[t]) % er_len;
                let [sl, sr] = self.er_buf[idx];
                er_l += sl * ER_GAINS_L[t] + sr * (ER_GAINS_L[t] * 0.35);
                er_r += sr * ER_GAINS_R[t] + sl * (ER_GAINS_R[t] * 0.35);
            }
            self.er_at += 1;
            if self.er_at == er_len {
                self.er_at = 0;
            }
            self.er_lp[0] = flush_denormal(self.er_lp[0] + er_lp_a * (er_l - self.er_lp[0]));
            self.er_lp[1] = flush_denormal(self.er_lp[1] + er_lp_a * (er_r - self.er_lp[1]));

            // 2. Pre-delay into 8-channel unitary Hadamard FDN
            let [pd_l, pd_r] = self.pre_delay[self.pre_at];
            self.pre_delay[self.pre_at] = [in_l, in_r];
            self.pre_at += 1;
            if self.pre_at == pre_len {
                self.pre_at = 0;
            }

            let mut taps = [0.0f32; 8];
            for (k, line) in self.lines.iter_mut().enumerate() {
                let raw = line.read();
                let damped = flush_denormal(raw * (1.0 - self.damp) + line.damp_state * self.damp);
                line.damp_state = damped;
                taps[k] = damped;
            }

            let mut mixed = taps;
            hadamard8(&mut mixed);

            // True-stereo injection: even channels from L, odd channels from R.
            let inj_l = flush_denormal(pd_l * 0.35);
            let inj_r = flush_denormal(pd_r * 0.35);
            for (k, line) in self.lines.iter_mut().enumerate() {
                let inj = if k & 1 == 0 { inj_l } else { inj_r };
                line.write(inj + mixed[k] * self.feedback);
            }

            // Decorrelated stereo tap-out
            let late_l = (taps[0] + taps[2] + taps[4] + taps[6] - taps[1] + taps[3] - taps[5]
                + taps[7])
                * late_scale;
            let late_r = (taps[1] + taps[3] + taps[5] + taps[7] + taps[0] - taps[2] + taps[4]
                - taps[6])
                * late_scale;

            o[0] = flush_denormal(o[0] + self.er_lp[0] * er_mix + late_l);
            o[1] = flush_denormal(o[1] + self.er_lp[1] * er_mix + late_r);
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
/// Frames of the HRTF's delay line (power of two): holds both the farthest ear's
/// ITD (0.66 ms) and the elevation-dependent torso reflection (up to 1.7 ms at 192 kHz = 326 frames).
const HRTF_LINE: usize = 512;

/// One mono direct-form-II transposed biquad section with coefficient ramping
/// for click-free, zero-allocation pinna filtering inside [`Hrtf`].
#[derive(Clone, Copy, Debug)]
struct MonoBiquad {
    b: [f32; 3],
    a: [f32; 2],
    b_to: [f32; 3],
    a_to: [f32; 2],
    b_step: [f32; 3],
    a_step: [f32; 2],
    s1: f32,
    s2: f32,
}

impl Default for MonoBiquad {
    fn default() -> Self {
        MonoBiquad {
            b: [1.0, 0.0, 0.0],
            a: [0.0, 0.0],
            b_to: [1.0, 0.0, 0.0],
            a_to: [0.0, 0.0],
            b_step: [0.0; 3],
            a_step: [0.0; 2],
            s1: 0.0,
            s2: 0.0,
        }
    }
}

impl MonoBiquad {
    fn peak_coeffs(freq: f32, gain_db: f32, q: f32, rate: f32) -> ([f32; 3], [f32; 2]) {
        if gain_db.abs() < 1e-4 || freq <= 0.0 || rate <= 0.0 {
            return ([1.0, 0.0, 0.0], [0.0, 0.0]);
        }
        let a = og_core::math::pow(10.0, gain_db / 40.0);
        let w = 2.0 * PI * clamp_cutoff(freq, rate) / rate;
        let (s, c) = og_core::math::sin_cos(w);
        let alpha = s / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / a;
        (
            [
                (1.0 + alpha * a) / a0,
                (-2.0 * c) / a0,
                (1.0 - alpha * a) / a0,
            ],
            [(-2.0 * c) / a0, (1.0 - alpha / a) / a0],
        )
    }

    fn high_shelf_coeffs(freq: f32, gain_db: f32, rate: f32) -> ([f32; 3], [f32; 2]) {
        if gain_db.abs() < 1e-4 || freq <= 0.0 || rate <= 0.0 {
            return ([1.0, 0.0, 0.0], [0.0, 0.0]);
        }
        let a = og_core::math::pow(10.0, gain_db / 40.0);
        let w = 2.0 * PI * clamp_cutoff(freq, rate) / rate;
        let (s, c) = og_core::math::sin_cos(w);
        let alpha = s * 0.5 * std::f32::consts::SQRT_2;
        let k = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * c + k;
        (
            [
                (a * ((a + 1.0) + (a - 1.0) * c + k)) / a0,
                (-2.0 * a * ((a - 1.0) + (a + 1.0) * c)) / a0,
                (a * ((a + 1.0) + (a - 1.0) * c - k)) / a0,
            ],
            [
                (2.0 * ((a - 1.0) - (a + 1.0) * c)) / a0,
                ((a + 1.0) - (a - 1.0) * c - k) / a0,
            ],
        )
    }

    fn set_target(&mut self, b: [f32; 3], a: [f32; 2], ramp: u32) {
        self.b_to = b;
        self.a_to = a;
        if ramp == 0 {
            self.b = b;
            self.a = a;
        } else {
            let r = ramp as f32;
            for k in 0..3 {
                self.b_step[k] = (b[k] - self.b[k]) / r;
            }
            for k in 0..2 {
                self.a_step[k] = (a[k] - self.a[k]) / r;
            }
        }
    }

    #[inline]
    fn step_ramp(&mut self, done: bool) {
        if done {
            self.b = self.b_to;
            self.a = self.a_to;
        } else {
            for k in 0..3 {
                self.b[k] += self.b_step[k];
            }
            for k in 0..2 {
                self.a[k] += self.a_step[k];
            }
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let x = flush_denormal(x);
        let y = flush_denormal(self.b[0] * x + self.s1);
        self.s1 = flush_denormal(self.b[1] * x - self.a[0] * y + self.s2);
        self.s2 = flush_denormal(self.b[2] * x - self.a[1] * y);
        y
    }
}

/// Full 3D binaural HRTF panner for headphones, implementing all three stages
/// of Brown & Duda's structural model ("A Structural Model for Binaural Sound
/// Synthesis", IEEE Trans. Speech and Audio Processing 6(5), 1998):
///
/// 1. **Spherical head**: Woodworth ITD delay line + Brown-Duda ILD head-shadow
///    one-pole/one-zero filter per ear;
/// 2. **Pinna spectral cues**: elevation-sweeping primary notch (N1, ~5.0–10.6 kHz)
///    plus front/back concha resonance & rear pinna high-frequency shadow;
/// 3. **Torso / shoulder reflection**: elevation-dependent delayed low-passed echo
///    (~0.7–1.7 ms) tapped from the shared delay line.
///
/// All transcendentals use `og_core::math` so Native and WASM32 produce
/// bit-identical audio hashes, and all state is inline (zero RT allocations).
#[derive(Clone, Debug)]
pub struct Hrtf {
    line: [f32; HRTF_LINE],
    at: usize,
    /// Per ear (left, right): ITD delay in frames, head-shadow b0/b1, and ramps.
    delay: [f32; 2],
    b0: [f32; 2],
    b1: [f32; 2],
    delay_to: [f32; 2],
    b0_to: [f32; 2],
    b1_to: [f32; 2],
    delay_step: [f32; 2],
    b0_step: [f32; 2],
    b1_step: [f32; 2],
    /// Per ear pinna filter cascade: [0] elevation notch N1, [1] front/back concha peak, [2] rear shadow shelf.
    pinna: [[MonoBiquad; 3]; 2],
    /// Torso reflection delay (frames) and gain + linear ramp + 1-pole ~1.8 kHz LPF state.
    torso_delay: f32,
    torso_delay_to: f32,
    torso_delay_step: f32,
    torso_gain: f32,
    torso_gain_to: f32,
    torso_gain_step: f32,
    torso_lp_a: f32,
    torso_lp_z: f32,
    ramp: u32,
    a1: f32,
    /// Head-shadow filter state per ear.
    x1: [f32; 2],
    y1: [f32; 2],
    /// 2·rate·τ of the bilinear transform (`rate · a / c`).
    k: f32,
    rate: f32,
}

impl Hrtf {
    /// A panner at `rate`, looking straight ahead until `set`.
    pub fn new(rate: f32) -> Hrtf {
        let rate = rate.max(1.0);
        let k = rate * HEAD_RADIUS / HEAD_SPEED_OF_SOUND;
        let torso_lp_a = 1.0 - og_core::math::exp(-2.0 * PI * clamp_cutoff(1800.0, rate) / rate);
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
            pinna: [[MonoBiquad::default(); 3]; 2],
            torso_delay: 0.0,
            torso_delay_to: 0.0,
            torso_delay_step: 0.0,
            torso_gain: 0.0,
            torso_gain_to: 0.0,
            torso_gain_step: 0.0,
            torso_lp_a,
            torso_lp_z: 0.0,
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
        let valid = dir[0].is_finite() && dir[1].is_finite() && dir[2].is_finite();
        let n = if valid {
            (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt()
        } else {
            0.0
        };
        let dir = if n > 1e-6 {
            [dir[0] / n, dir[1] / n, dir[2] / n]
        } else {
            [0.0, 0.0, -1.0]
        };

        // Elevation in [-pi/2, +pi/2], frontness in [-1, +1] (-Z is front).
        let horiz = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
        let elev = og_core::math::atan2(dir[1], horiz);
        let elev_norm = (elev / (PI * 0.5)).clamp(-1.0, 1.0);
        let front = (-dir[2]).clamp(-1.0, 1.0);

        // Pinna N1 notch sweeps monotonically from ~5.0 kHz (below) to ~10.6 kHz (above).
        let n1_freq = (7800.0 + 2800.0 * elev_norm).clamp(4200.0, (self.rate * 0.42).max(4200.0));
        // Concha peak at 4.2 kHz (+2 dB front, -5 dB back) + rear pinna shadow above 5.5 kHz.
        let concha_db = if front >= 0.0 {
            2.0 * front
        } else {
            5.0 * front
        };
        let rear_shadow_db = -4.0 * (-front).max(0.0);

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

            // Ipsilateral ear receives stronger pinna notch than contralateral shadowed ear.
            let ipsi = 0.65 + 0.35 * (dir[0] * side).clamp(-1.0, 1.0);
            let n1_db = -8.5 * ipsi.clamp(0.3, 1.0);
            let (nb, na) = MonoBiquad::peak_coeffs(n1_freq, n1_db, 3.0, self.rate);
            let (cb, ca) = MonoBiquad::peak_coeffs(4200.0, concha_db, 1.1, self.rate);
            let (sb, sa) = MonoBiquad::high_shelf_coeffs(5500.0, rear_shadow_db, self.rate);
            self.pinna[e][0].set_target(nb, na, ramp);
            self.pinna[e][1].set_target(cb, ca, ramp);
            self.pinna[e][2].set_target(sb, sa, ramp);
        }

        // Torso reflection: ~0.7 ms overhead to ~1.7 ms below, strongest near horizon/upper.
        let torso_sec = 0.0007 + 0.0005 * (1.0 - dir[1].clamp(-1.0, 1.0));
        let t_delay = (torso_sec * self.rate).clamp(1.0, (HRTF_LINE - 2) as f32);
        let t_gain = 0.16 * (0.5 + 0.5 * (1.0 - dir[1].abs()));
        self.torso_delay_to = t_delay;
        self.torso_gain_to = t_gain;
        if ramp == 0 {
            self.torso_delay = t_delay;
            self.torso_gain = t_gain;
        } else {
            let r = ramp as f32;
            self.torso_delay_step = (t_delay - self.torso_delay) / r;
            self.torso_gain_step = (t_gain - self.torso_gain) / r;
        }
        self.ramp = ramp;
    }

    /// One mono frame in, (left, right) out.
    #[inline]
    pub fn process(&mut self, x: f32) -> (f32, f32) {
        const MASK: usize = HRTF_LINE - 1;
        let x = flush_denormal(x);
        self.line[self.at] = x;
        if self.ramp > 0 {
            self.ramp -= 1;
            let done = self.ramp == 0;
            for e in 0..2 {
                if done {
                    self.delay[e] = self.delay_to[e];
                    self.b0[e] = self.b0_to[e];
                    self.b1[e] = self.b1_to[e];
                } else {
                    self.delay[e] += self.delay_step[e];
                    self.b0[e] += self.b0_step[e];
                    self.b1[e] += self.b1_step[e];
                }
                for stage in &mut self.pinna[e] {
                    stage.step_ramp(done);
                }
            }
            if done {
                self.torso_delay = self.torso_delay_to;
                self.torso_gain = self.torso_gain_to;
            } else {
                self.torso_delay += self.torso_delay_step;
                self.torso_gain += self.torso_gain_step;
            }
        }

        // Shared elevation-dependent torso reflection (tapped from delay line + 1.8 kHz LPF).
        let td = self.torso_delay;
        let ti = td as usize;
        let tf = td - ti as f32;
        let ts0 = self.line[(self.at + HRTF_LINE - ti) & MASK];
        let ts1 = self.line[(self.at + HRTF_LINE - ti - 1) & MASK];
        let torso_raw = flush_denormal(ts0 + (ts1 - ts0) * tf);
        self.torso_lp_z =
            flush_denormal(self.torso_lp_z + self.torso_lp_a * (torso_raw - self.torso_lp_z));
        let torso = flush_denormal(self.torso_lp_z * self.torso_gain);

        let mut out = [0.0f32; 2];
        for (e, o) in out.iter_mut().enumerate() {
            let d = self.delay[e];
            let i = d as usize;
            let f = d - i as f32;
            let s0 = self.line[(self.at + HRTF_LINE - i) & MASK];
            let s1 = self.line[(self.at + HRTF_LINE - i - 1) & MASK];
            let delayed = flush_denormal(s0 + (s1 - s0) * f);
            let head = flush_denormal(
                self.b0[e] * delayed + self.b1[e] * self.x1[e] - self.a1 * self.y1[e],
            );
            self.x1[e] = delayed;
            self.y1[e] = head;
            let mut y = head;
            for stage in &mut self.pinna[e] {
                y = stage.process(y);
            }
            *o = flush_denormal((y + torso) * std::f32::consts::FRAC_1_SQRT_2);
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

    fn hrtf_tone_rms(dir: [f32; 3], freq_hz: f32) -> f32 {
        let rate = 48_000.0f32;
        let mut h = Hrtf::new(rate);
        h.set(dir, 0);
        let mut sum_sq = 0.0f32;
        let warmup = 512usize;
        let measure = 2048usize;
        for i in 0..(warmup + measure) {
            let x = og_core::math::sin(2.0 * PI * freq_hz * i as f32 / rate);
            let (l, r) = h.process(x);
            if i >= warmup {
                sum_sq += 0.5 * (l * l + r * r);
            }
        }
        (sum_sq / measure as f32).sqrt()
    }

    #[test]
    fn hrtf_3d_distinguishes_front_back_and_elevation() {
        // Front (-Z) vs Back (+Z) at concha/pinna band (4.2 kHz): front must be clearly louder.
        let front_4k = hrtf_tone_rms([0.0, 0.0, -1.0], 4200.0);
        let back_4k = hrtf_tone_rms([0.0, 0.0, 1.0], 4200.0);
        assert!(
            front_4k > back_4k * 1.35,
            "front ({front_4k:.4}) should exceed rear ({back_4k:.4}) at 4.2 kHz"
        );

        // Elevation notch N1 sweeps from ~5.0 kHz (below) to ~10.6 kHz (above).
        let below_5k = hrtf_tone_rms([0.0, -1.0, 0.0], 5000.0);
        let above_5k = hrtf_tone_rms([0.0, 1.0, 0.0], 5000.0);
        let below_10k = hrtf_tone_rms([0.0, -1.0, 0.0], 10_600.0);
        let above_10k = hrtf_tone_rms([0.0, 1.0, 0.0], 10_600.0);
        assert!(
            below_5k < above_5k * 0.75,
            "below source should notch 5 kHz ({below_5k:.4} vs above {above_5k:.4})"
        );
        assert!(
            above_10k < below_10k * 0.75,
            "above source should notch 10.6 kHz ({above_10k:.4} vs below {below_10k:.4})"
        );
    }

    #[test]
    fn fdn_reverb_is_stereo_decorrelated_passive_and_sleeps_on_silence() {
        let mut rev = Reverb::new(48_000);
        rev.set(1.0, 0.2);

        // Stereo impulse on Left channel only.
        let mut inp = vec![0.0f32; 48_000 * 2];
        inp[0] = 1.0;
        let mut out = vec![0.0f32; 48_000 * 2];
        rev.process_add(&inp, &mut out);

        let mut energy_l = 0.0f32;
        let mut energy_r = 0.0f32;
        let mut diff_lr = 0.0f32;
        let mut peak = 0.0f32;
        for ch in out.as_chunks::<2>().0 {
            energy_l += ch[0] * ch[0];
            energy_r += ch[1] * ch[1];
            diff_lr += (ch[0] - ch[1]).abs();
            peak = peak.max(ch[0].abs()).max(ch[1].abs());
        }
        assert!(
            energy_l > 0.01 && energy_r > 0.01,
            "both L and R must carry wet energy"
        );
        assert!(
            diff_lr > 1.0,
            "L and R wet tails must be stereo decorrelated"
        );
        assert!(
            peak < 2.0 && peak.is_finite(),
            "FDN must remain passively bounded at room=1.0, peak={peak}"
        );

        // Feed 9 seconds of silence; final block must sleep cleanly with exact zeros.
        let zeros = vec![0.0f32; 48_000 * 2];
        for _ in 0..9 {
            let mut block = vec![0.0f32; 48_000 * 2];
            rev.process_add(&zeros, &mut block);
        }
        let mut after_sleep = vec![0.0f32; 2048];
        rev.process_add(&zeros[..2048], &mut after_sleep);
        assert!(
            after_sleep.iter().all(|&x| x == 0.0),
            "reverb should sleep after tail duration of silence"
        );
    }
}
