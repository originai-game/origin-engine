//! The mixer: consumes tick packets and renders interleaved stereo f32 PCM,
//! outside the tick. Nothing here is read by the simulation.
#![allow(clippy::disallowed_methods)]
//!
//! - **Time**: the first packet anchors its tick to the mixer's current
//!   frame (plus the latency in `Clock::Free`); tick `t` then starts at
//!   `anchor_frame + (t - anchor_tick) * sample_rate / tick_rate`, so a
//!   command lands on the sample its tick starts at. A driven mixer (the web
//!   Worker, the null and capture sinks) is rendered exactly up to the
//!   world's tick, so commands are never late and the PCM is a function of
//!   the command stream; when a restore turns the ticks back or on, theirs
//!   follow the audio there is. A free mixer (cpal) is pulled by the device: a
//!   command more than `MAX_LATE` late or `MAX_AHEAD` early re-anchors, and
//!   so does a restore.
//!   While the link says the clock stands (`AudioLink::hold`) a driven mixer
//!   renders real time instead ([`Mixer::render_held`]), and the next tick
//!   follows it.
//! - **Voices**: resampling at `pitch × source rate / output rate`, by a
//!   Kaiser-windowed sinc (`resample.rs`; `og.Audio.resampler` sinc, the
//!   default) or by linear interpolation (`linear`, the engine's output
//!   before round 4); a loop wraps at `loop_end` to `loop_start` with the
//!   interpolation reading across the seam, so a sample-continuous loop
//!   region plays without a discontinuity. Gain and pan changes ramp over
//!   `RAMP_FRAMES`; a stop fades over `FADE_FRAMES`.
//! - **Pan** is Web Audio's StereoPannerNode law (equal power for mono,
//!   balance for stereo). Bus gains (master × bus) fold into each voice.
//!   A voice's low-pass (distance, occlusion, `lowpass`) is a one-pole
//!   whose cutoff glides with its gain ramp. A play at a negative position
//!   starts that many source frames later (a `startAt` inside a tick); a
//!   `cue` after it starts it that far into the sound (`startOffset`), at
//!   full gain from its first sample.
//! - **Buses** form a graph: the built-ins (master, music, sfx, ui) and
//!   user buses 4 to 15, each playing into its parent (a built-in or a
//!   user bus of a lower index; music, sfx and ui into master). A bus's
//!   gain multiplies down the chain into each voice's gain; a `bus`
//!   command with a negative position ramps it linearly across its tick
//!   (a snapshot's blend, straight to the sample). With any insert on,
//!   voices sum into their bus; user buses run their inserts from the
//!   highest index down, each summing into its parent; then music, sfx
//!   and ui (ducking keyed by a built-in bus's level), then master. A
//!   bus's inserts: high-pass, low-pass, a three-band equaliser, the
//!   waveshaper, the compressor, the echo, then ducking; its reverb send
//!   feeds the shared reverb, whose wet output joins master.
//! - **Limiter**: stereo-linked peak envelope (instant attack, 100 ms
//!   release) through a tanh soft knee at -1.9 dBFS: |output| < 1.0.

use crate::command::{Command, FLAG_PRESENTATION, Op, TickPacket, fx};
use crate::dsp::{Band, Biquad, Compressor, Delay, Drive, Ducker, Hrtf, OnePole, Reverb};
use crate::listen::Listen;
use crate::live_synth::{LayerPool, LayerVoice, MAX_SOUNDING_LAYERS, knob};
use crate::resample::{History, Region};
use crate::rt::{AtomicMixStats, AudioRtEndpoints, VisemeWeights};
use crate::schema::{BUS_COUNT, Bus, MAX_BUSES};
use crate::sound::{Reader, RtDecodeTx, SoundBank};
use crate::system::AudioLink;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Maximum stereo frames processed in a single internal render block so
/// pre-allocated per-bus and reverb scratch buffers never reallocate on the RT thread.
pub const RT_MAX_BLOCK: usize = 1024;
/// Pre-allocated voice pool capacity on mixer creation.
const PREALLOC_VOICES: usize = 256;
/// Pre-allocated pending event queue capacity on mixer creation (fits full resyncs).
const PREALLOC_PENDING: usize = 2048;
/// Pre-allocated sinc history / HRTF pool size for zero-alloc voice starts.
const PREALLOC_DSP_POOL: usize = PREALLOC_VOICES;

/// Frames a gain or pan change ramps over (5.3 ms at 48 kHz).
pub const RAMP_FRAMES: u32 = 256;
/// Frames a stopped voice fades out over.
pub const FADE_FRAMES: u32 = 256;
/// How long what stops with the world's clock fades out, and in again.
const HOLD_FADE_MS: u64 = 30;
/// The limiter's knee: peaks above it are compressed towards 1.0.
pub const LIMITER_KNEE: f32 = 0.8;

/// How the mixer's clock follows the ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Rendered up to the world's tick by its host (web Worker, null, capture).
    Driven,
    /// Pulled by an audio device; commands land `latency_frames` after they arrive.
    Free { latency_frames: u32 },
}

/// A mixer's configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixerDesc {
    pub sample_rate: u32,
    pub tick_rate: u32,
    pub clock: Clock,
    /// The output soft limiter (on by default; off only to measure it).
    pub limiter: bool,
}

impl Default for MixerDesc {
    fn default() -> Self {
        MixerDesc {
            sample_rate: 48_000,
            tick_rate: 60,
            clock: Clock::Driven,
            limiter: true,
        }
    }
}

/// What the mixer has done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MixStats {
    /// Frames rendered (including skipped ones).
    pub frames: u64,
    /// Commands applied.
    pub commands: u64,
    /// Commands that arrived after their time and were applied at once.
    pub late: u64,
    /// Times the clock was re-anchored.
    pub reanchors: u64,
    /// Voices sounding now, and at most.
    pub voices: u32,
    pub voices_peak: u32,
    /// Frames the limiter reduced.
    pub limited: u64,
}

enum Event {
    Command(Command),
    /// Drop voices not in the set (their entities are gone).
    Live(Vec<u32>),
}

struct Timed {
    at: u64,
    event: Event,
}

struct Voice {
    id: u32,
    presentation: bool,
    reader: Reader,
    stereo: bool,
    frames: u64,
    pos: f64,
    /// Where in the sound it starts once its delay is over (a `cue`).
    cue: f64,
    /// Source frames per output frame at pitch 1.
    base_step: f64,
    pitch: f32,
    looping: bool,
    loop_start: u64,
    loop_end: u64,
    gain: f32,
    pan: f32,
    bus: usize,
    /// Output matrix (ll, rl, lr, rr): L = ll·inL + rl·inR, R = lr·inL + rr·inR.
    cur: [f32; 4],
    inc: [f32; 4],
    target: [f32; 4],
    ramp: u32,
    stopping: bool,
    done: bool,
    lp: OnePole,
    /// The HRTF panner, while the voice has a direction (`hrtf` commands);
    /// `None` is the stereo panner.
    hrtf: Option<Box<Hrtf>>,
    /// The windowed-sinc resampler's frames around the playhead (made on
    /// the first frame it resamples).
    hist: Option<History>,
    /// Optional lock-free RT viseme slot claimed on `AtomicMixStats` (Bus::Voice).
    viseme_slot: Option<usize>,
    /// Inline 1-pole filter states for RT-safe 3-band speech/viseme metering.
    viseme_lp_low: f32,
    viseme_lp_mid: f32,
}

/// Web Audio's StereoPannerNode gains for `pan`, as a matrix.
fn pan_matrix(pan: f32, stereo: bool, gain: f32) -> [f32; 4] {
    use std::f32::consts::FRAC_PI_2;
    let pan = pan.clamp(-1.0, 1.0);
    if !stereo {
        let x = (pan + 1.0) * 0.5;
        [
            gain * (x * FRAC_PI_2).cos(),
            0.0,
            gain * (x * FRAC_PI_2).sin(),
            0.0,
        ]
    } else if pan <= 0.0 {
        let x = pan + 1.0;
        [
            gain,
            gain * (x * FRAC_PI_2).cos(),
            0.0,
            gain * (x * FRAC_PI_2).sin(),
        ]
    } else {
        let x = pan;
        [
            gain * (x * FRAC_PI_2).cos(),
            0.0,
            gain * (x * FRAC_PI_2).sin(),
            gain,
        ]
    }
}

impl Voice {
    fn matches(&self, command: &Command) -> bool {
        self.id == command.voice && self.presentation == (command.flags & FLAG_PRESENTATION != 0)
    }

    /// `chain`: each bus's gain times its parents' ([`Mixer::chain`]).
    fn retarget(&mut self, chain: &[f32; MAX_BUSES], frames: u32) {
        let g = if self.stopping {
            0.0
        } else {
            self.gain * chain[self.bus]
        };
        self.target = if self.hrtf.is_some() {
            // The HRTF makes both ears; the matrix only carries the gain.
            [g, 0.0, 0.0, g]
        } else {
            pan_matrix(self.pan, self.stereo, g)
        };
        if frames == 0 {
            self.cur = self.target;
            self.ramp = 0;
        } else {
            self.ramp = frames;
            for k in 0..4 {
                self.inc[k] = (self.target[k] - self.cur[k]) / frames as f32;
            }
        }
    }

    fn apply(&mut self, c: &Command) {
        self.gain = c.gain.max(0.0);
        self.pan = c.pan;
        self.pitch = crate::system::clamp_pitch(c.pitch);
        self.bus = usize::from(c.bus).min(MAX_BUSES - 1);
        self.looping = c.looping();
        let end = if c.loop_end == 0 {
            self.frames
        } else {
            u64::from(c.loop_end).min(self.frames)
        };
        self.loop_end = end.max(1);
        self.loop_start = u64::from(c.loop_start).min(self.loop_end - 1);
    }

    /// Whether it plays nothing now, on a bus that stands `still`; one that was
    /// stopped runs out.
    fn stands(&self, still: &[bool; MAX_BUSES]) -> bool {
        still[self.bus] && self.ramp == 0 && !self.stopping
    }

    /// The frame after `i`, across the loop seam.
    #[inline]
    fn next_index(&self, i: u64) -> u64 {
        if self.looping && i + 1 >= self.loop_end {
            self.loop_start + (i + 1 - self.loop_end)
        } else {
            i + 1
        }
    }

    /// Moves the playhead to its cue (once), wrapping a loop into its region.
    fn take_cue(&mut self) {
        if self.cue <= 0.0 {
            return;
        }
        self.pos += self.cue;
        self.cue = 0.0;
        self.wrap();
        self.jumped();
    }

    /// The playhead moved other than by playing: the resampler's history
    /// starts again around it.
    fn jumped(&mut self) {
        if let Some(h) = &mut self.hist {
            h.invalidate();
        }
    }

    /// A looping playhead past its loop's end goes back into the region.
    fn wrap(&mut self) {
        if self.looping && self.pos >= self.loop_end as f64 && self.loop_end > self.loop_start {
            let span = (self.loop_end - self.loop_start) as f64;
            self.pos = self.loop_start as f64 + (self.pos - self.loop_start as f64) % span;
        }
    }

    /// Adds this voice into `out` (interleaved stereo), resampling by the
    /// windowed sinc (`sinc`) or linearly; false once it is done.
    fn render_add(
        &mut self,
        out: &mut [f32],
        sinc: bool,
        mut rt_decode: Option<&mut RtDecodeTx<'_>>,
        atomic_stats: Option<&AtomicMixStats>,
    ) -> bool {
        let step = self.base_step * f64::from(self.pitch);
        let frames = out.len() / 2;
        let mut f = 0;
        while f < frames {
            if self.pos < 0.0 {
                if self.pos > -1e-6 {
                    // Rounding of a start time: this is its frame.
                    self.pos = 0.0;
                    self.take_cue();
                } else {
                    // Scheduled later in the tick: silent, ramps held, until it starts.
                    self.pos += step;
                    if self.stopping {
                        self.done = true;
                        return false;
                    }
                    if self.pos >= 0.0 {
                        // The delay is over inside this frame: the sound starts at its cue.
                        self.take_cue();
                        if !self.looping && self.pos >= self.frames as f64 {
                            self.done = true;
                            return false;
                        }
                    }
                    f += 1;
                    continue;
                }
            }
            let (played, sounding) = self.play_add(
                &mut out[f * 2..],
                step,
                sinc,
                rt_decode.as_deref_mut(),
                atomic_stats,
            );
            if !sounding {
                return false;
            }
            f += played;
        }
        !self.done
    }

    /// Plays up to [`RUN`] frames from the playhead into `out`: their
    /// source positions, their source frames, then the low-pass, the
    /// panner and the gain ramp on each. The frames played, and false
    /// once the voice is done.
    fn play_add(
        &mut self,
        out: &mut [f32],
        step: f64,
        sinc: bool,
        mut rt_decode: Option<&mut RtDecodeTx<'_>>,
        atomic_stats: Option<&AtomicMixStats>,
    ) -> (usize, bool) {
        let mut limit = (out.len() / 2).min(RUN);
        if self.done {
            // Ended by a cue: this frame, then gone.
            limit = 1;
        } else if self.stopping && self.ramp > 0 {
            // Its fade ends on this frame.
            limit = limit.min(self.ramp as usize);
        }
        let mut input = [(0.0f32, 0.0f32); RUN];
        let (n, ended) = if self.reader.is_synth() {
            // A live synth has no samples to find: this voice makes them at
            // the mixer's rate, its oscillator at the voice's pitch.
            let rate = (f64::from(crate::synth::RATE) / self.base_step) as f32;
            self.reader
                .synth
                .render(rate, self.pitch, &mut input[..limit]);
            self.pos += step * limit as f64;
            (limit, false)
        } else if self.reader.is_live_stream() {
            let mut count = 0;
            let mut stream_ended = false;
            while count < limit {
                if self.reader.stream_is_done() {
                    stream_ended = true;
                    break;
                }
                input[count] = self.reader.next_stream_frame(step);
                count += 1;
                self.pos += step;
            }
            if count == 0 && stream_ended {
                self.done = true;
                return (0, false);
            }
            (count, stream_ended)
        } else {
            let mut at = [(0u64, 0.0f32); RUN];
            let (mut n, mut ended) = (0, false);
            let span = (self.loop_end - self.loop_start) as f64;
            while n < limit {
                // Through i64 (one instruction each way; the playhead is ≥ 0).
                let i = self.pos as i64;
                at[n] = (i as u64, (self.pos - i as f64) as f32);
                n += 1;
                self.pos += step;
                if self.looping {
                    let end = self.loop_end as f64;
                    if self.pos >= end {
                        self.pos = self.loop_start as f64 + (self.pos - end) % span;
                    }
                } else if self.pos >= self.frames as f64 {
                    ended = true;
                    break;
                }
            }
            let at = &at[..n];
            let input_slice = &mut input[..n];
            if sinc {
                let region = Region {
                    looping: self.looping,
                    start: self.loop_start,
                    end: self.loop_end,
                };
                self.hist.get_or_insert_with(History::new).render(
                    &mut self.reader,
                    rt_decode,
                    region,
                    at,
                    step,
                    input_slice,
                );
            } else {
                for (x, &(i, frac)) in input_slice.iter_mut().zip(at) {
                    let (al, ar) = self.reader.frame(i, rt_decode.as_deref_mut());
                    let (bl, br) = self
                        .reader
                        .frame(self.next_index(i), rt_decode.as_deref_mut());
                    *x = (al + (bl - al) * frac, ar + (br - ar) * frac);
                }
            }
            (n, ended)
        };
        let input = &mut input[..n];
        if let Some(slot) = self.viseme_slot
            && let Some(stats) = atomic_stats
            && !input.is_empty()
        {
            const A_LOW: f32 = 0.06;
            const A_MID: f32 = 0.30;
            let (mut sum_sq, mut e_low, mut e_mid, mut e_high) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for &(l, r) in input.iter() {
                let mono = 0.5 * (l + r);
                sum_sq += mono * mono;
                self.viseme_lp_low += A_LOW * (mono - self.viseme_lp_low);
                self.viseme_lp_mid += A_MID * (mono - self.viseme_lp_mid);
                let low = self.viseme_lp_low;
                let mid = self.viseme_lp_mid - self.viseme_lp_low;
                let high = mono - self.viseme_lp_mid;
                e_low += low * low;
                e_mid += mid * mid;
                e_high += high * high;
            }
            let inv = 1.0 / input.len() as f32;
            let rms = (sum_sq * inv).sqrt().clamp(0.0, 1.0);
            let oo = ((e_low * inv).sqrt() * 2.8).clamp(0.0, 1.0);
            let jaw = ((e_mid * inv).sqrt() * 3.2).clamp(0.0, 1.0);
            let ee = ((e_high * inv).sqrt() * 3.5).clamp(0.0, 1.0);
            let silence = (1.0 - (rms * 8.0)).clamp(0.0, 1.0);
            stats.store_viseme(
                slot,
                VisemeWeights {
                    rms,
                    jaw,
                    oo,
                    ee,
                    silence,
                },
            );
        }
        let frames = out.as_chunks_mut::<2>().0.iter_mut().zip(&*input);
        if !self.lp.on() && self.hrtf.is_none() && self.ramp == 0 {
            // Nothing between the source and the matrix, which holds still.
            let m = self.cur;
            for (o, &(l, r)) in frames {
                o[0] += m[0] * l + m[1] * r;
                o[1] += m[2] * l + m[3] * r;
            }
            if ended {
                self.done = true;
            }
            return (n, !self.done);
        }
        for (o, &(il, ir)) in frames {
            let (mut l, mut r) = self.lp.process(il, ir);
            if let Some(h) = &mut self.hrtf {
                (l, r) = h.process(if self.stereo { 0.5 * (l + r) } else { l });
            }
            if self.ramp > 0 {
                for k in 0..4 {
                    self.cur[k] += self.inc[k];
                }
                self.ramp -= 1;
                if self.ramp == 0 {
                    self.cur = self.target;
                    if self.stopping {
                        self.done = true;
                    }
                }
            }
            let m = self.cur;
            o[0] += m[0] * l + m[1] * r;
            o[1] += m[2] * l + m[3] * r;
        }
        if ended {
            self.done = true;
        }
        (n, !self.done)
    }
}

/// Frames a voice plays in one run of [`Voice::play_add`].
const RUN: usize = 64;

struct Limiter {
    env: f32,
    release: f32,
}

impl Limiter {
    fn new(rate: u32) -> Limiter {
        Limiter {
            env: 0.0,
            release: (-1.0 / (0.1 * rate.max(1) as f32)).exp(),
        }
    }

    /// Returns the frames it reduced.
    fn process(&mut self, out: &mut [f32]) -> u64 {
        let mut limited = 0;
        let span = 1.0 - LIMITER_KNEE;
        for o in out.as_chunks_mut::<2>().0.iter_mut() {
            let (mut l, mut r) = (o[0], o[1]);
            if !l.is_finite() {
                l = 0.0;
            }
            if !r.is_finite() {
                r = 0.0;
            }
            let peak = l.abs().max(r.abs());
            self.env = if peak > self.env {
                peak
            } else {
                peak + (self.env - peak) * self.release
            };
            if self.env > LIMITER_KNEE {
                let y = LIMITER_KNEE + span * ((self.env - LIMITER_KNEE) / span).tanh();
                let g = y / self.env;
                l *= g;
                r *= g;
                limited += 1;
            }
            o[0] = l.clamp(-1.0, 1.0);
            o[1] = r.clamp(-1.0, 1.0);
        }
        limited
    }
}

/// The audio mixer of one engine.
pub struct Mixer {
    desc: MixerDesc,
    bank: SoundBank,
    frame: u64,
    anchor: Option<(u64, u64)>,
    pending: VecDeque<Timed>,
    voices: Vec<Voice>,
    buses: [f32; MAX_BUSES],
    /// Presentation-only UI modal ducking multiplier per bus (`1.0` = unducked).
    ui_duck: [f32; MAX_BUSES],
    /// Each bus's parent (master's is itself; a parent is always lower).
    parents: [usize; MAX_BUSES],
    limiter: Limiter,
    stats: MixStats,
    scratch: Vec<f32>,
    chains: [BusChain; MAX_BUSES],
    /// Per-bus scratch (interleaved stereo), then the reverb's input.
    bus_out: [Vec<f32>; MAX_BUSES],
    send: Vec<f32>,
    reverb: Option<Reverb>,
    reverb_active: bool,
    room: f32,
    damping: f32,
    /// Per-frame peaks of any bus (0..16) that keys a ducker.
    keys: [Vec<f32>; MAX_BUSES],
    listen: Option<Listen>,
    atomic_stats: Option<Arc<AtomicMixStats>>,
    rt: Option<AudioRtEndpoints>,
    /// Recycled `History`, `Hrtf`, and `Delay` allocations for 0-alloc RT operation.
    hist_pool: Vec<History>,
    #[allow(clippy::vec_box)]
    hrtf_pool: Vec<Box<Hrtf>>,
    #[allow(clippy::vec_box)]
    delay_pool: Vec<Box<Delay>>,
    /// The live synths' layers no voice plays.
    synth_pool: LayerPool,
    /// Voices resample by the windowed sinc (`og.Audio.resampler` sinc, the
    /// default), else linearly.
    sinc: bool,
    /// Whether the world's clock stands, as the link says, and as the voices'
    /// gains were last set for.
    hold: Option<Arc<AtomicBool>>,
    held: bool,
}

/// One bus's inserts and the parameters they were built from.
#[derive(Clone, Debug)]
struct BusChain {
    params: [f32; fx::COUNT],
    lp: Biquad,
    hp: Biquad,
    eq: [Biquad; 3],
    drive: Drive,
    comp: Compressor,
    delay: Option<Box<Delay>>,
    duck: Ducker,
    reverb: f32,
    /// Any insert is on (else the bus passes straight through).
    active: bool,
}

impl Default for BusChain {
    fn default() -> Self {
        let mut params = [0.0; fx::COUNT];
        params[fx::RATIO as usize] = 4.0;
        params[fx::EQ_LOW_FREQ as usize] = 200.0;
        params[fx::EQ_MID_FREQ as usize] = 1000.0;
        params[fx::EQ_MID_Q as usize] = 0.7;
        params[fx::EQ_HIGH_FREQ as usize] = 5000.0;
        params[fx::DELAY_FEEDBACK as usize] = 0.35;
        params[fx::DELAY_MIX as usize] = 0.35;
        params[fx::DISTORTION_MIX as usize] = 1.0;
        BusChain {
            params,
            lp: Biquad::default(),
            hp: Biquad::default(),
            eq: [Biquad::default(); 3],
            drive: Drive::default(),
            comp: Compressor::default(),
            delay: None,
            duck: Ducker::default(),
            reverb: 0.0,
            active: false,
        }
    }
}

impl BusChain {
    #[allow(clippy::vec_box)]
    fn set(&mut self, param: u32, value: f32, rate: f32, delay_pool: &mut Vec<Box<Delay>>) {
        let Some(slot) = self.params.get_mut(param as usize) else {
            return;
        };
        *slot = value;
        let p = self.params;
        let at = |k: u32| p[k as usize];
        match param {
            fx::LOWPASS => self.lp.set(at(fx::LOWPASS), false, rate),
            fx::HIGHPASS => self.hp.set(at(fx::HIGHPASS), true, rate),
            fx::REVERB => self.reverb = at(fx::REVERB).clamp(0.0, 1.0),
            fx::EQ_LOW | fx::EQ_LOW_FREQ => self.eq[0].set_band(
                Band::LowShelf,
                at(fx::EQ_LOW_FREQ),
                at(fx::EQ_LOW),
                0.7,
                rate,
            ),
            fx::EQ_MID | fx::EQ_MID_FREQ | fx::EQ_MID_Q => self.eq[1].set_band(
                Band::Peak,
                at(fx::EQ_MID_FREQ),
                at(fx::EQ_MID),
                at(fx::EQ_MID_Q),
                rate,
            ),
            fx::EQ_HIGH | fx::EQ_HIGH_FREQ => self.eq[2].set_band(
                Band::HighShelf,
                at(fx::EQ_HIGH_FREQ),
                at(fx::EQ_HIGH),
                0.7,
                rate,
            ),
            fx::DELAY | fx::DELAY_FEEDBACK | fx::DELAY_MIX => {
                let secs = at(fx::DELAY);
                let fb = at(fx::DELAY_FEEDBACK);
                let mix = at(fx::DELAY_MIX);
                if secs > 0.0 && secs.is_finite() {
                    let delay = self.delay.get_or_insert_with(|| {
                        delay_pool.pop().unwrap_or_else(|| {
                            Box::new(Delay::with_capacity((2.0 * rate).round() as usize))
                        })
                    });
                    delay.set(secs, fb, mix, rate);
                } else if let Some(mut old) = self.delay.take() {
                    old.set(0.0, 0.0, 0.0, rate);
                    if delay_pool.len() < delay_pool.capacity() {
                        delay_pool.push(old);
                    }
                }
            }
            fx::DISTORTION | fx::DISTORTION_MIX => {
                self.drive.set(at(fx::DISTORTION), at(fx::DISTORTION_MIX))
            }
            fx::THRESHOLD | fx::RATIO | fx::ATTACK | fx::RELEASE | fx::MAKEUP => self.comp.set(
                at(fx::THRESHOLD),
                at(fx::RATIO),
                at(fx::ATTACK),
                at(fx::RELEASE),
                at(fx::MAKEUP),
                rate,
            ),
            fx::DUCK_KEY
            | fx::DUCK_DEPTH
            | fx::DUCK_THRESHOLD
            | fx::DUCK_ATTACK
            | fx::DUCK_RELEASE => {
                let key = at(fx::DUCK_KEY) as usize;
                self.duck.set(
                    (1..=MAX_BUSES).contains(&key).then(|| key - 1),
                    at(fx::DUCK_THRESHOLD),
                    at(fx::DUCK_DEPTH),
                    at(fx::DUCK_ATTACK),
                    at(fx::DUCK_RELEASE),
                    rate,
                );
            }
            _ => {}
        }
        self.active = at(fx::LOWPASS) > 0.0
            || at(fx::HIGHPASS) > 0.0
            || at(fx::THRESHOLD) < 0.0
            || at(fx::MAKEUP) != 0.0
            || self.duck.key.is_some()
            || self.eq.iter().any(Biquad::on)
            || self.drive.on()
            || self.delay.as_deref().is_some_and(Delay::on);
    }

    /// The inserts on one frame, but ducking (high-pass, low-pass, the
    /// equaliser, the waveshaper, the compressor, the echo).
    #[inline]
    fn process(&mut self, mut l: f32, mut r: f32) -> (f32, f32) {
        (l, r) = self.hp.process(l, r);
        (l, r) = self.lp.process(l, r);
        for b in &mut self.eq {
            (l, r) = b.process(l, r);
        }
        (l, r) = self.drive.process(l, r);
        (l, r) = self.comp.process(l, r);
        if let Some(d) = &mut self.delay {
            d.process(l, r)
        } else {
            (l, r)
        }
    }
}

/// A command this late re-anchors a free clock (100 ms).
const MAX_LATE_MS: u64 = 100;
/// A command this early re-anchors a free clock (500 ms).
const MAX_AHEAD_MS: u64 = 500;

impl Mixer {
    pub fn new(desc: MixerDesc, bank: SoundBank) -> Mixer {
        crate::resample::prewarm_tables();
        let desc = MixerDesc {
            sample_rate: desc.sample_rate.max(1),
            tick_rate: desc.tick_rate.max(1),
            ..desc
        };
        let mut reverb = Reverb::new(desc.sample_rate);
        reverb.set(0.6, 0.4);
        Mixer {
            desc,
            bank,
            frame: 0,
            anchor: None,
            pending: VecDeque::with_capacity(PREALLOC_PENDING),
            voices: Vec::with_capacity(PREALLOC_VOICES),
            buses: [1.0; MAX_BUSES],
            ui_duck: [1.0; MAX_BUSES],
            parents: [0; MAX_BUSES],
            limiter: Limiter::new(desc.sample_rate),
            stats: MixStats::default(),
            scratch: Vec::with_capacity(RT_MAX_BLOCK * 2),
            chains: std::array::from_fn(|_| BusChain::default()),
            bus_out: std::array::from_fn(|_| Vec::with_capacity(RT_MAX_BLOCK * 2)),
            send: Vec::with_capacity(RT_MAX_BLOCK * 2),
            reverb: Some(reverb),
            reverb_active: false,
            room: 0.6,
            damping: 0.4,
            keys: std::array::from_fn(|_| Vec::with_capacity(RT_MAX_BLOCK)),
            listen: None,
            atomic_stats: None,
            rt: None,
            hist_pool: (0..PREALLOC_DSP_POOL).map(|_| History::new()).collect(),
            hrtf_pool: (0..PREALLOC_DSP_POOL)
                .map(|_| Box::new(Hrtf::new(desc.sample_rate as f32)))
                .collect(),
            delay_pool: (0..4)
                .map(|_| {
                    Box::new(Delay::with_capacity(
                        (2.0 * desc.sample_rate as f32).round() as usize,
                    ))
                })
                .collect(),
            // A resync fades every voice out as it starts them all again.
            synth_pool: (0..2 * MAX_SOUNDING_LAYERS)
                .map(|_| Box::new(LayerVoice::idle()))
                .collect(),
            sinc: true,
            hold: None,
            held: false,
        }
    }

    /// Records every rendered frame into `listen` (the probe's `listen`).
    pub fn record_into(&mut self, listen: Listen) {
        self.listen = Some(listen);
    }

    /// A bus's compressor gain reduction and ducking gain now (dB, linear).
    pub fn bus_dynamics(&self, bus: usize) -> (f32, f32) {
        let c = &self.chains[bus.min(MAX_BUSES - 1)];
        (c.comp.reduction, c.duck.current())
    }

    /// Each bus's gain times its UI ducking multiplier and its parents', down
    /// to master: what a voice on it is scaled by.
    fn chain(&self) -> [f32; MAX_BUSES] {
        let mut c = [0.0; MAX_BUSES];
        c[0] = self.buses[0] * self.ui_duck[0];
        for b in 1..MAX_BUSES {
            c[b] = self.buses[b] * self.ui_duck[b] * c[self.parents[b]];
        }
        if self.held {
            for (b, gain) in c.iter_mut().enumerate() {
                if !self.goes_on(b) {
                    *gain = 0.0;
                }
            }
        }
        c
    }

    /// Whether bus `b` plays while the world's clock stands: music, the UI
    /// and what plays into them.
    fn goes_on(&self, mut b: usize) -> bool {
        while b >= BUS_COUNT {
            b = self.parents[b];
        }
        b == Bus::Music as usize || b == Bus::Ui as usize
    }

    /// Takes up what the link says of the clock: the voices that stop fade out
    /// and stay where they are, and fade in from there.
    fn take_hold(&mut self) {
        let on = (self.hold.as_ref()).is_some_and(|h| h.load(Ordering::Relaxed));
        if on != self.held {
            self.held = on;
            let (chain, ramp) = (self.chain(), self.ms(HOLD_FADE_MS) as u32);
            for v in &mut self.voices {
                v.retarget(&chain, ramp.max(v.ramp));
            }
        }
    }

    /// A driven mixer while the world's clock stands: renders `frames` of real
    /// time, and `next`, the tick the world runs next, starts after them.
    pub fn render_held(&mut self, next: u64, frames: usize, out: &mut Vec<f32>) {
        for t in &mut self.pending {
            t.at = t.at.min(self.frame);
        }
        let start = out.len();
        out.resize(start + frames * 2, 0.0);
        self.render(&mut out[start..]);
        if self.anchor.is_some() {
            self.anchor = Some((next, self.frame));
        }
    }

    /// A driven mixer for `link`'s world and bank.
    pub fn for_link(link: &AudioLink, sample_rate: u32, clock: Clock) -> Mixer {
        let mut m = Mixer::new(
            MixerDesc {
                sample_rate,
                tick_rate: link.tick_rate(),
                clock,
                limiter: true,
            },
            link.bank().clone(),
        );
        link.listen().prepare(sample_rate);
        m.record_into(link.listen().clone());
        m.atomic_stats = Some(link.atomic_stats());
        m.hold = Some(link.held.clone());
        m
    }

    /// A strict RT-safe mixer bound to lock-free [`AudioRtEndpoints`]:
    /// `pump_rt` + `render` perform **0 blocking locks** and **0 heap allocations**.
    pub fn for_rt(link: &AudioLink, sample_rate: u32, clock: Clock, rt: AudioRtEndpoints) -> Mixer {
        let mut m = Self::for_link(link, sample_rate, clock);
        m.atomic_stats = Some(rt.telemetry.stats.clone());
        m.rt = Some(rt);
        m
    }

    fn ramp_frames(&self, seconds: f64, default: u32) -> u32 {
        if seconds > 0.0 {
            ((seconds * f64::from(self.desc.sample_rate)) as u32).max(1)
        } else {
            default
        }
    }

    pub fn desc(&self) -> MixerDesc {
        self.desc
    }

    /// Frames rendered so far.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn stats(&self) -> MixStats {
        MixStats {
            voices: self.voices.len() as u32,
            ..self.stats
        }
    }

    /// The frame tick `tick` starts at; `None` before the first packet.
    pub fn frame_of_tick(&self, tick: u64) -> Option<u64> {
        let (t0, f0) = self.anchor?;
        let dt = tick.saturating_sub(t0) as u128;
        Some(f0 + (dt * u128::from(self.desc.sample_rate) / u128::from(self.desc.tick_rate)) as u64)
    }

    /// The frame of the world's time, counted from tick 0, `tick` starts at.
    fn world_frame(&self, tick: u64) -> u64 {
        (u128::from(tick) * u128::from(self.desc.sample_rate) / u128::from(self.desc.tick_rate))
            as u64
    }

    fn ms(&self, ms: u64) -> u64 {
        ms * u64::from(self.desc.sample_rate) / 1000
    }

    fn insert(&mut self, at: u64, event: Event) {
        let i = self.pending.partition_point(|t| t.at <= at);
        self.pending.insert(i, Timed { at, event });
    }

    /// Queues a packet's commands at their tick's frame.
    pub fn push(&mut self, packet: TickPacket) {
        self.push_inner(packet, None);
    }

    fn push_inner(
        &mut self,
        mut packet: TickPacket,
        garbage: Option<&mut rtrb::Producer<crate::rt::ring::RtGarbage>>,
    ) {
        let latency = match self.desc.clock {
            Clock::Driven => 0,
            Clock::Free { latency_frames } => u64::from(latency_frames),
        };
        match (self.anchor, packet.after) {
            (Some(_), None) => {}
            (Some(_), Some(tick)) => {
                // A driven mixer's audio ends where that tick would have
                // begun; a device's is wherever it has played to.
                let end = match self.desc.clock {
                    Clock::Driven => self.frame_of_tick(tick).unwrap_or(self.frame),
                    Clock::Free { .. } => self.frame + latency,
                };
                self.anchor = Some((packet.tick, end.max(self.frame)));
                self.stats.reanchors += 1;
            }
            // The first there is audio of: nothing for it to follow.
            (None, _) => self.anchor = Some((packet.tick, self.frame + latency)),
        }
        let mut at = self.frame_of_tick(packet.tick).unwrap_or(self.frame);
        if let Clock::Free { .. } = self.desc.clock {
            let late = self.frame.saturating_sub(at) > self.ms(MAX_LATE_MS);
            let early = at.saturating_sub(self.frame) > self.ms(MAX_AHEAD_MS) + latency;
            if late || early || packet.tick < self.anchor.map_or(0, |a| a.0) {
                self.anchor = Some((packet.tick, self.frame + latency));
                self.stats.reanchors += 1;
                at = self.frame + latency;
            }
        }
        if at < self.frame {
            self.stats.late += packet.commands.len() as u64;
            at = self.frame;
        }
        let end = self.frame_of_tick(packet.tick + 1).unwrap_or(at).max(at);
        for c in packet.commands.drain(..) {
            self.insert(at, Event::Command(c));
        }
        if let Some(garb) = garbage
            && packet.commands.capacity() > 0
        {
            let _ = garb.push(crate::rt::ring::RtGarbage::Commands(packet.commands));
        }
        if let Some(live) = packet.live {
            // At the tick's end, so a one-shot that ended in it plays its tail.
            self.insert(end, Event::Live(live));
        }
    }

    /// Moves every packet the link queued into the mixer.
    pub fn pump(&mut self, link: &AudioLink) {
        if self.rt.is_some() {
            self.pump_rt();
            return;
        }
        for p in link.drain() {
            self.push(p);
        }
    }

    /// Lock-free, allocation-free pump for RT callbacks: drains packets from
    /// `sim_to_rt` and retires completed decode responses without calling `dealloc`.
    pub fn pump_rt(&mut self) {
        let Some(mut rt) = self.rt.take() else {
            return;
        };
        while let Ok(p) = rt.sim_to_rt.pop() {
            self.push_inner(p, Some(&mut rt.rt_to_sim_garbage));
        }
        while let Ok(resp) = rt.decode_to_rt.pop() {
            let _ = rt
                .rt_to_sim_garbage
                .push(crate::rt::ring::RtGarbage::Decode(resp));
        }
        self.rt = Some(rt);
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Live(live) => {
                let chain = self.chain();
                for v in &mut self.voices {
                    if !v.presentation && !v.stopping && live.binary_search(&v.id).is_err() {
                        v.stopping = true;
                        v.retarget(&chain, FADE_FRAMES);
                    }
                }
                if let Some(rt) = self.rt.as_mut()
                    && live.capacity() > 0
                {
                    let _ = rt
                        .rt_to_sim_garbage
                        .push(crate::rt::ring::RtGarbage::Live(live));
                }
            }
            Event::Command(c) => {
                self.stats.commands += 1;
                let rate = self.desc.sample_rate as f32;
                match c.op {
                    Op::Play => self.play(&c),
                    Op::Stop => {
                        let fade = self.ramp_frames(c.position, FADE_FRAMES);
                        let chain = self.chain();
                        for v in self.voices.iter_mut().filter(|v| v.matches(&c)) {
                            v.stopping = true;
                            v.retarget(&chain, fade);
                        }
                    }
                    Op::Params => {
                        let buses = self.chain();
                        let ramp = self.ramp_frames(c.position, RAMP_FRAMES);
                        for v in self
                            .voices
                            .iter_mut()
                            .filter(|v| v.matches(&c) && !v.stopping)
                        {
                            v.apply(&c);
                            v.lp.set(c.lowpass, rate, ramp);
                            v.retarget(&buses, ramp);
                        }
                    }
                    Op::Bus => {
                        let b = usize::from(c.bus).min(MAX_BUSES - 1);
                        self.buses[b] = c.gain.max(0.0);
                        // Negative: linear across the tick (a snapshot's blend).
                        let ramp = if c.position < 0.0 {
                            let at = |t| self.frame_of_tick(t).unwrap_or(self.frame);
                            (at(c.tick + 1).saturating_sub(at(c.tick)) as u32).max(1)
                        } else {
                            self.ramp_frames(c.position, RAMP_FRAMES)
                        };
                        let chain = self.chain();
                        for v in &mut self.voices {
                            // A longer fade in progress (a crossfade) keeps its length.
                            v.retarget(&chain, ramp.max(v.ramp));
                        }
                    }
                    Op::Fx => {
                        let b = usize::from(c.bus).min(MAX_BUSES - 1);
                        match c.voice {
                            fx::PARENT => {
                                let p = c.gain as usize;
                                self.parents[b] = if b >= BUS_COUNT && p < b { p } else { 0 };
                                let chain = self.chain();
                                for v in &mut self.voices {
                                    v.retarget(&chain, RAMP_FRAMES.max(v.ramp));
                                }
                            }
                            fx::ROOM => self.room = c.gain,
                            fx::DAMPING => self.damping = c.gain,
                            fx::RESAMPLER => {
                                let sinc = c.gain >= 0.5;
                                if sinc != self.sinc {
                                    self.sinc = sinc;
                                    for v in &mut self.voices {
                                        if let Some(h) = v.hist.take()
                                            && self.hist_pool.len() < self.hist_pool.capacity()
                                        {
                                            self.hist_pool.push(h);
                                        }
                                    }
                                }
                            }
                            fx::UI_DUCK => {
                                self.ui_duck[b] = c.gain.clamp(0.0, 1.0);
                                let ramp = self.ramp_frames(0.12, RAMP_FRAMES);
                                let chain = self.chain();
                                for v in &mut self.voices {
                                    v.retarget(&chain, ramp.max(v.ramp));
                                }
                            }
                            k => self.chains[b].set(k, c.gain, rate, &mut self.delay_pool),
                        }
                        if let Some(r) = &mut self.reverb {
                            r.set(self.room, self.damping);
                        }
                        self.reverb_active = self.chains.iter().any(|ch| ch.reverb > 0.0);
                    }
                    Op::Cue => {
                        for v in self
                            .voices
                            .iter_mut()
                            .filter(|v| v.matches(&c) && !v.stopping)
                        {
                            let at = c.position.max(0.0);
                            if v.pos < 0.0 {
                                v.cue = at;
                            } else {
                                v.pos += at;
                                v.wrap();
                                v.jumped();
                                if !v.looping && v.pos >= v.frames as f64 {
                                    v.done = true;
                                }
                            }
                        }
                    }
                    Op::Hrtf => {
                        let buses = self.chain();
                        let dir = [c.gain, c.pitch, c.pan];
                        let off = dir.iter().all(|x| *x == 0.0 || !x.is_finite());
                        for v in self
                            .voices
                            .iter_mut()
                            .filter(|v| v.matches(&c) && !v.stopping)
                        {
                            match (&mut v.hrtf, off) {
                                (Some(_), true) => {
                                    if let Some(old) = v.hrtf.take()
                                        && self.hrtf_pool.len() < self.hrtf_pool.capacity()
                                    {
                                        self.hrtf_pool.push(old);
                                    }
                                }
                                (Some(h), false) => {
                                    h.set(dir, RAMP_FRAMES);
                                    continue;
                                }
                                (None, true) => continue,
                                (None, false) => {
                                    let mut h = self
                                        .hrtf_pool
                                        .pop()
                                        .unwrap_or_else(|| Box::new(Hrtf::new(rate)));
                                    *h = Hrtf::new(rate);
                                    h.set(dir, 0);
                                    v.hrtf = Some(h);
                                }
                            }
                            // The matrix follows the panner, finishing a
                            // ramp in progress (a resync's fade-in).
                            let ramp = v.ramp;
                            v.retarget(&buses, ramp);
                        }
                    }
                    Op::Synth => {
                        let at = |t| self.frame_of_tick(t).unwrap_or(self.frame);
                        let frames = at(c.tick + 1).saturating_sub(at(c.tick)) as u32;
                        let (layer, i) = ((c.sound >> 8) as usize, (c.sound & 0xff) as usize);
                        for v in self
                            .voices
                            .iter_mut()
                            .filter(|v| v.matches(&c) && !v.stopping)
                        {
                            if i == knob::LFO_PHASE {
                                v.reader.synth.lfo(layer, c.position);
                            } else {
                                v.reader.synth.turn(layer, i, c.gain, frames);
                            }
                        }
                    }
                    Op::StopAll => {
                        let buses = self.chain();
                        for v in &mut self.voices {
                            if !v.stopping {
                                v.stopping = true;
                                v.retarget(&buses, FADE_FRAMES);
                            }
                        }
                    }
                }
            }
        }
    }

    fn play(&mut self, c: &Command) {
        let data = if self.rt.is_some() {
            self.bank.try_get(c.sound)
        } else {
            self.bank.get(c.sound)
        };
        let Some(data) = data else {
            return;
        };
        // A play for a voice id that is still sounding replaces it.
        let buses = self.chain();
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.matches(c) && !v.stopping)
        {
            v.stopping = true;
            v.retarget(&buses, FADE_FRAMES);
        }
        let frames = data.frames;
        if frames == 0 {
            return;
        }
        let base_step = f64::from(data.sample_rate) / f64::from(self.desc.sample_rate);
        let step = base_step * f64::from(crate::system::clamp_pitch(c.pitch));
        // The frames of its tick gone by already. A sound joined midway
        // (after a rollback) starts where they would have brought it.
        let late = (self.frame_of_tick(c.tick)).map_or(0, |f| self.frame.saturating_sub(f));
        let mut pos = c.position;
        if pos > 0.0 {
            pos += late as f64 * step;
            if !c.looping() && pos >= frames as f64 {
                return;
            }
        }
        let synth = data.live_synth().cloned();
        if (synth.as_ref()).is_some_and(|s| s.layers.len() > self.synth_pool.len()) {
            return;
        }
        let hist = if self.sinc {
            let mut h = self.hist_pool.pop().unwrap_or_else(History::new);
            h.invalidate();
            Some(h)
        } else {
            None
        };
        let mut v = Voice {
            id: c.voice,
            presentation: c.flags & FLAG_PRESENTATION != 0,
            stereo: data.channels > 1,
            frames,
            // Negative: it starts that many source frames later.
            pos,
            cue: 0.0,
            base_step,
            reader: Reader::with_rt(data, self.rt.is_some()),
            pitch: 1.0,
            looping: false,
            loop_start: 0,
            loop_end: frames,
            gain: 1.0,
            pan: 0.0,
            bus: 0,
            cur: [0.0; 4],
            inc: [0.0; 4],
            target: [0.0; 4],
            ramp: 0,
            stopping: false,
            done: false,
            lp: OnePole::default(),
            hrtf: None,
            hist,
            viseme_slot: None,
            viseme_lp_low: 0.0,
            viseme_lp_mid: 0.0,
        };
        v.apply(c);
        if v.bus == crate::schema::Bus::Voice as usize
            && let Some(stats) = self.atomic_stats.as_deref()
        {
            v.viseme_slot = stats.claim_viseme(v.id);
        }
        v.lp.set(c.lowpass, self.desc.sample_rate as f32, 0);
        if v.looping && v.pos >= v.loop_end as f64 {
            let span = (v.loop_end - v.loop_start) as f64;
            v.pos = v.loop_start as f64 + (v.pos - v.loop_start as f64) % span;
        }
        // A voice resumed mid-sound (a resync) fades in; a fresh one starts
        // at full gain so its attack is kept.
        v.retarget(&buses, if c.position > 0.0 { RAMP_FRAMES } else { 0 });
        if self.rt.is_some() && self.voices.len() >= self.voices.capacity() {
            // Never grow `voices` on the RT thread; recycle the oldest voice slot.
            return;
        }
        if let Some(synth) = synth {
            // The frame of the world's time it is first heard at.
            let wait = (-c.position / step).max(0.0);
            let clock = self.world_frame(c.tick) + late + wait.ceil() as u64;
            (v.reader.synth).start(&synth, c.voice, clock, &mut self.synth_pool);
        }
        self.voices.push(v);
        self.stats.voices_peak = self.stats.voices_peak.max(self.voices.len() as u32);
    }

    #[allow(clippy::vec_box)]
    fn recycle_voice_dsp(
        v: &mut Voice,
        hist_pool: &mut Vec<History>,
        hrtf_pool: &mut Vec<Box<Hrtf>>,
        synth_pool: &mut LayerPool,
        atomic_stats: Option<&AtomicMixStats>,
    ) {
        v.reader.synth.stop(synth_pool);
        if let Some(slot) = v.viseme_slot.take()
            && let Some(stats) = atomic_stats
        {
            stats.release_viseme(slot);
        }
        if let Some(h) = v.hist.take()
            && hist_pool.len() < hist_pool.capacity()
        {
            hist_pool.push(h);
        }
        if let Some(h) = v.hrtf.take()
            && hrtf_pool.len() < hrtf_pool.capacity()
        {
            hrtf_pool.push(h);
        }
    }

    fn mix(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        // What stopped with the clock and has faded out stands where it is.
        let still: [bool; MAX_BUSES] = std::array::from_fn(|b| self.held && !self.goes_on(b));
        let routed = self.reverb_active || self.chains.iter().any(|c| c.active);
        if !routed {
            // No inserts anywhere: every voice straight into the output.
            let sinc = self.sinc;
            let hist_pool = &mut self.hist_pool;
            let hrtf_pool = &mut self.hrtf_pool;
            let synth_pool = &mut self.synth_pool;
            let atomic_stats = self.atomic_stats.as_deref();
            let mut rt_decode = self.rt.as_mut().map(|rt| RtDecodeTx {
                tx: &mut rt.rt_to_decode,
                dropped: &rt.telemetry.dropped_decode,
            });
            self.voices.retain_mut(|v| {
                let keep =
                    v.stands(&still) || v.render_add(out, sinc, rt_decode.as_mut(), atomic_stats);
                if !keep {
                    Self::recycle_voice_dsp(v, hist_pool, hrtf_pool, synth_pool, atomic_stats);
                }
                keep
            });
            if let Some(stats) = &self.atomic_stats {
                let (peak, rms) = meter_stereo(out);
                stats.store_bus_meter(0, peak, rms);
            }
        } else {
            self.mix_buses(out, &still);
        }
        if self.desc.limiter {
            self.stats.limited += self.limiter.process(out);
        }
        if let Some(l) = &self.listen {
            l.record(out, self.desc.sample_rate);
        }
    }

    /// Voices into their buses; each bus's inserts, topological sidechain
    /// ducking (across all 16 buses `0..MAX_BUSES`) and reverb send; the sum,
    /// the reverb's return and master's inserts into `out`.
    fn mix_buses(&mut self, out: &mut [f32], still: &[bool; MAX_BUSES]) {
        let n = out.len();
        let mut buf = std::mem::take(&mut self.bus_out);
        let mut bus_active = [false; MAX_BUSES];
        bus_active[0] = true;
        for b in 0..MAX_BUSES {
            if self.chains[b].active {
                bus_active[b] = true;
            }
        }
        for v in &self.voices {
            bus_active[v.bus] = true;
        }
        // Propagate active child buses up to their parents before zeroing.
        for b in (BUS_COUNT..MAX_BUSES).rev() {
            if bus_active[b] {
                bus_active[self.parents[b]] = true;
            }
        }
        for b in 0..MAX_BUSES {
            if bus_active[b] {
                buf[b].clear();
                buf[b].resize(n, 0.0);
            }
        }
        let sinc = self.sinc;
        let hist_pool = &mut self.hist_pool;
        let hrtf_pool = &mut self.hrtf_pool;
        let synth_pool = &mut self.synth_pool;
        let atomic_stats = self.atomic_stats.as_deref();
        let mut rt_decode = self.rt.as_mut().map(|rt| RtDecodeTx {
            tx: &mut rt.rt_to_decode,
            dropped: &rt.telemetry.dropped_decode,
        });
        self.voices.retain_mut(|v| {
            let keep = v.stands(still)
                || v.render_add(&mut buf[v.bus], sinc, rt_decode.as_mut(), atomic_stats);
            if !keep {
                Self::recycle_voice_dsp(v, hist_pool, hrtf_pool, synth_pool, atomic_stats);
            }
            keep
        });
        let reverb_active = self.reverb_active;
        if reverb_active {
            self.send.clear();
            self.send.resize(n, 0.0);
        }

        // Identify which buses are referenced as a sidechain duck key by any bus.
        let mut key_needed = [false; MAX_BUSES];
        for c in &self.chains {
            if let Some(k) = c.duck.key
                && k < MAX_BUSES
            {
                key_needed[k] = true;
            }
        }
        let mut key_ready = [false; MAX_BUSES];
        for (k, peaks) in self.keys.iter_mut().enumerate() {
            peaks.clear();
            if key_needed[k] && !bus_active[k] {
                peaks.resize(n / 2, 0.0);
                key_ready[k] = true;
            }
        }

        // Pass 1: Non-ducked user buses (15..=4) run their inserts first and sum
        // into their parents, capturing sidechain key peaks before parent folding.
        for b in (BUS_COUNT..MAX_BUSES).rev() {
            if self.chains[b].duck.key.is_some() {
                continue;
            }
            if !bus_active[b] {
                if let Some(stats) = &self.atomic_stats {
                    stats.store_bus_meter(b, 0.0, 0.0);
                }
                continue;
            }
            if key_needed[b] && !key_ready[b] {
                record_key_peaks(&buf[b], &mut self.keys[b]);
                key_ready[b] = true;
            }
            let chain = &mut self.chains[b];
            let send = if reverb_active { chain.reverb } else { 0.0 };
            if chain.active {
                for f in buf[b].as_chunks_mut::<2>().0 {
                    (f[0], f[1]) = chain.process(f[0], f[1]);
                }
            }
            if let Some(stats) = &self.atomic_stats {
                let (peak, rms) = meter_stereo(&buf[b]);
                stats.store_bus_meter(b, peak, rms);
            }
            if send > 0.0 {
                for (s, x) in self.send.iter_mut().zip(&buf[b]) {
                    *s += x * send;
                }
            }
            let (low, high) = buf.split_at_mut(b);
            for (o, x) in low[self.parents[b]].iter_mut().zip(&high[0]) {
                *o += x;
            }
        }

        // Pass 2: Capture sidechain key peaks for all built-in buses (0..4) and
        // any remaining uncaptured key buses before ducked buses process.
        for k in 0..MAX_BUSES {
            if key_needed[k] && !key_ready[k] {
                record_key_peaks(&buf[k], &mut self.keys[k]);
                key_ready[k] = true;
            }
        }

        // Pass 3: Ducked user buses (15..=4) apply inserts + sidechain ducking
        // in topological order (highest child -> lower parent).
        for b in (BUS_COUNT..MAX_BUSES).rev() {
            if self.chains[b].duck.key.is_none() {
                continue;
            }
            if !bus_active[b] {
                if let Some(stats) = &self.atomic_stats {
                    stats.store_bus_meter(b, 0.0, 0.0);
                }
                continue;
            }
            let chain = &mut self.chains[b];
            let key = chain.duck.key.map(|k| &self.keys[k]);
            let send = if reverb_active { chain.reverb } else { 0.0 };
            for (i, f) in buf[b].as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let (mut l, mut r) = (f[0], f[1]);
                if chain.active {
                    (l, r) = chain.process(l, r);
                    if let Some(k) = key {
                        let g = chain.duck.gain(k.get(i).copied().unwrap_or(0.0));
                        l *= g;
                        r *= g;
                    }
                }
                f[0] = l;
                f[1] = r;
                if send > 0.0 {
                    self.send[i * 2] += l * send;
                    self.send[i * 2 + 1] += r * send;
                }
            }
            if let Some(stats) = &self.atomic_stats {
                let (peak, rms) = meter_stereo(&buf[b]);
                stats.store_bus_meter(b, peak, rms);
            }
            let (low, high) = buf.split_at_mut(b);
            for (o, x) in low[self.parents[b]].iter_mut().zip(&high[0]) {
                *o += x;
            }
        }

        // Pass 4: Built-in buses [music(1), sfx(2), ui(3), master(0)] apply
        // inserts + sidechain ducking and sum into master(0).
        for b in [1, 2, 3, 0] {
            if !bus_active[b] {
                if let Some(stats) = &self.atomic_stats {
                    stats.store_bus_meter(b, 0.0, 0.0);
                }
                continue;
            }
            let chain = &mut self.chains[b];
            let key = chain.duck.key.map(|k| &self.keys[k]);
            let send = if reverb_active { chain.reverb } else { 0.0 };
            if chain.active || send > 0.0 {
                for (i, f) in buf[b].as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    let (mut l, mut r) = (f[0], f[1]);
                    if chain.active {
                        (l, r) = chain.process(l, r);
                        if let Some(k) = key {
                            let g = chain.duck.gain(k.get(i).copied().unwrap_or(0.0));
                            l *= g;
                            r *= g;
                        }
                    }
                    f[0] = l;
                    f[1] = r;
                    if send > 0.0 {
                        self.send[i * 2] += l * send;
                        self.send[i * 2 + 1] += r * send;
                    }
                }
            }
            if let Some(stats) = &self.atomic_stats {
                let (peak, rms) = meter_stereo(&buf[b]);
                stats.store_bus_meter(b, peak, rms);
            }
            if b != 0 {
                let (master, rest) = buf.split_at_mut(1);
                for (o, x) in master[0].iter_mut().zip(&rest[b - 1]) {
                    *o += x;
                }
            }
        }
        out.copy_from_slice(&buf[0]);
        if reverb_active && let Some(r) = &mut self.reverb {
            r.process_add(&self.send, out);
        }
        self.bus_out = buf;
    }

    /// Renders `out.len() / 2` stereo frames, applying commands at their frames.
    /// Chunks work into `<= RT_MAX_BLOCK` slices so pre-allocated scratch buffers
    /// never grow during RT callbacks.
    pub fn render(&mut self, out: &mut [f32]) {
        self.take_hold();
        let n = out.len() / 2;
        let mut done = 0;
        while done < n {
            while self.pending.front().is_some_and(|t| t.at <= self.frame) {
                let t = self.pending.pop_front().expect("front exists");
                self.apply(t.event);
            }
            let until = self.pending.front().map_or(u64::MAX, |t| t.at);
            let seg = ((until - self.frame) as usize)
                .min(n - done)
                .min(RT_MAX_BLOCK);
            self.mix(&mut out[done * 2..(done + seg) * 2]);
            done += seg;
            self.frame += seg as u64;
            self.stats.frames += seg as u64;
        }
        if let Some(slot) = &self.atomic_stats {
            slot.store(self.stats());
        }
    }

    /// Frames between the mixer's clock and the start of `tick` (0 when
    /// the mixer is ahead or has no anchor yet).
    pub fn frames_until_tick(&self, tick: u64) -> u64 {
        self.frame_of_tick(tick)
            .map_or(0, |f| f.saturating_sub(self.frame))
    }

    /// Renders up to the start of `tick` (a driven mixer: the world's next
    /// tick), appending to `out`, at most `max_frames` frames.
    pub fn render_until_tick(&mut self, tick: u64, max_frames: usize, out: &mut Vec<f32>) -> usize {
        let n = (self.frames_until_tick(tick) as usize).min(max_frames);
        let start = out.len();
        out.resize(start + n * 2, 0.0);
        self.render(&mut out[start..]);
        n
    }

    /// Renders `frames` and drops them (catching up a clock that fell behind).
    pub fn skip(&mut self, frames: usize) {
        let mut scratch = std::mem::take(&mut self.scratch);
        let mut left = frames;
        while left > 0 {
            let n = left.min(1024);
            scratch.resize(n * 2, 0.0);
            self.render(&mut scratch[..n * 2]);
            left -= n;
        }
        self.scratch = scratch;
    }
}

#[inline]
fn record_key_peaks(stereo: &[f32], out: &mut Vec<f32>) {
    out.clear();
    for f in stereo.as_chunks::<2>().0 {
        out.push(f[0].abs().max(f[1].abs()));
    }
}

#[inline]
fn meter_stereo(stereo: &[f32]) -> (f32, f32) {
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f32;
    for &s in stereo {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
        sum_sq += s * s;
    }
    let rms = if stereo.is_empty() {
        0.0
    } else {
        (sum_sq / stereo.len() as f32).sqrt()
    };
    (peak, rms)
}

#[cfg(test)]
mod ui_duck_tests {
    use super::*;
    use crate::command::{Command, Op, fx};
    use crate::schema::Bus;

    #[test]
    fn ui_duck_multiplies_chain_without_clobbering_user_bus_volume() {
        let bank = SoundBank::new();
        let mut mixer = Mixer::new(MixerDesc::default(), bank);

        // User sets Music bus volume to 0.6.
        let mut bus_cmd = Command::new(Op::Bus, 1);
        bus_cmd.bus = Bus::Music as u8;
        bus_cmd.gain = 0.6;
        mixer.apply(Event::Command(bus_cmd));
        assert!((mixer.chain()[Bus::Music as usize] - 0.6).abs() < 1e-5);

        // Modal opens: UI_DUCK ducks Music to 0.4 -> effective gain = 0.24, user bus stays 0.6.
        let mut duck_cmd = Command::new(Op::Fx, 2);
        duck_cmd.bus = Bus::Music as u8;
        duck_cmd.voice = fx::UI_DUCK;
        duck_cmd.gain = 0.4;
        mixer.apply(Event::Command(duck_cmd));
        assert!((mixer.buses[Bus::Music as usize] - 0.6).abs() < 1e-5);
        assert!((mixer.chain()[Bus::Music as usize] - 0.24).abs() < 1e-5);

        // Modal closes: UI_DUCK returns to 1.0 -> effective gain cleanly restores user 0.6!
        let mut unduck_cmd = Command::new(Op::Fx, 3);
        unduck_cmd.bus = Bus::Music as u8;
        unduck_cmd.voice = fx::UI_DUCK;
        unduck_cmd.gain = 1.0;
        mixer.apply(Event::Command(unduck_cmd));
        assert!((mixer.chain()[Bus::Music as usize] - 0.6).abs() < 1e-5);
    }
}
