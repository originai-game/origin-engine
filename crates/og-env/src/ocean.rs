//! Ocean waves (R5): a wind-driven sea as one function of the place and the
//! time, a sum of [`OCEAN_WAVES`] Gerstner (trochoidal) waves. The
//! simulation asks it the surface's height and motion at a point
//! (`og.physics.waterHeight`, og.Buoyancy) and the renderer draws the same
//! function at the same tick, so what floats is what is drawn. The
//! function knows no grid, no surface size and no camera: every wave is
//! whole everywhere. What a renderer cannot resolve somewhere it leaves out
//! by its own rule; what it adds, the ripples shorter than the shortest
//! wave here, only shades the surface and never moves it.
//!
//! The waves sample a Pierson–Moskowitz sea for the wind's speed `U`, its
//! peak enhanced as JONSWAP's (γ 3.3): its peak angular frequency `0.877 g / U` (at 10 m/s, waves
//! about 80 m long), its significant height `0.21 U² / g` (2.1 m at
//! 10 m/s) times `swell`, wavelengths from 1.6 times the peak's down to
//! 1/32 of it or 1 m, whichever is shorter ([`shortest_wavenumber`]), one in
//! each of [`OCEAN_WAVES`] bands even in the logarithm of the length and
//! placed at random within it (so no two waves keep a fixed ratio and the
//! sum never settles into a lattice), each the deep-water dispersion
//! `ω = √(g k)`, travelling at a random angle to the wind (a triangular
//! spread, wider the shorter the wave), with fixed phases. These carry all
//! of the sea's height a surface drawn in vertices can show: the ripples
//! shorter than a metre stand millimetres to a couple of centimetres. Those
//! carry most of its slope and are too many for a sum: they are the
//! renderer's shading, drawn from the same spectrum past the shortest wave
//! here. `choppiness` leans each wave's crest by Gerstner's steepness,
//! shared by the waves' heights so the sum never folds over.
//!
//! The waves are the world's: they lie over the absolute world's xz (the
//! renderer adds its origin, the simulation og.WorldOrigin's zero), so a
//! sea that follows the camera keeps its waves where they are.
//!
//! A sea of a [`SeaState`] ([`Ocean::of`]) samples its [`SeaSpectrum`]: the
//! wind sea limited by its fetch (JONSWAP) and a swell. Forty waves sample
//! the wind sea from 1.6 times its peak's length down to a 32nd of it or
//! [`DETAIL_LENGTH`], whichever is longer, eight the swell, round, about
//! its direction (all 48 one of them when the other is absent); each set
//! carries all of its component's height up to the shortest wave summed.
//! Only the wind sea's crests lean. The waves shorter than the sum's
//! shortest ([`SeaSpectrum::cut_length`]) are a renderer's detail, drawn
//! from the same spectrum: the contract is that the surface a renderer
//! draws stands within [`DETAIL_HEIGHT`] of the one this module gives the
//! tick.
//!
//! Near a shore ([`Ocean::surface_near`]) the seabed shoals every wave, the
//! shore trains roll in on it, and their swash runs up and back down the
//! beach ([`ShoreTrains::run_up`]).
//!
//! Everything is deterministic: the transcendentals are [`og_core::math`]'s,
//! and the time and the place enter as each wave's phase,
//! `(φ - ω t + k d · o) mod 2π` at a point `o`, computed in `f64`, so long
//! games and far places keep their precision.

mod spectrum;

pub use crate::shore::{Shore, ShorePoint, ShoreTrains};
use og_core::math::{self, DVec2, Vec2, Vec3};
pub use spectrum::{SeaComponent, SeaSource, SeaSpectrum};

/// How many waves a sea sums: eight to twelve to each factor of e in
/// length over its span (from 1.6 times the peak's length down to a 32nd
/// of it in a breeze, to a metre, a 330th of it, at 20 m/s).
pub const OCEAN_WAVES: usize = 48;

/// Standard gravity, m/s².
pub const GRAVITY: f32 = 9.81;

/// Below this wind (m/s) there is no sea.
const CALM: f32 = 0.1;

/// The peak's length over the shortest wave's, at most. The waves shorter
/// than a 32nd of the peak hold about a hundredth of the sea's height
/// (1.1% of its significant height in RMS at 10 m/s, 1.6% at 20).
const SHORTEST: f32 = 32.0;

/// The shortest wave's length (m), at most: in a wind whose 32nd of the
/// peak is longer (over 6.2 m/s) the waves reach down to here, so every
/// wave a surface's vertices can draw is one the tick floats bodies on
/// (a clipmap's finest cells, an eighth of a metre, draw a metre-long wave
/// whole). Shorter waves stand a centimetre or so even in a gale.
const SHORTEST_LENGTH: f32 = 1.0;

/// The shortest wave of a sea's sum (m), at least: shorter waves of its
/// spectrum are a renderer's detail ([`Ocean::of`]).
pub const DETAIL_LENGTH: f32 = 4.0;

/// The most a renderer's detail moves the surface it draws up or down (m):
/// the drawn sea stands within this of the one [`Ocean::surface`] gives the
/// tick (`og.physics.waterHeight`, og.Buoyancy), which feels none of it.
pub const DETAIL_HEIGHT: f32 = 0.25;

/// How many of a sea's waves sample its wind sea and its swell when it has
/// both ([`Ocean::of`]).
const WIND_WAVES: usize = 40;
const SWELL_WAVES: usize = OCEAN_WAVES - WIND_WAVES;

/// One Gerstner wave of a sea.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OceanWave {
    /// The unit direction it travels, in the surface's xz.
    pub direction: Vec2,
    /// Its wavenumber, 2π over its length (rad/m).
    pub k: f32,
    /// Its angular frequency, √(g k) (rad/s).
    pub omega: f32,
    /// Its height amplitude (m).
    pub amplitude: f32,
    /// How far its crests lean along `direction` (m): Gerstner's Q · a.
    pub lean: f32,
    /// Its phase at time zero (rad).
    pub phase: f32,
}

/// What raises a sea: the wind over it, how far it has blown over open
/// water, and a swell from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaState {
    /// The wind 10 m over the sea: its direction in the surface's xz and its
    /// speed (m/s) as its length.
    pub wind: Vec2,
    /// How far it has blown over open water (m); 0: far enough that the sea
    /// is fully developed.
    pub fetch: f32,
    /// A swell from a distant storm, if any.
    pub swell: Option<Swell>,
    /// How far the wind sea's crests lean and sharpen, 0 (round) to 1 (the
    /// most that never folds).
    pub choppiness: f32,
}

/// A swell: long, regular waves raised far away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swell {
    /// The unit direction it travels in the surface's xz.
    pub direction: Vec2,
    /// Its significant height (m).
    pub height: f32,
    /// Its peak period (s).
    pub period: f32,
}

/// A sea: its waves. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ocean {
    pub waves: [OceanWave; OCEAN_WAVES],
}

/// A fixed value in [-1, 1] for wave `i` and channel `c` (an integer
/// hash: the same on every host).
fn fixed(i: u32, c: u32) -> f32 {
    let h = og_core::hash::lowbias32(
        i.wrapping_mul(0x9e37_79b9) ^ c.wrapping_mul(0x85eb_ca6b) ^ 0x0cea_0001,
    );
    (h >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

impl Ocean {
    /// The sea the `wind` (its direction in the surface's xz and its speed
    /// in m/s as its length) raises, its height times `swell` and its crests
    /// leaning by `choppiness` (0: round sine swell, 1: the most that never
    /// folds). `None` in a calm (wind under 0.1 m/s) or without swell.
    pub fn new(wind: Vec2, swell: f32, choppiness: f32) -> Option<Ocean> {
        let speed = wind.length();
        if !speed.is_finite() || !swell.is_finite() || speed < CALM || swell <= 0.0 {
            return None;
        }
        let choppiness = if choppiness.is_finite() {
            choppiness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let heading = math::atan2(wind.y, wind.x);
        let omega_p = 0.877 * GRAVITY / speed;
        let k_p = omega_p * omega_p / GRAVITY;
        let length_p = std::f32::consts::TAU / k_p;
        let span = 1.6 * length_p * shortest_wavenumber(speed) / std::f32::consts::TAU;
        let mut waves = [OceanWave::default(); OCEAN_WAVES];
        let mut weight = [0.0f32; OCEAN_WAVES];
        let mut total = 0.0;
        for (i, w) in waves.iter_mut().enumerate() {
            // Band i of N, even in the logarithm of the length from 1.6 times
            // the peak's to the shortest, the wave anywhere in its band but its edges.
            let at = (i as f32 + 0.5 + 0.4 * fixed(i as u32, 3)) / OCEAN_WAVES as f32;
            let length = length_p * 1.6 * math::pow(1.0 / span, at);
            let k = std::f32::consts::TAU / length;
            let omega = (GRAVITY * k).sqrt();
            // Pierson–Moskowitz, S(ω) ∝ ω⁻⁵ exp(-1.25 (ω_p/ω)⁴), with
            // JONSWAP's peak enhancement γ^exp(-(ω - ω_p)² / 2σ²ω_p²) (γ 3.3,
            // σ 0.07 below the peak, 0.09 above: the height gathered into
            // swells that read), over bands whose width grows with ω (the
            // lengths are spaced evenly in their logarithm), so each wave's
            // share is S(ω) ω.
            let r = omega_p / omega;
            let sw = if omega <= omega_p { 0.07 } else { 0.09 };
            let off = (omega - omega_p) / (sw * omega_p);
            let peak = math::exp(math::exp(-0.5 * off * off) * math::ln(3.3));
            let s = math::pow(omega, -4.0) * math::exp(-1.25 * r * r * r * r) * peak;
            weight[i] = s;
            total += s;
            // A triangular spread about the wind, ±0.9 rad for the longest
            // waves to ±2 for the shortest (a standard deviation of 21° to
            // 47°, as the directional spectra measured at sea widen from
            // the peak: Hasselmann et al. 1980).
            let spread = 0.9 + 1.1 * at;
            let angle = heading + spread * 0.5 * (fixed(i as u32, 0) + fixed(i as u32, 2));
            let (sin, cos) = math::sin_cos(angle);
            *w = OceanWave {
                direction: Vec2::new(cos, sin),
                k,
                omega,
                amplitude: 0.0,
                lean: 0.0,
                phase: std::f32::consts::PI * fixed(i as u32, 1),
            };
        }
        // The significant height: 4 × the surface's standard deviation.
        let sigma = 0.21 * speed * speed / GRAVITY * swell / 4.0;
        for (w, s) in waves.iter_mut().zip(weight) {
            w.amplitude = sigma * (2.0 * s / total).sqrt();
        }
        // The crests lean on the waves down to a 32nd of the peak's length,
        // their steepnesses Q k a summing to choppiness so the sum's Jacobian
        // stays above zero: each leans its amplitude times min(1, λ / k) (Q at
        // most 1, its own amplitude across), λ the wavenumber at which the
        // sum comes to choppiness, so the long waves that make the crests
        // lean whole. The shorter waves a gale's span adds (to a metre) are
        // round: they carry height a body rides, not lean; leaning, they
        // bunched the surface metre by metre and its whitecaps broke up into
        // a speckle. The waves are in order of wavenumber, so λ lies between
        // two of them.
        let leaning = SHORTEST * k_p * 1.0001;
        let mut whole = 0.0; // Σ k a of the waves at Q 1.
        let mut rest: f32 = waves
            .iter()
            .filter(|w| w.k <= leaning)
            .map(|w| w.amplitude)
            .sum();
        let mut lambda = f32::INFINITY;
        for w in waves.iter().filter(|w| w.k <= leaning) {
            let l = (choppiness - whole) / rest;
            if l <= w.k {
                lambda = l;
                break;
            }
            whole += w.k * w.amplitude;
            rest -= w.amplitude;
        }
        for w in &mut waves {
            w.lean = if w.k <= leaning {
                w.amplitude * (lambda / w.k).min(1.0)
            } else {
                0.0
            };
        }
        Some(Ocean { waves })
    }

    /// The sea `state` raises (see the module documentation): its wind sea's
    /// waves, then its swell's. `None` with no wave to sum (a calm, or a
    /// breeze whose waves are all shorter than [`DETAIL_LENGTH`], and no
    /// swell).
    pub fn of(state: &SeaState) -> Option<Ocean> {
        let spectrum = SeaSpectrum::of(state);
        let wind = spectrum.wind.zip(spectrum.wind_band());
        let swell = spectrum.swell.zip(spectrum.swell_band());
        let (n_wind, n_swell) = match (wind.is_some(), swell.is_some()) {
            (true, true) => (WIND_WAVES, SWELL_WAVES),
            (true, false) => (OCEAN_WAVES, 0),
            (false, true) => (0, OCEAN_WAVES),
            (false, false) => return None,
        };
        let cut = spectrum::frequency(spectrum.cut_length());
        let mut waves = [OceanWave::default(); OCEAN_WAVES];
        let (wind_waves, swell_waves) = waves.split_at_mut(n_wind);
        if let Some((c, band)) = wind {
            // Wider about the wind the shorter the wave: ±0.9 rad for the
            // longest to ±2 for the shortest (Hasselmann et al. 1980).
            sample_band(&c, band, cut, 0, |at| 0.9 + 1.1 * at, wind_waves);
            lean(wind_waves, state.choppiness);
        }
        if let Some((c, band)) = swell {
            sample_band(&c, band, cut, 64, |_| 0.25, &mut swell_waves[..n_swell]);
        }
        Some(Ocean { waves })
    }

    /// Each wave's phase at `seconds` and the absolute world point `at`,
    /// `(φ - ω t + k d · at) mod 2π`, in `f64`: [`Ocean::displacement`]
    /// then takes points relative to `at` (the renderer's uniform holds
    /// these at its origin).
    pub fn phases(&self, seconds: f64, at: DVec2) -> [f32; OCEAN_WAVES] {
        let tau = std::f64::consts::TAU;
        self.waves.map(|w| {
            let along = w.direction.as_dvec2().dot(at) * f64::from(w.k);
            (f64::from(w.phase) - f64::from(w.omega) * seconds + along).rem_euclid(tau) as f32
        })
    }

    /// The surface's displacement (x, height, z) at rest point `p`, relative
    /// to the point `phases` were taken at ([`Ocean::phases`]).
    pub fn displacement(&self, p: Vec2, phases: &[f32; OCEAN_WAVES]) -> Vec3 {
        self.displaced(p, phases, &Shoaling::OPEN)
    }

    /// The displacement at rest point `p` with the seabed's `shoal` there.
    fn displaced(&self, p: Vec2, phases: &[f32; OCEAN_WAVES], shoal: &Shoaling) -> Vec3 {
        let mut d = Vec3::ZERO;
        for ((w, &phase), &f) in self.waves.iter().zip(phases).zip(&shoal.open) {
            let (s, c) = math::sin_cos(w.k * w.direction.dot(p) + phase);
            d.x += w.direction.x * w.lean * c * f;
            d.y += w.amplitude * s * f;
            d.z += w.direction.y * w.lean * c * f;
        }
        if shoal.amplitude > 0.0 {
            let (s, c) = math::sin_cos(shoal.phase);
            d.x += shoal.inshore.x * shoal.lean * c;
            d.y += shoal.amplitude * s;
            d.z += shoal.inshore.y * shoal.lean * c;
        }
        d.y += shoal.swash;
        d
    }

    /// How the seabed `at` a point (`None`: the open sea) changes this sea
    /// there, with `trains` rolling in: each wave shoaled by `tanh(k d)`
    /// (Crest's and the TMA spectrum's depth attenuation: none in water
    /// deeper than half its length, all of it on the beach), the trains
    /// risen in the shallows, and the whole capped at the breaking height,
    /// a significant height of 0.78 d (McCowan's limit, which the surf zone
    /// saturates at). The trains' swash raises the water's level by their
    /// run-up over the beach's slope there ([`ShoreTrains::run_up`], the
    /// slope the mean from the waterline, depth over distance), up the
    /// beach and back each period ([`ShoreTrains::swash`]), fading seaward
    /// over the inner surf zone (where the water is shallower than the
    /// trains are high), where the bores that drive it are still waves.
    /// Near the seabed grid's edge it all fades to the open sea.
    /// `trains_phase` is their (φ - ω t) mod 2π now ([`Ocean::train_phase`]).
    pub fn shoaling(
        &self,
        at: Option<ShorePoint>,
        trains: &ShoreTrains,
        trains_phase: f32,
    ) -> Shoaling {
        let Some(sp) = at else {
            return Shoaling::OPEN;
        };
        let depth = sp.depth.max(0.0);
        let mut out = Shoaling::OPEN;
        let mut var = 0.0;
        for (f, w) in out.open.iter_mut().zip(&self.waves) {
            *f = 1.0 + (tanh(w.k * depth) - 1.0) * sp.inside;
            var += (w.amplitude * *f) * (w.amplitude * *f) * 0.5;
        }
        let a_s = trains.amplitude * trains.rise(depth) * sp.coherence * sp.inside;
        var += a_s * a_s * 0.5;
        let hs = 4.0 * var.sqrt();
        let limit = 0.78 * depth;
        let cap = if hs > limit {
            1.0 + (limit / hs - 1.0) * sp.inside
        } else {
            1.0
        };
        let mut open_steep = 0.0;
        for (f, w) in out.open.iter_mut().zip(&self.waves) {
            *f *= cap;
            open_steep += w.k * w.lean * *f;
        }
        out.amplitude = a_s * cap;
        if out.amplitude > 0.0 {
            // Gerstner's steepness Q = k · lean, what the open sea leaves
            // of 0.95 so the sum never folds over.
            let q = trains.steepness(depth).min((0.95 - open_steep).max(0.0));
            out.lean = (q / trains.k).min(3.0 * out.amplitude);
            out.k = trains.k;
            out.omega = trains.omega;
            out.inshore = sp.inshore;
            // Their crests are the lines of equal distance to the waterline,
            // travelling inshore (down the distance).
            out.phase = trains_phase - trains.k * sp.distance;
        }
        let height = 2.0 * trains.amplitude * sp.coherence * sp.inside;
        if height > 0.0 {
            let slope = (sp.depth.abs() / sp.distance.abs().max(0.5)).clamp(0.01, 1.0);
            let t = (sp.depth / height).clamp(0.0, 1.0);
            let reach = trains.run_up(height, slope) * (1.0 - t * t * (3.0 - 2.0 * t));
            let (level, rate, accel) = trains.swash(trains_phase);
            out.swash = reach * level;
            out.swash_rate = reach * rate;
            out.swash_accel = reach * accel;
        }
        out
    }

    /// The shore trains' phase (φ - ω t) mod 2π at `seconds`, in f64.
    pub fn train_phase(trains: &ShoreTrains, seconds: f64) -> f32 {
        (f64::from(trains.phase) - f64::from(trains.omega) * seconds)
            .rem_euclid(std::f64::consts::TAU) as f32
    }

    /// The surface's height over its rest plane at the absolute world
    /// point `at` (xz) at `seconds`: the rest point whose displaced point
    /// lies over `at`, found by fixed-point steps (the crests lean, so the
    /// point over `at` came from elsewhere), then its height.
    pub fn height(&self, at: DVec2, seconds: f64) -> f32 {
        self.surface(at, seconds).height
    }

    /// [`Ocean::height`] with the motion of the water at that point of the
    /// surface: its particle's orbital velocity and acceleration (the time
    /// derivatives of its displacement). A floating body is carried by the
    /// one and buoyed by gravity less the other: smooth where the height at
    /// a fixed point is not (a steep crest sweeps past a fixed point at the
    /// wave's phase speed, while the water itself only turns over in its
    /// orbit).
    pub fn surface(&self, at: DVec2, seconds: f64) -> SurfacePoint {
        self.surface_near(at, seconds, None)
    }

    /// [`Ocean::surface`] near a `coast` (`None`: the open sea): every wave
    /// shoaled by the seabed under the rest point it comes from
    /// ([`Ocean::shoaling`]), the shore trains rolling in on top.
    pub fn surface_near(&self, at: DVec2, seconds: f64, coast: Option<&Coast<'_>>) -> SurfacePoint {
        let phases = self.phases(seconds, at);
        let trains_phase = coast.map_or(0.0, |c| Ocean::train_phase(&c.trains, seconds));
        let frame = coast.map(|c| (at - c.zero).as_vec2());
        let shoal_at = |rest: Vec2| match (coast, frame) {
            (Some(c), Some(f)) => self.shoaling(c.shore.sample(f + rest), &c.trains, trains_phase),
            _ => Shoaling::OPEN,
        };
        // Three-step 2x2 Newton-Raphson inversion for rest + D(rest) = 0: converges
        // quadratically without the Picard oscillation at high choppiness.
        let mut rest = Vec2::ZERO;
        for _ in 0..3 {
            let sh = shoal_at(rest);
            let mut dx = 0.0f32;
            let mut dz = 0.0f32;
            let mut jxx = 1.0f32;
            let mut jzz = 1.0f32;
            let mut jxz = 0.0f32;
            for ((w, &phase), &f) in self.waves.iter().zip(&phases).zip(&sh.open) {
                let (s, c) = math::sin_cos(w.k * w.direction.dot(rest) + phase);
                let lf = w.lean * f;
                dx += w.direction.x * lf * c;
                dz += w.direction.y * lf * c;
                let klfs = w.k * lf * s;
                jxx -= w.direction.x * w.direction.x * klfs;
                jzz -= w.direction.y * w.direction.y * klfs;
                jxz -= w.direction.x * w.direction.y * klfs;
            }
            if sh.amplitude > 0.0 {
                let (s, c) = math::sin_cos(sh.phase);
                dx += sh.inshore.x * sh.lean * c;
                dz += sh.inshore.y * sh.lean * c;
                let kl = sh.k * sh.lean * s;
                jxx -= sh.inshore.x * sh.inshore.x * kl;
                jzz -= sh.inshore.y * sh.inshore.y * kl;
                jxz -= sh.inshore.x * sh.inshore.y * kl;
            }
            let fx = rest.x + dx;
            let fz = rest.y + dz;
            let det = jxx * jzz - jxz * jxz;
            // Non-folding spectra have a positive Jacobian. Guard only
            // its singular limit, not a second (Picard) solver path.
            let inv = 1.0 / det.max(1e-6);
            rest.x -= (jzz * fx - jxz * fz) * inv;
            rest.y -= (-jxz * fx + jxx * fz) * inv;
        }
        let shoal = shoal_at(rest);
        let mut point = SurfacePoint {
            height: self.displaced(rest, &phases, &shoal).y,
            ..SurfacePoint::default()
        };
        // The phase falls by ω a second: d/dt of (lean cos θ, A sin θ).
        let mut orbit = |dir: Vec2, omega: f32, amplitude: f32, lean: f32, theta: f32, f: f32| {
            let (s, c) = math::sin_cos(theta);
            let (wv, wa) = (f * omega, f * omega * omega);
            let lean = Vec3::new(dir.x * lean, 0.0, dir.y * lean);
            point.velocity += lean * (s * wv) - Vec3::Y * (amplitude * c * wv);
            point.acceleration += -lean * (c * wa) - Vec3::Y * (amplitude * s * wa);
        };
        for ((w, &phase), &f) in self.waves.iter().zip(&phases).zip(&shoal.open) {
            let theta = w.k * w.direction.dot(rest) + phase;
            orbit(w.direction, w.omega, w.amplitude, w.lean, theta, f);
        }
        if shoal.amplitude > 0.0 {
            orbit(
                shoal.inshore,
                shoal.omega,
                shoal.amplitude,
                shoal.lean,
                shoal.phase,
                1.0,
            );
        }
        point.velocity.y += shoal.swash_rate;
        point.acceleration.y += shoal.swash_accel;
        point
    }

    /// The significant wave height the sea was made for (m).
    pub fn significant_height(&self) -> f32 {
        4.0 * (self
            .waves
            .iter()
            .map(|w| w.amplitude * w.amplitude * 0.5)
            .sum::<f32>())
        .sqrt()
    }
}

/// Fills `out` with waves of component `c` over `band` (its longest and
/// shortest, m): one in each of `out.len()` bands even in the logarithm of
/// the length, anywhere in its band but its edges (so no two keep a fixed
/// ratio and the sum never settles into a lattice), deep water's
/// dispersion, a triangular spread of `spread(at)` radians either side of
/// its direction (`at` 0 at the longest, 1 at the shortest) and fixed
/// phases. Their amplitudes share the variance of every wave of the
/// component under the angular frequency `cut` by the spectrum's density
/// over each one's band; they are round. `salt` sets their hashes apart.
fn sample_band(
    c: &SeaComponent,
    (long, short): (f32, f32),
    cut: f32,
    salt: u32,
    spread: impl Fn(f32) -> f32,
    out: &mut [OceanWave],
) {
    let n = out.len() as f32;
    let heading = math::atan2(c.direction.y, c.direction.x);
    let mut total = 0.0;
    for (i, w) in out.iter_mut().enumerate() {
        let id = i as u32 + salt;
        let at = (i as f32 + 0.5 + 0.4 * fixed(id, 3)) / n;
        let length = long * math::pow(short / long, at);
        let k = std::f32::consts::TAU / length;
        let omega = (GRAVITY * k).sqrt();
        let angle = heading + spread(at) * 0.5 * (fixed(id, 0) + fixed(id, 2));
        let (sin, cos) = math::sin_cos(angle);
        // The bands widen with ω (even in the logarithm): each wave's share
        // is S(ω) ω, held here until the shares are summed.
        let share = c.density(omega) * omega;
        total += share;
        *w = OceanWave {
            direction: Vec2::new(cos, sin),
            k,
            omega,
            amplitude: share,
            lean: 0.0,
            phase: std::f32::consts::PI * fixed(id, 1),
        };
    }
    let variance = c.variance_under(cut);
    for w in out.iter_mut() {
        w.amplitude = if total > 0.0 {
            (2.0 * variance * w.amplitude / total).sqrt()
        } else {
            0.0
        };
    }
}

/// Leans the crests of `waves` (in order of wavenumber) by Gerstner's
/// steepness, their steepnesses `Q k a` summing to `choppiness` (0 to 1) so
/// the sum's Jacobian stays above zero: each leans its amplitude times
/// `min(1, λ / k)` (`Q` at most 1, its own amplitude across), `λ` the
/// wavenumber at which the sum comes to `choppiness`, so the long waves
/// that make the crests lean whole.
fn lean(waves: &mut [OceanWave], choppiness: f32) {
    let choppiness = if choppiness.is_finite() {
        choppiness.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut whole = 0.0; // Σ k a of the waves at Q 1.
    let mut rest: f32 = waves.iter().map(|w| w.amplitude).sum();
    let mut lambda = f32::INFINITY;
    for w in waves.iter() {
        if rest <= 0.0 {
            break;
        }
        let l = (choppiness - whole) / rest;
        if l <= w.k {
            lambda = l;
            break;
        }
        whole += w.k * w.amplitude;
        rest -= w.amplitude;
    }
    for w in waves {
        w.lean = w.amplitude * (lambda / w.k).min(1.0);
    }
}

/// A point of the sea's surface ([`Ocean::surface`]): its height
/// over the rest level and its water's velocity and acceleration.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfacePoint {
    pub height: f32,
    pub velocity: Vec3,
    pub acceleration: Vec3,
}

/// A sea near a shore ([`Ocean::surface_near`]): the seabed under it, the
/// trains rolling in on it, and the absolute world xz of the zero of the
/// frame the seabed's grid lies in (og.WorldOrigin's).
#[derive(Clone, Copy, Debug)]
pub struct Coast<'a> {
    pub shore: &'a Shore,
    pub trains: ShoreTrains,
    pub zero: DVec2,
}

/// What the seabed under a point does to the sea there ([`Ocean::shoaling`]):
/// each open wave's factor (amplitude and lean), the shore train's
/// amplitude, lean, wavenumber, frequency, direction and phase there, and
/// the swash's rise of the level there (m) with its rate (m/s) and its
/// acceleration (m/s²).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shoaling {
    pub open: [f32; OCEAN_WAVES],
    pub amplitude: f32,
    pub lean: f32,
    pub k: f32,
    pub omega: f32,
    pub inshore: Vec2,
    pub phase: f32,
    pub swash: f32,
    pub swash_rate: f32,
    pub swash_accel: f32,
}

impl Shoaling {
    /// The open sea: every wave whole, no trains.
    pub const OPEN: Shoaling = Shoaling {
        open: [1.0; OCEAN_WAVES],
        amplitude: 0.0,
        lean: 0.0,
        k: 0.0,
        omega: 0.0,
        inshore: Vec2::ZERO,
        phase: 0.0,
        swash: 0.0,
        swash_rate: 0.0,
        swash_accel: 0.0,
    };
}

/// tanh, deterministic on every host ([`math::exp`]'s).
pub fn tanh(x: f32) -> f32 {
    if x >= 0.0 {
        1.0 - 2.0 / (math::exp(2.0 * x) + 1.0)
    } else {
        -tanh(-x)
    }
}

/// The wavenumber (rad/m) past which a sea at wind `speed` (m/s) has no
/// waves: the short end of its last band, 1/32 of the peak's length or a
/// metre, whichever is shorter (0.65 m at 5 m/s, 1 m from 6.2 m/s). What a
/// renderer adds on top starts here, so no wave is drawn twice.
pub fn shortest_wavenumber(speed: f32) -> f32 {
    let omega_p = 0.877 * GRAVITY / speed.max(CALM);
    (SHORTEST * omega_p * omega_p / GRAVITY).max(std::f32::consts::TAU / SHORTEST_LENGTH)
}

/// The mean square slope of a sea at wind `speed` (m/s) Cox and Munk (1954)
/// measured from the sun's glitter: the whole of a clean sea's.
pub fn clean_slopes(speed: f32) -> f32 {
    0.003 + 0.00512 * speed
}

/// The total mean square slope (both axes) of a clean sea at wind speed
/// `wind_speed` (m/s), 10 m over it, that Cox and Munk (1954) measured from
/// the sun's glitter, `0.003 + 0.00512 U`: every wave's, the shortest
/// included, so what a renderer draws of a sea's slopes falls short of it
/// by the slopes it leaves unresolved.
pub fn cox_munk(wind_speed: f32) -> f32 {
    0.003 + 0.00512 * wind_speed.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A digest of every number of a sea: a change in how a state makes its
    /// waves changes it.
    fn digest(o: &Ocean) -> u64 {
        o.waves.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, w| {
            [
                w.direction.x,
                w.direction.y,
                w.k,
                w.omega,
                w.amplitude,
                w.lean,
                w.phase,
            ]
            .iter()
            .fold(h, |h, v| {
                (h ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3)
            })
        })
    }

    /// The tick floats bodies on these waves on every host: a state makes
    /// the same sea each time and the same bits everywhere.
    #[test]
    fn a_sea_state_makes_one_sea() {
        let state = SeaState {
            wind: Vec2::new(9.0, -4.0),
            fetch: 60_000.0,
            swell: Some(Swell {
                direction: Vec2::new(0.6, 0.8),
                height: 1.4,
                period: 11.0,
            }),
            choppiness: 0.6,
        };
        let a = Ocean::of(&state).expect("a sea");
        assert_eq!(a, Ocean::of(&state).expect("a sea"));
        assert_eq!(digest(&a), 0xd12c_ffda_c684_6a9e);
    }
}
