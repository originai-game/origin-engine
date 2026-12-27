//! A wave field's spectrum, built on the CPU once per field (a sea's state,
//! the inland wind), the GPU (or the CPU, without compute) only evolving
//! and transforming it.
//!
//! The spectrum is `og_env::ocean::SeaSpectrum`'s, the one the tick's own
//! waves sample: a sea's field holds its waves shorter than the shortest of
//! those ([`og_env::ocean::SeaSpectrum::cut_length`]), the inland field
//! all of a short fetch's. Each cascade is a periodic tile whose wavevector
//! lattice `k = 2π n / L` holds seeded Gaussian amplitudes of the
//! directional spectrum: the wind sea spread by Hasselmann et al. (1980)'s
//! `cos^{2s}(θ / 2)`, `s` falling away from the peak, a swell narrowly
//! (`s` 32, some 0.25 rad), with the dispersion of capillary-gravity waves
//! (`ω² = g k + (σ / ρ) k³`). The cascades' bands are disjoint, each to
//! half its tile's Nyquist wavenumber; their tiles shrink by `N / 26.2`,
//! not a whole number, so no two tile together and the far field
//! never repeats, and each keeps some six modes across the wavenumber where
//! the coarser one hands over. Every angular frequency is a whole multiple
//! of 2π / [`FOLD`] (so the shader takes the time modulo it without f32
//! phase drift). After goldflag/blue-water-sea-and-sky's `spectrum.rs`
//! (MIT, Copyright (c) 2026 Bill Yang).

use og_env::ocean::{SeaSource, SeaSpectrum};
use std::f64::consts::{LN_2, PI};

const GRAVITY: f64 = 9.81;
/// Surface tension over density (m³/s²): capillary waves' share of the
/// dispersion.
const TENSION: f64 = 7.28e-5;
/// Every angular frequency is a whole multiple of 2π / FOLD: the field
/// repeats exactly after this many seconds (the water's clock folds with
/// it, `uniform.rs` CLOCK_FOLD).
pub(super) const FOLD: f64 = super::super::uniform::CLOCK_FOLD;
/// The swell's spreading exponent (a standard deviation near 0.25 rad).
const SWELL_SPREAD: f64 = 32.0;
/// No tile is smaller (m): texels under a couple of millimetres draw
/// nothing a pixel resolves.
const FINEST_TILE: f64 = 0.5;
/// The seed of every field: one sea for every state.
const SEED: u32 = 1941;

/// One cascade's spectrum.
#[derive(Clone, Debug)]
pub(super) struct Cascade {
    /// Its tile (m).
    pub tile: f64,
    /// The wavenumbers it holds (rad/m): lo ≤ |k| < hi.
    pub band: (f64, f64),
    /// Per texel, row z then column x, frequency n = i < N/2 ? i : i − N on
    /// each axis: (Re a, Im a, ±m, 0). The texel's wave is a e^{∓iωt} with
    /// ω = 2π m / FOLD; its twin at −k holds the conjugate, so the
    /// transform is real.
    pub amplitudes: Vec<[f32; 4]>,
    /// Its mean square slope (both axes) and its height variance (m²).
    pub slope_variance: f64,
    pub variance: f64,
}

impl Cascade {
    /// The mean square slope left of it in a surface read over `texel` metres:
    /// each wave as the mean over a texel (the mips') keeps it, read between
    /// texels anywhere (the bilinear filter's).
    pub fn held(&self, texel: f64) -> f64 {
        let n = (self.amplitudes.len() as f64).sqrt() as usize;
        let own = self.tile / n as f64;
        let level = (texel / own).log2().clamp(0.0, (n as f64).log2());
        let mips = [level.floor(), level.ceil()].map(|l| l.exp2());
        // Along an axis, by the wave's turn over one of the tile's own texels.
        let along: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let half = PI * f64::from(signed(i, n)) / n as f64;
                mips.map(|across| {
                    let mean = match half.sin() {
                        0.0 => 1.0,
                        sin => (half * across).sin() / (across * sin),
                    };
                    mean * ((2.0 + (2.0 * half * across).cos()) / 3.0).sqrt()
                })
            })
            .collect();
        let dk = 2.0 * PI / self.tile;
        let mut held = 0.0;
        for (i, a) in self.amplitudes.iter().enumerate() {
            let e = f64::from(a[0]).powi(2) + f64::from(a[1]).powi(2);
            if e > 0.0 {
                let (x, z) = (i % n, i / n);
                let [low, high] = [0, 1].map(|m| along[x][m] * along[z][m]);
                let keep = low + (high - low) * level.fract();
                let turns = f64::from(signed(x, n)).powi(2) + f64::from(signed(z, n)).powi(2);
                held += e * turns * (dk * keep).powi(2);
            }
        }
        held
    }
}

/// A field's spectrum: its cascades and the horizontal displacement's
/// scale λ.
#[derive(Clone, Debug)]
pub(super) struct FieldSpectrum {
    pub texels: u32,
    pub cascades: Vec<Cascade>,
    pub lambda: f64,
}

/// The horizontal displacement's scale for a sea of `choppiness` at wind
/// `speed` (m/s): 1 at 0.6 the most that keeps all but a gale's steepest
/// short crests from folding, sharper as the wind rises (blue-water's
/// calibration, `0.65 + 0.9` over 3 to 15 m/s).
pub(super) fn lambda(choppiness: f32, speed: f32) -> f64 {
    let wind = ((f64::from(speed) - 3.0) / 12.0).clamp(0.0, 1.0);
    (f64::from(choppiness.clamp(0.0, 1.0)) / 0.6 * (0.65 + 0.9 * wind)).min(2.0)
}

/// The tiles of `count` cascades of `texels` across whose longest waves are
/// `longest` metres long: the coarsest holds min(N / 8, 16) of them (as
/// many modes across the wavenumber it starts at), each next smaller by
/// N / 26.2 (6.5 modes across where it takes over), none under
/// [`FINEST_TILE`].
fn tiles(count: u32, texels: u32, longest: f64) -> Vec<f64> {
    let n = f64::from(texels);
    let first = (n / 8.0).min(16.0) * longest;
    let ratio = n / 26.2;
    (0..count)
        .map(|i| (first / ratio.powi(i as i32)).max(FINEST_TILE))
        .collect()
}

/// Deep water's angular frequency with surface tension, and its derivative
/// in the wavenumber.
pub(super) fn dispersion(k: f64) -> (f64, f64) {
    let omega = (GRAVITY * k + TENSION * k * k * k).sqrt();
    (omega, (GRAVITY + 3.0 * TENSION * k * k) / (2.0 * omega))
}

/// Spreading exponent s of cos^{2s}(θ/2) (Hasselmann et al. 1980).
fn spreading_exponent(omega: f64, peak: f64, wind_speed: f64) -> f64 {
    let ratio = omega / peak;
    let age = (wind_speed * peak / GRAVITY).clamp(0.3, 3.0);
    let s = if ratio < 1.05 {
        6.97 * ratio.powf(4.06)
    } else {
        9.77 * ratio.powf(-2.33 - 1.45 * (age - 1.17))
    };
    s.max(0.0)
}

/// ln Γ(x) for x > 0 (Lanczos, g = 7).
fn log_gamma(x: f64) -> f64 {
    if x < 0.5 {
        return (PI / (PI * x).sin()).ln() - log_gamma(1.0 - x);
    }
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let mut sum = C[0];
    for (i, c) in C.iter().enumerate().skip(1) {
        sum += c / (x + i as f64);
    }
    let t = x + 7.5;
    0.5 * (2.0 * PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// Normalisation of |cos(θ/2)|^{2s} over a full turn.
fn spreading_normalization(s: f64) -> f64 {
    ((2.0 * s - 1.0) * LN_2 + 2.0 * log_gamma(s + 1.0) - log_gamma(2.0 * s + 1.0)).exp() / PI
}

/// The random stream of one lattice pair: the seed, the cascade and both
/// signed indices.
fn mode_hash(cascade: u32, nx: i32, nz: i32) -> u32 {
    use og_core::hash::pcg;
    pcg((nz as u32).wrapping_add(pcg(
        (nx as u32).wrapping_add(pcg(cascade.wrapping_add(pcg(SEED))))
    )))
}

fn unit(bits: u32) -> f64 {
    (f64::from(bits) + 0.5) / 4_294_967_296.0
}

/// The signed frequency of index `i` of `n`.
fn signed(i: usize, n: usize) -> i32 {
    if i < n / 2 {
        i as i32
    } else {
        i as i32 - n as i32
    }
}

/// The directional spectrum's energy towards and away from `(kx, kz)` per
/// unit of wavenumber area, at angular frequency `omega`.
fn towards(sea: &SeaSpectrum, omega: f64, kx: f64, kz: f64, k: f64) -> (f64, f64) {
    let mut toward = 0.0;
    let mut away = 0.0;
    for c in sea.components() {
        let s = match c.source {
            SeaSource::Wind => {
                spreading_exponent(omega, f64::from(c.peak), f64::from(sea.wind_speed))
            }
            SeaSource::Swell => SWELL_SPREAD,
        };
        let density = f64::from(c.density(omega as f32)) * spreading_normalization(s);
        let cos = (kx * f64::from(c.direction.x) + kz * f64::from(c.direction.y)) / k;
        toward += density * ((1.0 + cos) / 2.0).max(0.0).sqrt().powf(2.0 * s);
        away += density * ((1.0 - cos) / 2.0).max(0.0).sqrt().powf(2.0 * s);
    }
    (toward, away)
}

/// The field of `sea`'s waves from wavenumber `cut` up (0: all of them), in
/// `count` cascades of `texels` across, its tiles sized for waves
/// `longest` metres long, its horizontal displacement λ, its mean square
/// slope at most `most` (Cox and Munk's at its wind less what the sea's own
/// waves hold: a short fetch's spectrum, steep at its peak, can pass what a
/// clean sea's glitter shows, and is lowered to it).
pub(super) fn build(
    sea: &SeaSpectrum,
    cut: f64,
    longest: f64,
    lambda: f64,
    texels: u32,
    count: u32,
    most: f64,
) -> FieldSpectrum {
    let n = texels as usize;
    let half = (n / 2) as i32;
    let tiles = tiles(count, texels, longest);
    let mut lo = cut;
    let mut cascades = tiles
        .iter()
        .enumerate()
        .map(|(index, &tile)| {
            let hi = PI * f64::from(texels) / (2.0 * tile);
            let band = (lo, hi.max(lo));
            lo = band.1;
            let dk = 2.0 * PI / tile;
            let mut amplitudes = vec![[0f32; 4]; n * n];
            let (mut variance, mut slope_variance) = (0.0, 0.0);
            for z in 0..n {
                for x in 0..n {
                    let (nx, nz) = (signed(x, n), signed(z, n));
                    // One draw per ± pair, from its canonical member; the
                    // Nyquist column has no distinct twin.
                    if nz < 0 || (nz == 0 && nx <= 0) || nx == -half {
                        continue;
                    }
                    let (kx, kz) = (f64::from(nx) * dk, f64::from(nz) * dk);
                    let k = kx.hypot(kz);
                    if k < band.0 || k >= band.1 {
                        continue;
                    }
                    let (omega, slope) = dispersion(k);
                    let (toward, away) = towards(sea, omega, kx, kz, k);
                    // S(ω) dω → E(k, θ) k dk dθ over the texel's dk².
                    let pair = (toward + away) * slope / k * dk * dk;
                    if pair.is_nan() || pair <= 0.0 {
                        continue;
                    }
                    let bits = mode_hash(index as u32, nx, nz);
                    let radius =
                        (-2.0 * unit(og_core::hash::pcg(bits.wrapping_add(1))).ln()).sqrt();
                    let angle = 2.0 * PI * unit(og_core::hash::pcg(bits.wrapping_add(2)));
                    let scale = (pair / 4.0).sqrt() * radius;
                    let (re, im) = (scale * angle.cos(), scale * angle.sin());
                    let forward =
                        unit(og_core::hash::pcg(bits.wrapping_add(3))) * (toward + away) < toward;
                    let m = (omega * FOLD / (2.0 * PI)).round().max(1.0);
                    let here = z * n + x;
                    let twin = ((n - z) % n) * n + (n - x) % n;
                    let (at, other) = if forward { (here, twin) } else { (twin, here) };
                    amplitudes[at] = [re as f32, im as f32, m as f32, 0.0];
                    amplitudes[other] = [re as f32, -im as f32, -m as f32, 0.0];
                    // Both twins: the pair's variance is 2 |a|².
                    let e = 2.0 * (re * re + im * im);
                    variance += e;
                    slope_variance += e * k * k;
                }
            }
            Cascade {
                tile,
                band,
                amplitudes,
                slope_variance,
                variance,
            }
        })
        .collect::<Vec<Cascade>>();
    let slopes: f64 = cascades.iter().map(|c| c.slope_variance).sum();
    if slopes > most {
        let lower = (most.max(0.0) / slopes).sqrt();
        for c in &mut cascades {
            for a in &mut c.amplitudes {
                a[0] *= lower as f32;
                a[1] *= lower as f32;
            }
            c.slope_variance *= lower * lower;
            c.variance *= lower * lower;
        }
    }
    FieldSpectrum {
        texels,
        cascades,
        lambda,
    }
}

/// What a surface read over a texel moves by, off the very mips it reads, is
/// what a cascade is said to hold over it.
#[test]
fn a_texel_holds_the_slopes_its_mips_do() {
    use og_core::half::f16_to_f32;
    let state = og_env::ocean::SeaState {
        wind: glam::Vec2::new(5.0, -18.0),
        fetch: 60_000.0,
        swell: None,
        choppiness: 0.85,
    };
    let sea = SeaSpectrum::of(&state);
    let n = 64;
    let spectrum = build(&sea, 1.5, 4.0, 1.0, n, 1, 1.0);
    let cascade = &spectrum.cascades[0];
    let mips = super::fft_cpu::transform(&spectrum, 0.3);
    for level in [0, 2, 3] {
        let side = (n >> level) as usize;
        // The displacement's divergence: with λ 1, as much as the slope.
        let texel = |x: usize, z: usize| {
            let read = |layer: usize, channel: usize| {
                let at = (layer * side + z % side) * side + x % side;
                f64::from(f16_to_f32(mips[level][4 * at + channel]))
            };
            read(0, 3) + read(1, 2)
        };
        let mut sum = 0.0;
        for i in 0..20_000 {
            let [x, z] =
                [0.7548776662, 0.5698402910].map(|r| (f64::from(i) * r).fract() * side as f64);
            let (ix, iz, fx, fz) = (x as usize, z as usize, x.fract(), z.fract());
            let row = |z| texel(ix, z) * (1.0 - fx) + texel(ix + 1, z) * fx;
            sum += (row(iz) * (1.0 - fz) + row(iz + 1) * fz).powi(2);
        }
        let read = sum / 20_000.0;
        let held = cascade.held(cascade.tile / side as f64);
        assert!((held / read - 1.0).abs() < 0.05, "{level}: {held} {read}");
    }
}
