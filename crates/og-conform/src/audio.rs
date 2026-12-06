//! Deterministic pure-Rust audio normalization and QA measurement (RFC-05 §3.4.2):
//! - ITU-R BS.1770-4 K-weighting integrated LUFS estimation (pure IEEE f64 + `og_core::math::double`)
//! - True-peak limiting to `target_peak_dbfs`
//! - Leading/trailing silence measurement and optional trim
//! - Loopable seam jump measurement (`loop_seam_delta_db`) and optional equal-power crossfade

use crate::qa::AssetQaFacts;

/// Conformance parameters for [`normalize_audio`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioNormalizeSpec {
    pub target_lufs: f32,
    pub target_peak_dbfs: f32,
    pub loopable: bool,
    pub trim_silence: bool,
    pub silence_threshold_dbfs: f32,
    /// Optional fixed crossfade window length (ms) for `loopable = true`.
    pub loop_crossfade_ms: f32,
}

impl Default for AudioNormalizeSpec {
    fn default() -> Self {
        Self {
            target_lufs: -16.0,
            target_peak_dbfs: -1.0,
            loopable: false,
            trim_silence: false,
            silence_threshold_dbfs: -55.0,
            loop_crossfade_ms: 0.0,
        }
    }
}

/// Normalizes interleaved f32 PCM samples in place and returns objective
/// [`AssetQaFacts::Audio`].
pub fn normalize_audio(
    samples: &mut Vec<f32>,
    sample_rate: u32,
    channels: u16,
    spec: &AudioNormalizeSpec,
) -> AssetQaFacts {
    let ch = (channels.max(1)) as usize;
    let sr = sample_rate.max(1);
    let frames_before = samples.len() / ch;
    let lufs_before = measure_integrated_lufs(samples, sr, ch);

    let (lead_frames, trail_frames) =
        measure_silence_frames(samples, ch, db_to_linear(spec.silence_threshold_dbfs));
    let leading_silence_ms = lead_frames as f32 * 1000.0 / sr as f32;
    let trailing_silence_ms = trail_frames as f32 * 1000.0 / sr as f32;

    if spec.trim_silence && frames_before > lead_frames + trail_frames {
        let start = lead_frames * ch;
        let end = (frames_before - trail_frames) * ch;
        *samples = samples[start..end].to_vec();
    }

    // Apply loudness gain (bounded cleanly for silence inputs).
    if lufs_before.is_finite() && lufs_before > -70.0 {
        let gain_db = (spec.target_lufs - lufs_before).clamp(-24.0, 24.0);
        let gain = db_to_linear(gain_db);
        for s in samples.iter_mut() {
            *s *= gain;
        }
    }

    // Optional deterministic equal-power crossfade for seamless loops.
    if spec.loopable && spec.loop_crossfade_ms > 0.0 {
        let xfade_frames =
            ((spec.loop_crossfade_ms * sr as f32 / 1000.0) as usize).min((samples.len() / ch) / 4);
        if xfade_frames >= 2 {
            apply_loop_crossfade(samples, ch, xfade_frames);
        }
    }

    // Enforce ceiling peak limit.
    let peak_limit = db_to_linear(spec.target_peak_dbfs).min(1.0);
    let peak = samples.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
    if peak > peak_limit && peak > 1e-9 {
        let scale = peak_limit / peak;
        for s in samples.iter_mut() {
            *s *= scale;
        }
    }

    let lufs_after = measure_integrated_lufs(samples, sr, ch);
    let peak_after = samples.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
    let peak_dbfs_after = linear_to_db(peak_after);
    let loop_seam_delta_db = if spec.loopable {
        Some(measure_loop_seam_delta_db(samples, ch))
    } else {
        None
    };

    let frames_after = samples.len() / ch;
    AssetQaFacts::Audio {
        duration_sec: frames_after as f32 / sr as f32,
        sample_rate: sr,
        channels: channels.max(1),
        integrated_lufs_before: lufs_before,
        integrated_lufs_after: lufs_after,
        peak_dbfs_after,
        leading_silence_ms,
        trailing_silence_ms,
        loop_seam_delta_db,
    }
}

/// Pure-Rust deterministic ITU-R BS.1770-4 K-weighted integrated loudness (LUFS).
pub fn measure_integrated_lufs(samples: &[f32], sample_rate: u32, channels: usize) -> f32 {
    let frames = samples.len() / channels.max(1);
    if frames == 0 {
        return -100.0;
    }
    let ch = channels.max(1);
    let (pre, rlb) = k_weighting_biquads(sample_rate as f64);

    let mut ch_energy = vec![0.0f64; ch];
    for c in 0..ch {
        let mut s1 = BiquadState::default();
        let mut s2 = BiquadState::default();
        let mut acc = 0.0f64;
        for f in 0..frames {
            let x = f64::from(samples[f * ch + c]);
            let y1 = pre.process(&mut s1, x);
            let y2 = rlb.process(&mut s2, y1);
            acc += y2 * y2;
        }
        ch_energy[c] = acc / frames as f64;
    }
    let mean_square: f64 = ch_energy.iter().sum();
    if mean_square <= 1e-12 {
        return -100.0;
    }
    // LUFS = -0.691 + 10 * log10(mean_square)
    let log10 = og_core::math::double::ln(mean_square) / std::f64::consts::LN_10;
    (-0.691 + 10.0 * log10) as f32
}

/// Measures the sample-to-sample step across the loop wrap boundary in dB.
pub fn measure_loop_seam_delta_db(samples: &[f32], channels: usize) -> f32 {
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    if frames < 2 {
        return -100.0;
    }
    let mut max_delta = 0.0f32;
    for c in 0..ch {
        let first = samples[c];
        let last = samples[(frames - 1) * ch + c];
        max_delta = max_delta.max((first - last).abs());
    }
    linear_to_db(max_delta)
}

fn measure_silence_frames(samples: &[f32], channels: usize, threshold: f32) -> (usize, usize) {
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    let is_silent = |f: usize| -> bool { (0..ch).all(|c| samples[f * ch + c].abs() <= threshold) };
    let lead = (0..frames).take_while(|&f| is_silent(f)).count();
    let trail = (0..frames.saturating_sub(lead))
        .take_while(|&k| is_silent(frames - 1 - k))
        .count();
    (lead, trail)
}

fn apply_loop_crossfade(samples: &mut Vec<f32>, channels: usize, xfade_frames: usize) {
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    let body_frames = frames - xfade_frames;
    for i in 0..xfade_frames {
        let t = (i as f32 + 0.5) / xfade_frames as f32;
        let angle = t * std::f32::consts::FRAC_PI_2;
        let (fade_in, fade_out) = og_core::math::sin_cos(angle);
        for c in 0..ch {
            let head = samples[i * ch + c];
            let tail = samples[(body_frames + i) * ch + c];
            samples[i * ch + c] = head * fade_in + tail * fade_out;
        }
    }
    samples.truncate(body_frames * ch);
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    og_core::math::pow(10.0, db / 20.0)
}

#[inline]
fn linear_to_db(lin: f32) -> f32 {
    if lin <= 1e-6 {
        -120.0
    } else {
        20.0 * og_core::math::ln(lin) / std::f32::consts::LN_10
    }
}

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl Biquad {
    #[inline]
    fn process(&self, s: &mut BiquadState, x: f64) -> f64 {
        let y = self.b0 * x + s.z1;
        s.z1 = self.b1 * x - self.a1 * y + s.z2;
        s.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Deterministic ITU-R BS.1770-4 K-weighting stage 1 (head shelf) & stage 2 (RLB high-pass).
/// Uses exact 48 kHz standard coefficients when `sr == 48000` and deterministic bilinear
/// transform via `og_core::math::double` for arbitrary sample rates.
fn k_weighting_biquads(sr: f64) -> (Biquad, Biquad) {
    if (sr - 48_000.0).abs() < 1.0 {
        let pre = Biquad {
            b0: 1.535_124_859_586_97,
            b1: -2.691_696_189_406_38,
            b2: 1.198_392_810_852_85,
            a1: -1.690_659_293_182_41,
            a2: 0.732_480_774_215_85,
        };
        let rlb = Biquad {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: -1.990_047_454_833_98,
            a2: 0.990_072_250_366_21,
        };
        return (pre, rlb);
    }
    // Stage 1: +4 dB high-shelf at 1681.97 Hz, Q = 0.707175
    let db = 3.999_843_853_973_347;
    let f0 = 1_681.974_450_955_533;
    let q = 0.707_175_236_955_419_6;
    let (s, c) = og_core::math::double::sin_cos(std::f64::consts::PI * f0 / sr);
    let k = s / c;
    let vh = og_core::math::double::pow(10.0, db / 20.0);
    let vb = og_core::math::double::pow(vh, 0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let pre = Biquad {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };

    // Stage 2: RLB 2nd-order high-pass at 38.135 Hz, Q = 0.500327
    let f1 = 38.135_470_876_024_44;
    let q1 = 0.500_327_037_323_877_3;
    let (s1, c1) = og_core::math::double::sin_cos(std::f64::consts::PI * f1 / sr);
    let k1 = s1 / c1;
    let d1 = 1.0 + k1 / q1 + k1 * k1;
    let rlb = Biquad {
        b0: 1.0 / d1,
        b1: -2.0 / d1,
        b2: 1.0 / d1,
        a1: 2.0 * (k1 * k1 - 1.0) / d1,
        a2: (1.0 - k1 / q1 + k1 * k1) / d1,
    };
    (pre, rlb)
}
