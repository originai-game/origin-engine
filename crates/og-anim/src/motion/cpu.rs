//! The student and the decoder on the CPU, in f32 over PyTorch weight
//! layouts: the engine's path and the one every other
//! path is checked against.
//!
//! Every value is the same on every host: each sum runs in one fixed order
//! ([`dot`]: eight lanes, each in increasing index, then a fixed tree), a
//! multiply and an add are never fused (Rust does not contract them, and
//! wasm has no fused operation outside relaxed SIMD), and the one
//! transcendental is og-core's `exp`. A character's generation is a
//! [`Job`] of [`Cpu::units`] units of about equal cost (a half encoder
//! layer, a decoder stage), so a host spreads it over ticks and threads
//! without changing a bit of it.

use og_core::math::exp;

use crate::motion::bundle::Bundle;
use crate::motion::bundle::{BundleError, Config};
use crate::motion::contract::{COUNTS, FRAMES, Inputs, MAX_TOKENS, SLOTS};
use crate::motion::glue::{CODES, HEADS, LOCAL_FEATURES, SLOT_FEATURES, TARGET_FEATURES};
use crate::motion::glue::{DecoderInputs, Statics, StudentInputs, StudentOutput};

/// Lanes of [`dot`]'s accumulator.
const LANES: usize = 8;

/// `Σ a[j]·b[j]` in one fixed order on every target: lane `j mod 8`
/// accumulates its products in increasing `j` (a separate multiply and
/// add), then the lanes are summed in a fixed tree. The lanes are
/// independent, so the compiler vectorises them without reordering.
#[inline(always)]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0.0f32; LANES];
    let (ac, at) = a.as_chunks::<LANES>();
    let (bc, bt) = b.as_chunks::<LANES>();
    for (x, y) in ac.iter().zip(bc) {
        for l in 0..LANES {
            acc[l] += x[l] * y[l];
        }
    }
    for (l, (x, y)) in at.iter().zip(bt).enumerate() {
        acc[l] += x * y;
    }
    fold(acc)
}

#[inline(always)]
fn fold(a: [f32; LANES]) -> f32 {
    ((a[0] + a[4]) + (a[2] + a[6])) + ((a[1] + a[5]) + (a[3] + a[7]))
}

/// Rows of `x` and of the weights a [`block`] takes at a time: eight sums
/// of two vectors each, sixteen accumulators, in the registers of every
/// target (NEON's 32, simd128's and SSE's 16 with their loads).
const BLOCK_ROWS: usize = 2;
const BLOCK_OUTPUTS: usize = 4;

/// [`dot`] of `R` rows of `x` with `O` rows of `w` (all of one length),
/// each sum in [`dot`]'s order, every chunk loaded once for all the sums
/// it is in: the multiplies and adds are lane for lane those of [`dot`],
/// so the target's vectors change no bit.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn block<const R: usize, const O: usize>(x: [&[f32]; R], w: [&[f32]; O]) -> [[f32; O]; R] {
    use std::arch::aarch64::{
        float32x4_t, vaddq_f32, vdupq_n_f32, vld1q_f32, vmulq_f32, vst1q_f32,
    };
    let k = w[0].len();
    let n = k / LANES;
    assert!(x.iter().chain(&w).all(|r| r.len() == k));
    let mut acc = [[[0.0f32; LANES]; O]; R];
    // SAFETY: NEON is in every aarch64 target; every load is of a chunk
    // `j < n` of a row of `k >= n·LANES` floats, checked above.
    unsafe {
        let mut lo = [[vdupq_n_f32(0.0); O]; R];
        let mut hi = lo;
        let (xp, wp) = (x.map(<[f32]>::as_ptr), w.map(<[f32]>::as_ptr));
        for j in 0..n {
            let wl: [float32x4_t; O] = std::array::from_fn(|o| vld1q_f32(wp[o].add(j * LANES)));
            let wh: [float32x4_t; O] = std::array::from_fn(|o| vld1q_f32(wp[o].add(j * LANES + 4)));
            for r in 0..R {
                let xl = vld1q_f32(xp[r].add(j * LANES));
                let xh = vld1q_f32(xp[r].add(j * LANES + 4));
                for o in 0..O {
                    lo[r][o] = vaddq_f32(lo[r][o], vmulq_f32(xl, wl[o]));
                    hi[r][o] = vaddq_f32(hi[r][o], vmulq_f32(xh, wh[o]));
                }
            }
        }
        for r in 0..R {
            for o in 0..O {
                vst1q_f32(acc[r][o].as_mut_ptr(), lo[r][o]);
                vst1q_f32(acc[r][o].as_mut_ptr().add(4), hi[r][o]);
            }
        }
    }
    finish(x, w, n * LANES, acc)
}

/// [`block`] in wasm's simd128, strictly gated on `target_feature = "simd128"`.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[inline(always)]
fn block<const R: usize, const O: usize>(x: [&[f32]; R], w: [&[f32]; O]) -> [[f32; O]; R] {
    use std::arch::wasm32::{f32x4_add, f32x4_mul, f32x4_splat, v128, v128_load, v128_store};
    let k = w[0].len();
    let n = k / LANES;
    assert!(x.iter().chain(&w).all(|r| r.len() == k));
    let mut acc = [[[0.0f32; LANES]; O]; R];
    // SAFETY: every load is of a chunk `j < n` of a row of `k >= n·LANES`
    // floats, checked above; v128_load and v128_store take any alignment.
    unsafe {
        let mut lo = [[f32x4_splat(0.0); O]; R];
        let mut hi = lo;
        let xp = x.map(|r| r.as_ptr().cast::<v128>());
        let wp = w.map(|r| r.as_ptr().cast::<v128>());
        for j in 0..n {
            let wl: [v128; O] = std::array::from_fn(|o| v128_load(wp[o].add(2 * j)));
            let wh: [v128; O] = std::array::from_fn(|o| v128_load(wp[o].add(2 * j + 1)));
            for r in 0..R {
                let xl = v128_load(xp[r].add(2 * j));
                let xh = v128_load(xp[r].add(2 * j + 1));
                for o in 0..O {
                    lo[r][o] = f32x4_add(lo[r][o], f32x4_mul(xl, wl[o]));
                    hi[r][o] = f32x4_add(hi[r][o], f32x4_mul(xh, wh[o]));
                }
            }
        }
        for r in 0..R {
            for o in 0..O {
                let at = acc[r][o].as_mut_ptr().cast::<v128>();
                v128_store(at, lo[r][o]);
                v128_store(at.add(1), hi[r][o]);
            }
        }
    }
    finish(x, w, n * LANES, acc)
}

/// [`block`] on `x86_64` with AVX (strictly non-FMA `_mm256_mul_ps` +
/// `_mm256_add_ps`, lane for lane identical to [`dot`]).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn block_avx<const R: usize, const O: usize>(
    x: [&[f32]; R],
    w: [&[f32]; O],
) -> [[f32; O]; R] {
    use std::arch::x86_64::{
        __m256, _mm256_add_ps, _mm256_loadu_ps, _mm256_mul_ps, _mm256_setzero_ps, _mm256_storeu_ps,
    };
    let k = w[0].len();
    let n = k / LANES;
    assert!(x.iter().chain(&w).all(|r| r.len() == k));
    let mut acc = [[[0.0f32; LANES]; O]; R];
    // SAFETY: Caller verified `avx` via `is_x86_feature_detected!("avx")`;
    // every load reads 8 f32s within `k >= n * LANES` checked above.
    unsafe {
        let mut sums = [[_mm256_setzero_ps(); O]; R];
        let (xp, wp) = (x.map(<[f32]>::as_ptr), w.map(<[f32]>::as_ptr));
        for j in 0..n {
            let off = j * LANES;
            let wv: [__m256; O] = std::array::from_fn(|o| _mm256_loadu_ps(wp[o].add(off)));
            for r in 0..R {
                let xv = _mm256_loadu_ps(xp[r].add(off));
                for o in 0..O {
                    sums[r][o] = _mm256_add_ps(sums[r][o], _mm256_mul_ps(xv, wv[o]));
                }
            }
        }
        for r in 0..R {
            for o in 0..O {
                _mm256_storeu_ps(acc[r][o].as_mut_ptr(), sums[r][o]);
            }
        }
    }
    finish(x, w, n * LANES, acc)
}

/// [`block`] on `x86_64` with baseline SSE2 (non-FMA `_mm_mul_ps` +
/// `_mm_add_ps`, lane for lane identical to [`dot`]).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn block_sse2<const R: usize, const O: usize>(
    x: [&[f32]; R],
    w: [&[f32]; O],
) -> [[f32; O]; R] {
    use std::arch::x86_64::{
        __m128, _mm_add_ps, _mm_loadu_ps, _mm_mul_ps, _mm_setzero_ps, _mm_storeu_ps,
    };
    let k = w[0].len();
    let n = k / LANES;
    assert!(x.iter().chain(&w).all(|r| r.len() == k));
    let mut acc = [[[0.0f32; LANES]; O]; R];
    // SAFETY: SSE2 is guaranteed on all x86_64 targets; every load reads 4 f32s
    // within `k >= n * LANES` checked above.
    unsafe {
        let mut lo = [[_mm_setzero_ps(); O]; R];
        let mut hi = lo;
        let (xp, wp) = (x.map(<[f32]>::as_ptr), w.map(<[f32]>::as_ptr));
        for j in 0..n {
            let off = j * LANES;
            let wl: [__m128; O] = std::array::from_fn(|o| _mm_loadu_ps(wp[o].add(off)));
            let wh: [__m128; O] = std::array::from_fn(|o| _mm_loadu_ps(wp[o].add(off + 4)));
            for r in 0..R {
                let xl = _mm_loadu_ps(xp[r].add(off));
                let xh = _mm_loadu_ps(xp[r].add(off + 4));
                for o in 0..O {
                    lo[r][o] = _mm_add_ps(lo[r][o], _mm_mul_ps(xl, wl[o]));
                    hi[r][o] = _mm_add_ps(hi[r][o], _mm_mul_ps(xh, wh[o]));
                }
            }
        }
        for r in 0..R {
            for o in 0..O {
                _mm_storeu_ps(acc[r][o].as_mut_ptr(), lo[r][o]);
                _mm_storeu_ps(acc[r][o].as_mut_ptr().add(4), hi[r][o]);
            }
        }
    }
    finish(x, w, n * LANES, acc)
}

/// [`block`] in portable Rust (non-simd128 wasm and non-x86_64/aarch64 fallback).
#[cfg(not(any(
    target_arch = "aarch64",
    target_arch = "x86_64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
#[inline(always)]
fn block<const R: usize, const O: usize>(x: [&[f32]; R], w: [&[f32]; O]) -> [[f32; O]; R] {
    let k = w[0].len();
    let n = k / LANES;
    let xc = x.map(|r| &r.as_chunks::<LANES>().0[..n]);
    let wc = w.map(|r| &r.as_chunks::<LANES>().0[..n]);
    let mut acc = [[[0.0f32; LANES]; O]; R];
    for j in 0..n {
        let ws: [[f32; LANES]; O] = std::array::from_fn(|o| wc[o][j]);
        for r in 0..R {
            let xs = xc[r][j];
            for o in 0..O {
                for l in 0..LANES {
                    acc[r][o][l] += xs[l] * ws[o][l];
                }
            }
        }
    }
    finish(x, w, n * LANES, acc)
}

/// A [`block`]'s end: the products past the last whole chunk into lanes
/// 0.., as [`dot`] adds them, then each sum's [`fold`].
#[inline(always)]
fn finish<const R: usize, const O: usize>(
    x: [&[f32]; R],
    w: [&[f32]; O],
    whole: usize,
    mut acc: [[[f32; LANES]; O]; R],
) -> [[f32; O]; R] {
    for j in whole..w[0].len() {
        for r in 0..R {
            for o in 0..O {
                acc[r][o][j - whole] += x[r][j] * w[o][j];
            }
        }
    }
    acc.map(|r| r.map(fold))
}

/// `y[r,o] = b[o] + Σk x[r,k]·w[o,k]` for `rows` rows, each sum a [`dot`],
/// in [`block`]s of [`BLOCK_ROWS`] rows by [`BLOCK_OUTPUTS`] outputs (and
/// single rows and outputs at the edges); a row's values never depend on
/// the rows beside it.
pub(crate) fn linear(x: &[f32], rows: usize, w: &[f32], b: &[f32]) -> Vec<f32> {
    let mut y = Vec::new();
    linear_into(x, rows, w, b, &mut y);
    y
}

fn linear_into(x: &[f32], rows: usize, w: &[f32], b: &[f32], y: &mut Vec<f32>) {
    let out = b.len();
    let k = w.len() / out;
    debug_assert_eq!(x.len(), rows * k);
    y.clear();
    y.resize(rows * out, 0.0);
    let row = |r: usize| &x[r * k..(r + 1) * k];
    let weights = |o: usize| &w[o * k..(o + 1) * k];
    let mut put = |r: usize, o: usize, v: f32| y[r * out + o] = b[o] + v;
    #[cfg(target_arch = "x86_64")]
    let use_avx = std::arch::is_x86_feature_detected!("avx");
    let mut o = 0;
    while o < out {
        let outputs = if o + BLOCK_OUTPUTS <= out {
            BLOCK_OUTPUTS
        } else {
            1
        };
        let mut r = 0;
        while r < rows {
            let rs = if r + BLOCK_ROWS <= rows {
                BLOCK_ROWS
            } else {
                1
            };
            macro_rules! run {
                ($rs:literal, $os:literal) => {{
                    let xs = std::array::from_fn(|i| row(r + i));
                    let ws = std::array::from_fn(|i| weights(o + i));
                    #[cfg(target_arch = "x86_64")]
                    let s = if use_avx {
                        // SAFETY: `use_avx` checked `is_x86_feature_detected!("avx")` once above.
                        unsafe { block_avx::<$rs, $os>(xs, ws) }
                    } else {
                        // SAFETY: SSE2 is part of the baseline x86_64 ABI.
                        unsafe { block_sse2::<$rs, $os>(xs, ws) }
                    };
                    #[cfg(not(target_arch = "x86_64"))]
                    let s = block::<$rs, $os>(xs, ws);
                    for (i, v) in s.iter().enumerate() {
                        for (j, v) in v.iter().enumerate() {
                            put(r + i, o + j, *v);
                        }
                    }
                }};
            }
            match (rs, outputs) {
                (BLOCK_ROWS, BLOCK_OUTPUTS) => run!(2, 4),
                (BLOCK_ROWS, _) => run!(2, 1),
                (_, BLOCK_OUTPUTS) => run!(1, 4),
                _ => run!(1, 1),
            }
            r += rs;
        }
        o += outputs;
    }
}

/// Fixed-order 4-lane pairwise sum matching [`dot`]'s deterministic reduction.
#[inline(always)]
fn fold4(a: [f32; 4]) -> f32 {
    (a[0] + a[2]) + (a[1] + a[3])
}

pub(crate) fn layer_norm(x: &mut [f32], width: usize, w: &[f32], b: &[f32]) {
    for row in x.chunks_exact_mut(width) {
        let mut sum_acc = [0.0f32; 4];
        let (chunks, tail) = row.as_chunks::<4>();
        for c in chunks {
            sum_acc[0] += c[0];
            sum_acc[1] += c[1];
            sum_acc[2] += c[2];
            sum_acc[3] += c[3];
        }
        for (l, &v) in tail.iter().enumerate() {
            sum_acc[l] += v;
        }
        let mean = fold4(sum_acc) / width as f32;
        let mut var_acc = [0.0f32; 4];
        for c in chunks {
            let d0 = c[0] - mean;
            let d1 = c[1] - mean;
            let d2 = c[2] - mean;
            let d3 = c[3] - mean;
            var_acc[0] += d0 * d0;
            var_acc[1] += d1 * d1;
            var_acc[2] += d2 * d2;
            var_acc[3] += d3 * d3;
        }
        for (l, &v) in tail.iter().enumerate() {
            let d = v - mean;
            var_acc[l] += d * d;
        }
        let inv = 1.0 / (fold4(var_acc) / width as f32 + 1e-5).sqrt();
        for i in 0..width {
            row[i] = (row[i] - mean) * inv * w[i] + b[i];
        }
    }
}

fn relu(x: &mut [f32]) {
    for v in x.iter_mut() {
        *v = v.max(0.0);
    }
}

/// Reusable scratch buffers for encoder layers and `DoubleCondDecoder` 1D
/// convolutions (zero per-unit heap allocations during [`Cpu::run`]).
#[derive(Default)]
struct ConvScratch {
    cols: Vec<f32>,
    ty: Vec<f32>,
    tmp: Vec<f32>,
    tmp2: Vec<f32>,
    h: Vec<f32>,
    qkv: Vec<f32>,
    attended: Vec<f32>,
    projected: Vec<f32>,
    fused: Vec<f32>,
    rows: Vec<f32>,
    mask_tmp: Vec<f32>,
}

/// `x [C,T]`, `w [O,C,K]`, 'same' padding (`dilation · (K/2)` zeros each
/// side): gathers taps into `scratch.cols`, runs [`linear_into`] into
/// `scratch.ty`, and transposes into `out [O,T]`.
#[allow(clippy::too_many_arguments)]
fn conv1d_into(
    x: &[f32],
    t: usize,
    w: &[f32],
    b: &[f32],
    kernel: usize,
    dilation: usize,
    scratch: &mut ConvScratch,
    out: &mut Vec<f32>,
) {
    let out_ch = b.len();
    let channels = x.len() / t;
    let pad = (dilation * (kernel / 2)) as isize;
    let taps = channels * kernel;
    scratch.cols.clear();
    scratch.cols.resize(t * taps, 0.0);
    for s in 0..t {
        let row = &mut scratch.cols[s * taps..(s + 1) * taps];
        for c in 0..channels {
            for k in 0..kernel {
                let at = s as isize + (k * dilation) as isize - pad;
                if at >= 0 && (at as usize) < t {
                    row[c * kernel + k] = x[c * t + at as usize];
                }
            }
        }
    }
    linear_into(&scratch.cols, t, w, b, &mut scratch.ty);
    out.clear();
    out.resize(out_ch * t, 0.0);
    for s in 0..t {
        for o in 0..out_ch {
            out[o * t + s] = scratch.ty[s * out_ch + o];
        }
    }
}

struct LinearWeight {
    w: Vec<f32>,
    b: Vec<f32>,
}

struct StudentWeights {
    slot_pos: Vec<f32>,
    cls: Vec<f32>,
    queries: Vec<f32>,
    slot_in: LinearWeight,
    allowed_in: LinearWeight,
    count_emb: Vec<f32>,
    norm: LinearWeight,
    count_out: LinearWeight,
    root_out: LinearWeight,
    pose_out: LinearWeight,
}

struct ResBlockWeights {
    conv1: LinearWeight,
    conv2: LinearWeight,
}

struct DecoderLevelWeights {
    target_cond: LinearWeight,
    external_cond: LinearWeight,
    blocks: Vec<ResBlockWeights>,
    upsample: LinearWeight,
}

struct DecoderWeights {
    input_conv: LinearWeight,
    levels: Vec<DecoderLevelWeights>,
    mid_conv: LinearWeight,
    out_conv: LinearWeight,
}

struct EncoderLayer {
    norm1: (Vec<f32>, Vec<f32>),
    in_proj: (Vec<f32>, Vec<f32>),
    out_proj: (Vec<f32>, Vec<f32>),
    norm2: (Vec<f32>, Vec<f32>),
    linear1: (Vec<f32>, Vec<f32>),
    linear2: (Vec<f32>, Vec<f32>),
}

/// Both networks' weights, f32, PyTorch layouts — single-copy ownership (1x RAM).
pub struct Cpu {
    config: Config,
    student: StudentWeights,
    layers: Vec<EncoderLayer>,
    decoder: DecoderWeights,
    /// `[26·26]`, true where attention is not allowed.
    mask: Vec<bool>,
}

/// The rows of pass 2 that pass 1 has not computed: the count and the
/// queries. The condition rows read none of them (the mask), so pass 2's
/// condition rows are pass 1's, bit for bit: pass 2 reads their keys and
/// values from pass 1's layers.
const PASS2_ROWS: [usize; 1 + MAX_TOKENS] = {
    let mut rows = [1; 1 + MAX_TOKENS];
    let mut i = 0;
    while i < MAX_TOKENS {
        rows[1 + i] = 2 + SLOTS + i;
        i += 1;
    }
    rows
};

/// One character's generation on the CPU, run unit by unit
/// ([`Cpu::run`]): pass 1's half layers, pass 2's, then the decoder's
/// stages. Its result never depends on how its units were spread.
pub struct Job {
    unit: usize,
    inputs: Inputs,
    student_inputs: StudentInputs,
    /// Pass 1's rows `[9,w]`, then pass 2's `[17,w]`.
    x: Vec<f32>,
    /// Pass 1's keys and values of the condition rows, by layer: `[9,2w]`.
    kv: Vec<Vec<f32>>,
    student: Option<StudentOutput>,
    decoder: Option<(DecoderInputs, Vec<f32>, Vec<f32>)>,
    conv_scratch: ConvScratch,
    local: Option<Vec<f32>>,
}

impl Job {
    /// Its units still to run.
    pub fn left(&self, cpu: &Cpu) -> usize {
        cpu.units() - self.unit
    }

    /// The student's output and the decoder's `[64,365]` (n = 1), once
    /// every unit has run.
    pub fn result(&self) -> Option<(&StudentOutput, &[f32])> {
        Some((self.student.as_ref()?, self.local.as_deref()?))
    }
}

pub(crate) const SEQUENCE: usize = 2 + SLOTS + MAX_TOKENS;
/// The rows of the sequence that read only each other: CLS and the slots.
pub(crate) const CONDITION_ROWS: [usize; 9] = [0, 2, 3, 4, 5, 6, 7, 8, 9];

/// Precomputed sequence-ordered key sources for pass 1 (`CONDITION_ROWS`) and
/// pass 2 (`PASS2_ROWS` merged with cached `CONDITION_ROWS`): `(krow, from_cached, index)`.
const PASS1_KEY_ORDER: [(usize, bool, usize); 9] = {
    let mut out = [(0usize, false, 0usize); 9];
    let mut i = 0;
    while i < 9 {
        out[i] = (CONDITION_ROWS[i], false, i);
        i += 1;
    }
    out
};

const PASS2_KEY_ORDER: [(usize, bool, usize); SEQUENCE] = {
    let mut out = [(0usize, false, 0usize); SEQUENCE];
    let mut ci = 0;
    let mut pi = 0;
    let mut k = 0;
    while k < SEQUENCE {
        if ci < 9 && (pi > MAX_TOKENS || CONDITION_ROWS[ci] < PASS2_ROWS[pi]) {
            out[k] = (CONDITION_ROWS[ci], true, ci);
            ci += 1;
        } else {
            out[k] = (PASS2_ROWS[pi], false, pi);
            pi += 1;
        }
        k += 1;
    }
    out
};

/// The tensors of both networks with their expected shapes, by name.
pub(crate) fn tensor_shapes(config: &Config) -> Vec<(String, Vec<usize>)> {
    let s = &config.student;
    let (w, ff) = (s.width, s.width * s.ff);
    let mut shapes: Vec<(String, Vec<usize>)> = vec![
        ("student.slot_pos".into(), vec![SLOTS, w]),
        ("student.cls".into(), vec![w]),
        ("student.queries".into(), vec![MAX_TOKENS, w]),
        ("student.attn_mask".into(), vec![SEQUENCE, SEQUENCE]),
        ("student.slot_in.weight".into(), vec![w, SLOT_FEATURES]),
        ("student.slot_in.bias".into(), vec![w]),
        ("student.allowed_in.weight".into(), vec![w, COUNTS]),
        ("student.allowed_in.bias".into(), vec![w]),
        ("student.count_emb.weight".into(), vec![COUNTS, w]),
        ("student.norm.weight".into(), vec![w]),
        ("student.norm.bias".into(), vec![w]),
        ("student.count_out.weight".into(), vec![COUNTS + 1, w]),
        ("student.count_out.bias".into(), vec![COUNTS + 1]),
        ("student.root_out.weight".into(), vec![20, w]),
        ("student.root_out.bias".into(), vec![20]),
        ("student.pose_out.weight".into(), vec![HEADS * CODES, w]),
        ("student.pose_out.bias".into(), vec![HEADS * CODES]),
    ];
    for l in 0..s.layers {
        let p = format!("student.encoder.layers.{l}.");
        for (name, shape) in [
            ("self_attn.in_proj_weight", vec![3 * w, w]),
            ("self_attn.in_proj_bias", vec![3 * w]),
            ("self_attn.out_proj.weight", vec![w, w]),
            ("self_attn.out_proj.bias", vec![w]),
            ("linear1.weight", vec![ff, w]),
            ("linear1.bias", vec![ff]),
            ("linear2.weight", vec![w, ff]),
            ("linear2.bias", vec![w]),
            ("norm1.weight", vec![w]),
            ("norm1.bias", vec![w]),
            ("norm2.weight", vec![w]),
            ("norm2.bias", vec![w]),
        ] {
            shapes.push((format!("{p}{name}"), shape));
        }
    }
    let d = &config.decoder;
    let dw = d.width;
    let mut conv = |name: String, o: usize, c: usize, k: usize| {
        shapes.push((format!("{name}.weight"), vec![o, c, k]));
        shapes.push((format!("{name}.bias"), vec![o]));
    };
    conv("decoder.model.0".into(), dw, d.output_emb_width, 3);
    for i in 0..d.down_t {
        for b in 0..d.depth {
            conv(
                format!("decoder.model.{}.0.model.{b}.conv1", i + 2),
                dw,
                dw,
                3,
            );
            conv(
                format!("decoder.model.{}.0.model.{b}.conv2", i + 2),
                dw,
                dw,
                1,
            );
        }
        conv(format!("decoder.model.{}.2", i + 2), dw, dw, 3);
    }
    conv(format!("decoder.model.{}", 2 + d.down_t), dw, dw, 3);
    conv(
        format!("decoder.model.{}", 4 + d.down_t),
        d.input_emb_width,
        dw,
        3,
    );
    for i in 0..d.down_t {
        let per = 1 << (d.down_t - i);
        shapes.push((
            format!("decoder.external_cond_blocks.{}.weight", 2 * i),
            vec![dw, per * d.external_cond_dim + dw],
        ));
        shapes.push((
            format!("decoder.external_cond_blocks.{}.bias", 2 * i),
            vec![dw],
        ));
        shapes.push((
            format!("decoder.target_cond_blocks.{}.weight", 2 * i),
            vec![dw / per, d.target_cond_dim],
        ));
        shapes.push((
            format!("decoder.target_cond_blocks.{}.bias", 2 * i),
            vec![dw / per],
        ));
    }
    shapes
}

/// The configuration both paths support: the teacher decoder's fixed sizes.
pub(crate) fn check_config(config: &Config) -> Result<(), BundleError> {
    let d = &config.decoder;
    let bad = |what: &str| {
        Err(BundleError::Header(format!(
            "unsupported architecture: {what}"
        )))
    };
    if d.input_emb_width != LOCAL_FEATURES
        || d.output_emb_width != HEADS * 32
        || d.target_cond_dim != TARGET_FEATURES
    {
        return bad("decoder sizes");
    }
    if d.external_cond_dim != 2 || d.cond_fusion_last_layer || FRAMES != MAX_TOKENS << d.down_t {
        return bad("decoder conditions");
    }
    if !d.width.is_multiple_of(1 << d.down_t)
        || !config.student.width.is_multiple_of(config.student.heads)
    {
        return bad("widths");
    }
    Ok(())
}

impl Cpu {
    /// Builds [`Cpu`] by consuming `bundle` (moving weight buffers once for 1x RAM).
    pub fn from_bundle(mut bundle: Bundle) -> Result<Cpu, BundleError> {
        let config = bundle.config.clone();
        Self::build(config, |name, shape| bundle.take(name, shape))
    }

    /// Builds [`Cpu`] from a borrowed `bundle` (clones weights once into structured fields).
    pub fn new(bundle: &Bundle) -> Result<Cpu, BundleError> {
        let config = bundle.config.clone();
        Self::build(config, |name, shape| {
            bundle.get(name, shape).map(|s| s.to_vec())
        })
    }

    fn build(
        config: Config,
        mut take: impl FnMut(&str, &[usize]) -> Result<Vec<f32>, BundleError>,
    ) -> Result<Cpu, BundleError> {
        check_config(&config)?;
        let s = &config.student;
        let (w, ff) = (s.width, s.width * s.ff);
        let student = StudentWeights {
            slot_pos: take("student.slot_pos", &[SLOTS, w])?,
            cls: take("student.cls", &[w])?,
            queries: take("student.queries", &[MAX_TOKENS, w])?,
            slot_in: LinearWeight {
                w: take("student.slot_in.weight", &[w, SLOT_FEATURES])?,
                b: take("student.slot_in.bias", &[w])?,
            },
            allowed_in: LinearWeight {
                w: take("student.allowed_in.weight", &[w, COUNTS])?,
                b: take("student.allowed_in.bias", &[w])?,
            },
            count_emb: take("student.count_emb.weight", &[COUNTS, w])?,
            norm: LinearWeight {
                w: take("student.norm.weight", &[w])?,
                b: take("student.norm.bias", &[w])?,
            },
            count_out: LinearWeight {
                w: take("student.count_out.weight", &[COUNTS + 1, w])?,
                b: take("student.count_out.bias", &[COUNTS + 1])?,
            },
            root_out: LinearWeight {
                w: take("student.root_out.weight", &[20, w])?,
                b: take("student.root_out.bias", &[20])?,
            },
            pose_out: LinearWeight {
                w: take("student.pose_out.weight", &[HEADS * CODES, w])?,
                b: take("student.pose_out.bias", &[HEADS * CODES])?,
            },
        };
        let mask_raw = take("student.attn_mask", &[SEQUENCE, SEQUENCE])?;
        let mask = mask_raw.into_iter().map(|v| v > 0.5).collect();
        let mut layers = Vec::with_capacity(s.layers);
        for l in 0..s.layers {
            let p = format!("student.encoder.layers.{l}.");
            layers.push(EncoderLayer {
                norm1: (
                    take(&format!("{p}norm1.weight"), &[w])?,
                    take(&format!("{p}norm1.bias"), &[w])?,
                ),
                in_proj: (
                    take(&format!("{p}self_attn.in_proj_weight"), &[3 * w, w])?,
                    take(&format!("{p}self_attn.in_proj_bias"), &[3 * w])?,
                ),
                out_proj: (
                    take(&format!("{p}self_attn.out_proj.weight"), &[w, w])?,
                    take(&format!("{p}self_attn.out_proj.bias"), &[w])?,
                ),
                norm2: (
                    take(&format!("{p}norm2.weight"), &[w])?,
                    take(&format!("{p}norm2.bias"), &[w])?,
                ),
                linear1: (
                    take(&format!("{p}linear1.weight"), &[ff, w])?,
                    take(&format!("{p}linear1.bias"), &[ff])?,
                ),
                linear2: (
                    take(&format!("{p}linear2.weight"), &[w, ff])?,
                    take(&format!("{p}linear2.bias"), &[w])?,
                ),
            });
        }
        let d = &config.decoder;
        let dw = d.width;
        let input_conv = LinearWeight {
            w: take("decoder.model.0.weight", &[dw, d.output_emb_width, 3])?,
            b: take("decoder.model.0.bias", &[dw])?,
        };
        let mut levels = Vec::with_capacity(d.down_t);
        for i in 0..d.down_t {
            let per = 1 << (d.down_t - i);
            let target_cond = LinearWeight {
                w: take(
                    &format!("decoder.target_cond_blocks.{}.weight", 2 * i),
                    &[dw / per, d.target_cond_dim],
                )?,
                b: take(
                    &format!("decoder.target_cond_blocks.{}.bias", 2 * i),
                    &[dw / per],
                )?,
            };
            let external_cond = LinearWeight {
                w: take(
                    &format!("decoder.external_cond_blocks.{}.weight", 2 * i),
                    &[dw, per * d.external_cond_dim + dw],
                )?,
                b: take(
                    &format!("decoder.external_cond_blocks.{}.bias", 2 * i),
                    &[dw],
                )?,
            };
            let mut blocks = Vec::with_capacity(d.depth);
            for b in 0..d.depth {
                let p = format!("decoder.model.{}.0.model.{b}.", i + 2);
                blocks.push(ResBlockWeights {
                    conv1: LinearWeight {
                        w: take(&format!("{p}conv1.weight"), &[dw, dw, 3])?,
                        b: take(&format!("{p}conv1.bias"), &[dw])?,
                    },
                    conv2: LinearWeight {
                        w: take(&format!("{p}conv2.weight"), &[dw, dw, 1])?,
                        b: take(&format!("{p}conv2.bias"), &[dw])?,
                    },
                });
            }
            let upsample = LinearWeight {
                w: take(&format!("decoder.model.{}.2.weight", i + 2), &[dw, dw, 3])?,
                b: take(&format!("decoder.model.{}.2.bias", i + 2), &[dw])?,
            };
            levels.push(DecoderLevelWeights {
                target_cond,
                external_cond,
                blocks,
                upsample,
            });
        }
        let mid_conv = LinearWeight {
            w: take(
                &format!("decoder.model.{}.weight", 2 + d.down_t),
                &[dw, dw, 3],
            )?,
            b: take(&format!("decoder.model.{}.bias", 2 + d.down_t), &[dw])?,
        };
        let out_conv = LinearWeight {
            w: take(
                &format!("decoder.model.{}.weight", 4 + d.down_t),
                &[d.input_emb_width, dw, 3],
            )?,
            b: take(
                &format!("decoder.model.{}.bias", 4 + d.down_t),
                &[d.input_emb_width],
            )?,
        };
        let decoder = DecoderWeights {
            input_conv,
            levels,
            mid_conv,
            out_conv,
        };
        Ok(Cpu {
            config,
            student,
            layers,
            decoder,
            mask,
        })
    }

    /// The student's units: two per encoder layer in each of the two passes.
    fn student_units(&self) -> usize {
        4 * self.config.student.layers
    }

    /// The decoder's units: the first convolution, per level its
    /// conditions, residual blocks and upsampling, and the last two
    /// convolutions.
    fn decoder_units(&self) -> usize {
        let d = &self.config.decoder;
        2 + d.down_t * (d.depth + 2)
    }

    /// A [`Job`]'s units, the same for every generation.
    pub fn units(&self) -> usize {
        self.student_units() + self.decoder_units()
    }

    /// One character's generation (`inputs.n` is 1), none of it run yet.
    pub fn job(&self, statics: &Statics, inputs: Inputs) -> Job {
        assert_eq!(inputs.n, 1, "a job is one character's generation");
        let width = self.config.student.width;
        let student_inputs = crate::motion::glue::student_inputs(statics, &inputs);
        let slot_tokens = linear(
            &student_inputs.slots,
            SLOTS,
            &self.student.slot_in.w,
            &self.student.slot_in.b,
        );
        let allowed = linear(
            &student_inputs.allowed,
            1,
            &self.student.allowed_in.w,
            &self.student.allowed_in.b,
        );
        let cls = (0..width).map(|c| self.student.cls[c] + allowed[c]);
        let slots = (0..SLOTS * width).map(|k| slot_tokens[k] + self.student.slot_pos[k]);
        Job {
            unit: 0,
            inputs,
            student_inputs,
            x: cls.chain(slots).collect(),
            kv: Vec::with_capacity(self.layers.len()),
            student: None,
            decoder: None,
            conv_scratch: ConvScratch::default(),
            local: None,
        }
    }

    /// Runs at most `units` of the job's units; answers how many ran.
    pub fn run(&self, statics: &Statics, job: &mut Job, units: usize) -> usize {
        let total = self.units();
        let mut ran = 0;
        while ran < units && job.unit < total {
            self.unit(statics, job);
            job.unit += 1;
            ran += 1;
        }
        ran
    }

    fn unit(&self, statics: &Statics, job: &mut Job) {
        let layers = self.layers.len();
        let u = job.unit;
        if u < 2 * layers {
            let layer = &self.layers[u / 2];
            if u % 2 == 0 {
                let mut kv =
                    Vec::with_capacity(CONDITION_ROWS.len() * 2 * self.config.student.width);
                self.attention(
                    &mut job.x,
                    &CONDITION_ROWS,
                    &PASS1_KEY_ORDER,
                    layer,
                    None,
                    Some(&mut kv),
                    &mut job.conv_scratch,
                );
                job.kv.push(kv);
            } else {
                self.feed_forward(&mut job.x, layer, &mut job.conv_scratch);
            }
            if u == 2 * layers - 1 {
                self.count(job);
            }
        } else if u < 4 * layers {
            let l = (u - 2 * layers) / 2;
            let layer = &self.layers[l];
            if u % 2 == 0 {
                let kv = std::mem::take(&mut job.kv[l]);
                self.attention(
                    &mut job.x,
                    &PASS2_ROWS,
                    &PASS2_KEY_ORDER,
                    layer,
                    Some(&kv),
                    None,
                    &mut job.conv_scratch,
                );
                job.kv[l] = kv;
            } else {
                self.feed_forward(&mut job.x, layer, &mut job.conv_scratch);
            }
            if u == 4 * layers - 1 {
                self.heads(statics, job);
            }
        } else {
            self.decoder_unit(job, u - 4 * layers);
        }
    }

    /// Pass 1's end: the count from CLS, and pass 2's rows (the count's
    /// embedding and the queries).
    fn count(&self, job: &mut Job) {
        let width = self.config.student.width;
        layer_norm(
            &mut job.x,
            width,
            &self.student.norm.w,
            &self.student.norm.b,
        );
        let logits = linear(
            &job.x[..width],
            1,
            &self.student.count_out.w,
            &self.student.count_out.b,
        );
        let allowed = &job.student_inputs.allowed[..COUNTS];
        let index = argmax((0..COUNTS).map(|c| {
            if allowed[c] > 0.0 {
                logits[c]
            } else {
                f32::NEG_INFINITY
            }
        }));
        let count = &self.student.count_emb[index * width..(index + 1) * width];
        job.x = [count, &self.student.queries].concat();
        job.student = Some(StudentOutput {
            counts: vec![(index + 6) as u32],
            root: Vec::new(),
            tokens: Vec::new(),
        });
    }

    /// Pass 2's end: the root path and the tokens (argmax per head, first
    /// maximum on ties), and the decoder's inputs.
    fn heads(&self, statics: &Statics, job: &mut Job) {
        let width = self.config.student.width;
        layer_norm(
            &mut job.x,
            width,
            &self.student.norm.w,
            &self.student.norm.b,
        );
        let queries = &job.x[width..];
        let root = linear(
            queries,
            MAX_TOKENS,
            &self.student.root_out.w,
            &self.student.root_out.b,
        );
        let pose = linear(
            queries,
            MAX_TOKENS,
            &self.student.pose_out.w,
            &self.student.pose_out.b,
        );
        let student = job.student.as_mut().expect("pass 1 ran");
        student.root = root;
        student.tokens = (0..MAX_TOKENS * HEADS)
            .map(|t| argmax(pose[t * CODES..(t + 1) * CODES].iter().copied()) as u32)
            .collect();
        let inputs = crate::motion::glue::decoder_inputs(statics, &job.inputs, student);
        let mask = inputs.token_mask[..MAX_TOKENS].to_vec();
        let mut x = inputs.codes[..160 * MAX_TOKENS].to_vec();
        masked(&mut x, &mask);
        job.decoder = Some((inputs, mask, x));
        job.x = Vec::new();
        job.kv = Vec::new();
    }

    /// One pre-norm encoder layer's attention half on `x`, whose rows are
    /// the sequence's `rows`. Keys and values are `x`'s own and, with
    /// `cached`, the condition rows' from pass 1 (`store` keeps `x`'s).
    /// Every row reads its keys in sequence order, so a row's values are
    /// those of the whole sequence's pass.
    #[allow(clippy::too_many_arguments)]
    fn attention(
        &self,
        x: &mut [f32],
        rows: &[usize],
        key_order: &[(usize, bool, usize)],
        layer: &EncoderLayer,
        cached: Option<&[f32]>,
        store: Option<&mut Vec<f32>>,
        scratch: &mut ConvScratch,
    ) {
        let width = self.config.student.width;
        let heads = self.config.student.heads;
        let dh = width / heads;
        let length = rows.len();
        scratch.h.clear();
        scratch.h.extend_from_slice(x);
        layer_norm(&mut scratch.h, width, &layer.norm1.0, &layer.norm1.1);
        linear_into(
            &scratch.h,
            length,
            &layer.in_proj.0,
            &layer.in_proj.1,
            &mut scratch.qkv,
        );
        let qkv = &scratch.qkv;
        if let Some(store) = store {
            for r in 0..length {
                store.extend_from_slice(&qkv[r * 3 * width + width..(r + 1) * 3 * width]);
            }
        }
        scratch.attended.clear();
        scratch.attended.resize(length * width, 0.0);
        let scale = 1.0 / (dh as f32).sqrt();
        let n_keys = key_order.len();
        let mut scores = [0.0f32; SEQUENCE];
        for head in 0..heads {
            for (qi, &qrow) in rows.iter().enumerate() {
                let q = &qkv[qi * 3 * width + head * dh..qi * 3 * width + head * dh + dh];
                let mut max = f32::NEG_INFINITY;
                for (ki, &(krow, from_cached, idx)) in key_order.iter().enumerate() {
                    let kv = if from_cached {
                        let c = cached.expect("pass 2 cached kv");
                        &c[idx * 2 * width..(idx + 1) * 2 * width]
                    } else {
                        &qkv[idx * 3 * width + width..(idx + 1) * 3 * width]
                    };
                    scores[ki] = if self.mask[qrow * SEQUENCE + krow] {
                        f32::NEG_INFINITY
                    } else {
                        dot(q, &kv[head * dh..head * dh + dh]) * scale
                    };
                    max = max.max(scores[ki]);
                }
                let mut total = 0.0;
                for s in &mut scores[..n_keys] {
                    *s = exp(*s - max);
                    total += *s;
                }
                let out =
                    &mut scratch.attended[qi * width + head * dh..qi * width + head * dh + dh];
                for (ki, &s) in scores[..n_keys].iter().enumerate() {
                    if s == 0.0 {
                        continue;
                    }
                    let (_, from_cached, idx) = key_order[ki];
                    let kv = if from_cached {
                        let c = cached.expect("pass 2 cached kv");
                        &c[idx * 2 * width..(idx + 1) * 2 * width]
                    } else {
                        &qkv[idx * 3 * width + width..(idx + 1) * 3 * width]
                    };
                    let v = &kv[width + head * dh..width + head * dh + dh];
                    let p = s / total;
                    for (o, vv) in out.iter_mut().zip(v) {
                        *o += p * vv;
                    }
                }
            }
        }
        linear_into(
            &scratch.attended,
            length,
            &layer.out_proj.0,
            &layer.out_proj.1,
            &mut scratch.projected,
        );
        for (a, b) in x.iter_mut().zip(&scratch.projected) {
            *a += b;
        }
    }

    /// One pre-norm encoder layer's feed-forward half on `x`.
    fn feed_forward(&self, x: &mut [f32], layer: &EncoderLayer, scratch: &mut ConvScratch) {
        let width = self.config.student.width;
        let length = x.len() / width;
        scratch.h.clear();
        scratch.h.extend_from_slice(x);
        layer_norm(&mut scratch.h, width, &layer.norm2.0, &layer.norm2.1);
        linear_into(
            &scratch.h,
            length,
            &layer.linear1.0,
            &layer.linear1.1,
            &mut scratch.qkv,
        );
        relu(&mut scratch.qkv);
        linear_into(
            &scratch.qkv,
            length,
            &layer.linear2.0,
            &layer.linear2.1,
            &mut scratch.projected,
        );
        for (a, b) in x.iter_mut().zip(&scratch.projected) {
            *a += b;
        }
    }

    /// The decoder's unit `u` of [`Cpu::decoder_units`].
    fn decoder_unit(&self, job: &mut Job, u: usize) {
        let d = &self.config.decoder;
        let (width, down, depth) = (d.width, d.down_t, d.depth);
        let scratch = &mut job.conv_scratch;
        let (inputs, mask, h) = job.decoder.as_mut().expect("the student ran");
        if u == 0 {
            let mut y = std::mem::take(&mut scratch.tmp);
            conv1d_into(
                h,
                MAX_TOKENS,
                &self.decoder.input_conv.w,
                &self.decoder.input_conv.b,
                3,
                1,
                scratch,
                &mut y,
            );
            relu(&mut y);
            std::mem::swap(h, &mut y);
            scratch.tmp = y;
            return;
        }
        if u == self.decoder_units() - 1 {
            masked(h, mask);
            let mut y = std::mem::take(&mut scratch.tmp);
            conv1d_into(
                h,
                FRAMES,
                &self.decoder.mid_conv.w,
                &self.decoder.mid_conv.b,
                3,
                1,
                scratch,
                &mut y,
            );
            relu(&mut y);
            masked(&mut y, mask);
            let mut y2 = std::mem::take(&mut scratch.tmp2);
            conv1d_into(
                &y,
                FRAMES,
                &self.decoder.out_conv.w,
                &self.decoder.out_conv.b,
                3,
                1,
                scratch,
                &mut y2,
            );
            masked(&mut y2, mask);
            scratch.tmp = y;
            let mut out = vec![0.0; FRAMES * LOCAL_FEATURES];
            for f in 0..FRAMES {
                for c in 0..LOCAL_FEATURES {
                    out[f * LOCAL_FEATURES + c] = y2[c * FRAMES + f];
                }
            }
            scratch.tmp2 = y2;
            job.local = Some(out);
            job.decoder = None;
            return;
        }
        let level = (u - 1) / (depth + 2);
        let stage = (u - 1) % (depth + 2);
        let lvl = &self.decoder.levels[level];
        let per = 1 << (down - level);
        let positions = FRAMES / per;
        let part = width / per;
        if stage == 0 {
            let target = &inputs.target[..FRAMES * TARGET_FEATURES];
            let has = &inputs.has_target[..FRAMES];
            let external = &inputs.external[..FRAMES * 2];
            linear_into(
                target,
                FRAMES,
                &lvl.target_cond.w,
                &lvl.target_cond.b,
                &mut scratch.h,
            );
            relu(&mut scratch.h);
            let ht = &scratch.h;
            // h [W,P] → rows [P, W + 2·per]: the frames' pose condition replaces
            // their part of h, then the ground velocity of the position's frames.
            let fused_width = width + 2 * per;
            scratch.fused.clear();
            scratch.fused.resize(positions * fused_width, 0.0);
            let fused = &mut scratch.fused;
            for p in 0..positions {
                for j in 0..width {
                    let frame = p * per + j / part;
                    fused[p * fused_width + j] = if has[frame] > 0.0 {
                        ht[frame * part + j % part]
                    } else {
                        h[j * positions + p]
                    };
                }
                fused[p * fused_width + width..(p + 1) * fused_width]
                    .copy_from_slice(&external[p * per * 2..(p + 1) * per * 2]);
            }
            linear_into(
                &scratch.fused,
                positions,
                &lvl.external_cond.w,
                &lvl.external_cond.b,
                &mut scratch.rows,
            );
            relu(&mut scratch.rows);
            let rows = &scratch.rows;
            h.clear();
            h.extend((0..width * positions).map(|k| rows[(k % positions) * width + k / positions]));
        } else if stage <= depth {
            let b = stage - 1;
            let blk = &lvl.blocks[b];
            let dilation = d.dilation_growth_rate.pow((depth - 1 - b) as u32);
            masked(h, mask);
            let mut y = std::mem::take(&mut scratch.tmp);
            y.clone_from(h);
            relu(&mut y);
            masked(&mut y, mask);
            let mut y1 = std::mem::take(&mut scratch.tmp2);
            conv1d_into(
                &y,
                positions,
                &blk.conv1.w,
                &blk.conv1.b,
                3,
                dilation,
                scratch,
                &mut y1,
            );
            relu(&mut y1);
            masked(&mut y1, mask);
            conv1d_into(
                &y1,
                positions,
                &blk.conv2.w,
                &blk.conv2.b,
                1,
                1,
                scratch,
                &mut y,
            );
            for (a, b) in h.iter_mut().zip(&y) {
                *a += b;
            }
            masked(h, mask);
            scratch.tmp = y;
            scratch.tmp2 = y1;
        } else {
            // Nearest upsampling ×2.
            let mut up = std::mem::take(&mut scratch.tmp);
            up.clear();
            up.extend(
                (0..width * positions * 2)
                    .map(|k| h[(k / (positions * 2)) * positions + (k % (positions * 2)) / 2]),
            );
            scratch.mask_tmp.clear();
            scratch
                .mask_tmp
                .extend((0..positions * 2).map(|t| mask[t / 2]));
            std::mem::swap(mask, &mut scratch.mask_tmp);
            masked(&mut up, mask);
            conv1d_into(
                &up,
                positions * 2,
                &lvl.upsample.w,
                &lvl.upsample.b,
                3,
                1,
                scratch,
                h,
            );
            scratch.tmp = up;
        }
    }

    /// Every character's job, run to its end.
    fn jobs(&self, statics: &Statics, inputs: &Inputs) -> Vec<Job> {
        (0..inputs.n)
            .map(|i| {
                let mut job = self.job(statics, inputs.character(i));
                self.run(statics, &mut job, usize::MAX);
                job
            })
            .collect()
    }

    /// The student and the decoder for every character of `inputs`: each
    /// character's [`Job`], gathered.
    pub fn generate(&self, statics: &Statics, inputs: &Inputs) -> (StudentOutput, Vec<f32>) {
        gather(&self.jobs(statics, inputs))
    }
}

/// Finished jobs' outputs as one batch's.
pub fn gather(jobs: &[Job]) -> (StudentOutput, Vec<f32>) {
    let mut student = StudentOutput {
        counts: Vec::with_capacity(jobs.len()),
        root: Vec::with_capacity(jobs.len() * FRAMES * 5),
        tokens: Vec::with_capacity(jobs.len() * MAX_TOKENS * HEADS),
    };
    let mut local = Vec::with_capacity(jobs.len() * FRAMES * LOCAL_FEATURES);
    for job in jobs {
        let (s, l) = job.result().expect("every unit ran");
        student.counts.extend_from_slice(&s.counts);
        student.root.extend_from_slice(&s.root);
        student.tokens.extend_from_slice(&s.tokens);
        local.extend_from_slice(l);
    }
    (student, local)
}

fn masked(h: &mut [f32], mask: &[f32]) {
    let t = mask.len();
    for (k, v) in h.iter_mut().enumerate() {
        *v *= mask[k % t];
    }
}

/// Index of the first maximum.
pub(crate) fn argmax(values: impl Iterator<Item = f32>) -> usize {
    let mut best = (0, f32::NEG_INFINITY);
    for (i, v) in values.enumerate() {
        if v > best.1 {
            best = (i, v);
        }
    }
    best.0
}
