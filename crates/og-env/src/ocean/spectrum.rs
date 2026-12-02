//! The spectrum a [`SeaState`] raises ([`SeaSpectrum`]): its wind sea and
//! its swell as frequency spectra, the one description of the sea both
//! [`super::Ocean::of`]'s waves (the long ones, which the tick floats
//! bodies on) and a renderer's finer waves are drawn from.
//!
//! - The wind sea is JONSWAP (Hasselmann et al. 1973), γ 3.3, σ 0.07 below
//!   the peak and 0.09 above it. A fetch `F` limits it by JONSWAP's
//!   dimensionless laws, F̃ = g F / U²: its peak angular frequency
//!   `ω_p = 22 (g / U) F̃^-0.33` and its significant height
//!   `H_s = 0.0016 (U² / g) F̃^0.5`, each bounded by the fully developed
//!   sea's (Pierson–Moskowitz: `0.877 g / U`, `0.21 U² / g`), which a fetch
//!   of 0 asks for. Its short waves are held to Phillips' (1958) saturation
//!   range, `0.02 g² ω⁻⁵`, from 1.5 to 3 times the peak frequency: however
//!   short the fetch, breaking caps them.
//! - The swell is a narrow JONSWAP (γ 7) at its own peak period and
//!   significant height.
//!
//! Each component's level α (`S(ω) = α g² ω⁻⁵ e^{-1.25 (ω_p/ω)⁴} γ^r`) is the
//! one whose whole spectrum holds its significant height, `(H_s / 4)²`.
//! Every transcendental is [`og_core::math`]'s and every integral a fixed
//! quadrature, so a state gives the same spectrum on every host.

use super::{CALM, DETAIL_LENGTH, GRAVITY, SeaState};
use og_core::math::{self, Vec2};
use std::f32::consts::TAU;

/// Phillips' saturation constant: the most a breaking sea's short waves
/// hold is `SATURATION g² ω⁻⁵`.
const SATURATION: f32 = 0.02;
/// The saturation range blends in between these multiples of the wind
/// sea's peak frequency.
const SATURATION_ONSET: f32 = 1.5;
const SATURATION_FULL: f32 = 3.0;

/// The peak enhancement of the wind sea and of a swell.
const WIND_GAMMA: f32 = 3.3;
const SWELL_GAMMA: f32 = 7.0;

/// Steps of the spectra's quadratures (trapezoids even in the logarithm of
/// the frequency).
const STEPS: u32 = 160;

/// What raises a component of a sea.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeaSource {
    /// The local wind.
    Wind,
    /// A distant storm.
    Swell,
}

/// One component of a sea: a JONSWAP spectrum travelling along `direction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaComponent {
    pub source: SeaSource,
    /// The unit direction its waves travel (the surface's xz).
    pub direction: Vec2,
    /// Its peak angular frequency (rad/s).
    pub peak: f32,
    /// Its significant height (m).
    pub height: f32,
    /// Its peak enhancement γ.
    pub gamma: f32,
    /// Its level α.
    pub level: f32,
}

/// The sea a [`SeaState`] raises. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaSpectrum {
    /// The wind sea (`None`: a calm).
    pub wind: Option<SeaComponent>,
    /// The swell (`None`: none).
    pub swell: Option<SeaComponent>,
    /// The wind's speed (m/s): the wind sea's spreading and the slopes the
    /// sun's glitter shows (`super::cox_munk`).
    pub wind_speed: f32,
}

/// JONSWAP's shape at `omega` without its level: g² ω⁻⁵ e^{-1.25 (ω_p/ω)⁴} γ^r.
fn jonswap(omega: f32, peak: f32, gamma: f32) -> f32 {
    if omega.is_nan() || omega <= 0.0 {
        return 0.0;
    }
    let r = peak / omega;
    let r2 = r * r;
    let sigma = if omega <= peak { 0.07 } else { 0.09 };
    let off = (omega - peak) / (sigma * peak);
    let enhance = math::exp(math::exp(-0.5 * off * off) * math::ln(gamma));
    let w2 = omega * omega;
    GRAVITY * GRAVITY / (w2 * w2 * omega) * math::exp(-1.25 * r2 * r2) * enhance
}

/// `∫ f(ω) dω` over [lo, hi], trapezoids even in ln ω.
fn integrate(lo: f32, hi: f32, f: impl Fn(f32) -> f32) -> f32 {
    if lo.is_nan() || hi.is_nan() || hi <= lo || lo <= 0.0 {
        return 0.0;
    }
    let step = math::ln(hi / lo) / STEPS as f32;
    let mut sum = 0.0;
    for i in 0..=STEPS {
        let omega = lo * math::exp(step * i as f32);
        let weight = if i == 0 || i == STEPS { 0.5 } else { 1.0 };
        sum += f(omega) * omega * weight;
    }
    sum * step
}

/// The component of `height` peaking at `peak` along `direction` (its level
/// the one that holds the height). `None` without height.
fn component(
    source: SeaSource,
    direction: Vec2,
    peak: f32,
    height: f32,
    gamma: f32,
) -> Option<SeaComponent> {
    if !(height.is_finite() && height > 0.0 && peak.is_finite() && peak > 0.0) {
        return None;
    }
    // Under 0.4 and over 30 times the peak JONSWAP holds under a millionth.
    let shape = integrate(0.4 * peak, 30.0 * peak, |w| jonswap(w, peak, gamma));
    Some(SeaComponent {
        source,
        direction,
        peak,
        height,
        gamma,
        level: (height * height / 16.0) / shape,
    })
}

impl SeaComponent {
    /// Its spectral density at `omega` (m² s): its JONSWAP at its level,
    /// a wind sea's held to the saturation range.
    pub fn density(&self, omega: f32) -> f32 {
        let free = self.level * jonswap(omega, self.peak, self.gamma);
        if self.source == SeaSource::Swell {
            return free;
        }
        let w2 = omega * omega;
        let cap = SATURATION * GRAVITY * GRAVITY / (w2 * w2 * omega);
        let t = ((omega / self.peak - SATURATION_ONSET) / (SATURATION_FULL - SATURATION_ONSET))
            .clamp(0.0, 1.0);
        free + (free.min(cap) - free) * t * t * (3.0 - 2.0 * t)
    }

    /// The variance (m²) its waves of angular frequency under `omega` hold.
    pub fn variance_under(&self, omega: f32) -> f32 {
        integrate(0.4 * self.peak, omega, |w| self.density(w))
    }

    /// Its peak's wavelength (m): deep water's `2π g / ω_p²`.
    pub fn peak_length(&self) -> f32 {
        TAU * GRAVITY / (self.peak * self.peak)
    }
}

impl SeaSpectrum {
    /// The sea `state` raises. See the module documentation.
    pub fn of(state: &SeaState) -> SeaSpectrum {
        let speed = state.wind.length();
        let wind = (speed.is_finite() && speed >= CALM)
            .then(|| {
                let full_peak = 0.877 * GRAVITY / speed;
                let full_height = 0.21 * speed * speed / GRAVITY;
                let (peak, height) = if state.fetch.is_finite() && state.fetch > 0.0 {
                    let fetch = GRAVITY * state.fetch / (speed * speed);
                    (
                        (22.0 * GRAVITY / speed * math::pow(fetch, -0.33)).max(full_peak),
                        (0.0016 * speed * speed / GRAVITY * fetch.sqrt()).min(full_height),
                    )
                } else {
                    (full_peak, full_height)
                };
                component(
                    SeaSource::Wind,
                    state.wind / speed,
                    peak,
                    height,
                    WIND_GAMMA,
                )
            })
            .flatten();
        let swell = state
            .swell
            .filter(|s| s.period.is_finite() && s.period > 0.0)
            .and_then(|s| {
                let direction = s.direction.normalize_or_zero();
                if direction == Vec2::ZERO {
                    return None;
                }
                component(
                    SeaSource::Swell,
                    direction,
                    TAU / s.period,
                    s.height,
                    SWELL_GAMMA,
                )
            });
        SeaSpectrum {
            wind,
            swell,
            wind_speed: if speed.is_finite() { speed } else { 0.0 },
        }
    }

    /// Its components.
    pub fn components(&self) -> impl Iterator<Item = &SeaComponent> {
        self.wind.iter().chain(self.swell.iter())
    }

    /// Its significant height (m): four times the whole sea's standard
    /// deviation.
    pub fn significant_height(&self) -> f32 {
        4.0 * self
            .components()
            .map(|c| c.height * c.height / 16.0)
            .sum::<f32>()
            .sqrt()
    }

    /// The wind sea's waves [`super::Ocean::of`] sums, longest and shortest
    /// (m): from 1.6 times its peak's length down to a 32nd of it or
    /// [`DETAIL_LENGTH`], whichever is longer. `None` for a calm or a sea
    /// whose waves are all shorter.
    pub fn wind_band(&self) -> Option<(f32, f32)> {
        let w = self.wind?;
        let peak = w.peak_length();
        let band = (1.6 * peak, (peak / 32.0).max(DETAIL_LENGTH));
        (band.0 > band.1).then_some(band)
    }

    /// The shortest wave [`super::Ocean::of`] sums (m): the wind sea's
    /// shortest, or [`DETAIL_LENGTH`] without its waves. Every shorter wave
    /// of the spectrum is a renderer's detail.
    pub fn cut_length(&self) -> f32 {
        self.wind_band().map_or(DETAIL_LENGTH, |b| b.1)
    }

    /// The swell's waves [`super::Ocean::of`] sums, longest and shortest
    /// (m): from 1.6 times its peak's length down to a quarter of it (its
    /// shorter waves hold a few percent of its height) or the cut
    /// ([`SeaSpectrum::cut_length`]), whichever is longer.
    pub fn swell_band(&self) -> Option<(f32, f32)> {
        let s = self.swell?;
        let peak = s.peak_length();
        let band = (1.6 * peak, (peak / 4.0).max(self.cut_length()));
        (band.0 > band.1).then_some(band)
    }
}

/// Deep water's angular frequency (rad/s) of a wave `length` metres long.
pub(super) fn frequency(length: f32) -> f32 {
    (GRAVITY * TAU / length).sqrt()
}
