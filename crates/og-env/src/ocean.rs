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
//! Each wave is a deep-water Gerstner wave (`ω = √(g k)`) travelling at
//! an angle to its component's direction (a spread wider the shorter the
//! wave), with a fixed phase; within its band each wave lies at random, so
//! no two keep a fixed ratio and the sum never settles into a lattice.
//! `choppiness` leans the wind sea's crests by Gerstner's steepness, shared
//! by the waves' heights so the sum never folds over.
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
//! shore trains roll in on it, steepen, pitch forward and break, and their
//! swash runs up and back down the beach ([`ShoreTrains::run_up`]): the surface the tick floats bodies on
//! includes the swash's rise of the level, its rate and its acceleration.
//!
//! Everything is deterministic: the transcendentals are [`og_core::math`]'s,
//! and the time and the place enter as each wave's phase,
//! `(φ - ω t + k d · o) mod 2π` at a point `o`, computed in `f64`, so long
//! games and far places keep their precision.

mod spectrum;

pub use crate::shore::{BREAKING, Shore, ShorePoint, ShoreTrains};
use crate::shore::{GREEN_MAX, GROUP_MAX, smoothstep};
use og_core::math::{self, DVec2, Vec2, Vec3};
pub use spectrum::{SeaComponent, SeaSource, SeaSpectrum};

/// How many waves a sea sums: forty for its wind sea and eight for its
/// swell, or all of them for the one it has ([`Ocean::of`]).
pub const OCEAN_WAVES: usize = 48;

/// Standard gravity, m/s².
pub const GRAVITY: f32 = 9.81;

/// Below this wind (m/s) there is no sea.
const CALM: f32 = 0.1;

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

/// The shore trains at a point of the seabed, among open waves of a given
/// variance there.
struct Surf {
    /// [`ShoreTrains::wander`]'s phase and group.
    wander: f32,
    group: f32,
    /// What the breaking height leaves of the waves (1: all).
    cap: f32,
    /// The trains' own, capped (m).
    amplitude: f32,
    /// How hard they break (0..1).
    breaking: f32,
}

impl Surf {
    fn at(sp: &ShorePoint, trains: &ShoreTrains, var: f32) -> Surf {
        let depth = sp.depth.max(0.0);
        let (wander, group) = trains.wander(sp.at);
        let amplitude = trains.amplitude
            * trains.rise(depth)
            * trains.growth(depth)
            * group
            * sp.coherence
            * sp.inside;
        let height = (16.0 * var + 4.0 * amplitude * amplitude).sqrt();
        let limit = BREAKING * depth;
        let cap = if height > limit {
            1.0 + (limit / height - 1.0) * sp.inside
        } else {
            1.0
        };
        Surf {
            wander,
            group,
            cap,
            amplitude: amplitude * cap,
            breaking: smoothstep(0.9, 1.0, height / limit.max(1e-6)) * sp.inside,
        }
    }
}

impl Ocean {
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
        let mut d = Vec3::ZERO;
        for (w, &phase) in self.waves.iter().zip(phases) {
            let (s, c) = math::sin_cos(w.k * w.direction.dot(p) + phase);
            d.x += w.direction.x * w.lean * c;
            d.y += w.amplitude * s;
            d.z += w.direction.y * w.lean * c;
        }
        d
    }

    /// How the seabed `at` a point (`None`: the open sea) changes this sea
    /// there, with `trains` rolling in: each wave shoaled by `tanh(k d)`
    /// (Crest's and the TMA spectrum's depth attenuation: none in water
    /// deeper than half its length, all of it on the beach); the trains
    /// risen in the shallows, grown by Green's law ([`ShoreTrains::growth`])
    /// and swelling in their groups along the shore
    /// ([`ShoreTrains::wander`]); and the whole capped at the breaking
    /// height, a height of 0.78 d (McCowan's limit, which the surf zone
    /// saturates at; the trains' crest-to-trough height with the open sea's
    /// significant height). How far it is capped is how hard the trains
    /// break there (`Shoaling::breaking`). Their orbits sweep the shallow
    /// water's `a / tanh(k d)` along their travel, stretched towards all of
    /// their steepness as they near breaking ([`ShoreTrains::standing`]),
    /// the crest pitched forward ([`ShoreTrains::pitch`]), never folding
    /// with the open sea's, never sweeping faster than one and a half
    /// times the shallow water's wave speed `√(g d)` and never past the
    /// shore's own reach ([`ShorePoint::reach`]). The trains' swash (`Shoaling::swash`) is the
    /// rise of the water's level by their run-up over the beach's slope
    /// there ([`ShoreTrains::run_up`], [`ShorePoint::slope`]), up the beach and back each period
    /// at their phase there ([`ShoreTrains::swash`]), fading seaward over
    /// the inner surf zone (where the beach is less deep than the trains
    /// are high: the beach's own depth, so a rock on it lifts no water), where the bores that drive it are still waves. Near the
    /// seabed grid's edge it all fades to the open sea. `trains_phase` is
    /// their (φ - ω t) mod 2π now ([`Ocean::train_phase`]).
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
        let var = self.shoaled(depth, sp.inside, &mut out.open);
        let Surf {
            wander,
            group,
            cap,
            amplitude,
            breaking,
        } = Surf::at(&sp, trains, var);
        let mut open_steep = 0.0;
        for (f, w) in out.open.iter_mut().zip(&self.waves) {
            *f *= cap;
            open_steep += w.k * w.lean * *f;
        }
        out.amplitude = amplitude;
        if out.amplitude > 0.0 {
            let k = trains.k;
            // Gerstner's steepness for the whole sweep: what the open sea
            // leaves of 0.95, so the sum never folds over.
            let q = trains.steepness(depth).min((0.95 - open_steep).max(0.0));
            let orbit = out.amplitude / tanh(k * depth).max(0.05);
            let pitch = trains.pitch(depth);
            let own = orbit * (1.0 + pitch * pitch).sqrt();
            // A particle never outruns the shallow water's waves by much (they
            // break when it does): the sweep's speed stays within 1.5 √(g d).
            let fastest = 1.5 * (GRAVITY * depth.max(1e-4)).sqrt() / trains.omega;
            let sweep = (own + (q / k - own) * trains.standing(depth))
                .min(q / k)
                .min(fastest)
                .min(sp.reach);
            let scale = sweep / own.max(1e-6);
            out.lean = orbit * scale;
            out.skew = orbit * pitch * scale;
            out.k = k;
            out.omega = trains.omega;
            out.inshore = sp.inshore;
            // Their crests are the lines of equal distance to the waterline,
            // travelling inshore (down the distance).
            out.phase = trains_phase + wander - k * sp.distance;
            out.breaking = breaking;
        }
        let height = 2.0 * trains.amplitude * group * sp.coherence * sp.inside;
        if height > 0.0 {
            let reach = trains.run_up(height, sp.slope)
                * (1.0 - smoothstep(0.0, height, sp.slope * sp.distance));
            let (level, rate, accel) = trains.swash(trains_phase + wander);
            out.swash = reach * level;
            out.swash_rate = reach * rate;
            out.swash_accel = reach * accel;
        }
        out
    }

    /// How much of each wave the bed leaves at `depth`, `inside` its grid,
    /// and the variance of them all (m²).
    fn shoaled(&self, depth: f32, inside: f32, open: &mut [f32; OCEAN_WAVES]) -> f32 {
        let mut var = 0.0;
        for (f, w) in open.iter_mut().zip(&self.waves) {
            *f = 1.0 + (tanh(w.k * depth) - 1.0) * inside;
            var += (w.amplitude * *f) * (w.amplitude * *f) * 0.5;
        }
        var
    }

    /// Calls `each` with every sample of `shore` within `radius` of `at`,
    /// every one or every few (they stay where they are as the point moves),
    /// where `trains` break: the sample, its area (m²), their amplitude there,
    /// how hard they break and their phase over their phase at the shore.
    pub(crate) fn surf(
        &self,
        shore: &Shore,
        trains: &ShoreTrains,
        at: Vec2,
        radius: f32,
        mut each: impl FnMut(Vec2, ShorePoint, f32, f32, f32, f32),
    ) {
        const DEPTHS: usize = 16;
        let step = (radius / (64.0 * shore.cell)).ceil().max(1.0);
        let across = step * shore.cell;
        let last = Vec2::new((shore.columns - 1) as f32, (shore.rows - 1) as f32) / step;
        let from = ((at - shore.origin - radius) / across)
            .ceil()
            .max(Vec2::ZERO);
        let to = ((at - shore.origin + radius) / across)
            .floor()
            .min(last.floor());
        if from.cmpgt(to).any() {
            return;
        }
        let mut open = [0.0; OCEAN_WAVES];
        // The deepest any of them break: none does in deeper water.
        let mut deepest = {
            let highest = trains.amplitude * GROUP_MAX * GREEN_MAX;
            let all = self.shoaled(f32::MAX, 1.0, &mut open);
            (16.0 * all + 4.0 * highest * highest).sqrt() / (0.9 * BREAKING)
        };
        let mut breaks = 0.0;
        for _ in 0..8 {
            let depth = 0.5 * (breaks + deepest);
            let highest = trains.amplitude * GROUP_MAX * trains.rise(depth) * trains.growth(depth);
            let all = self.shoaled(depth, 1.0, &mut open);
            if (16.0 * all + 4.0 * highest * highest).sqrt() > 0.9 * BREAKING * depth {
                breaks = depth;
            } else {
                deepest = depth;
            }
        }
        // The open sea's share is the depth's alone: its deviation, which goes
        // as the depth in the shallows, at depths spread evenly.
        let deviations: [f32; DEPTHS + 1] = std::array::from_fn(|i| {
            let depth = deepest * i as f32 / DEPTHS as f32;
            self.shoaled(depth, 1.0, &mut open).sqrt()
        });
        for z in from.y as i64..=to.y as i64 {
            for x in from.x as i64..=to.x as i64 {
                let (column, row) = (x as usize * step as usize, z as usize * step as usize);
                let depth = shore.texels[row * shore.columns as usize + column].x;
                if depth <= 0.0 || depth >= deepest {
                    continue;
                }
                let p = shore.origin + Vec2::new(x as f32, z as f32) * across;
                if p.distance_squared(at) >= radius * radius {
                    continue;
                }
                let Some(sp) = shore.sample(p) else {
                    continue;
                };
                let var = if sp.inside < 1.0 {
                    self.shoaled(depth, sp.inside, &mut open)
                } else {
                    let along = depth / deepest * DEPTHS as f32;
                    let i = (along as usize).min(DEPTHS - 1);
                    let near = deviations[i];
                    let deviation = near + (deviations[i + 1] - near) * (along - i as f32);
                    deviation * deviation
                };
                let surf = Surf::at(&sp, trains, var);
                if surf.breaking > 0.0 && surf.amplitude > 0.0 {
                    let phase = surf.wander - trains.k * sp.distance;
                    each(p, sp, across * across, surf.amplitude, surf.breaking, phase);
                }
            }
        }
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
        // Run-up is a level over the local beach, not part of the particles'
        // orbit. A receding wave must not carry the dry beach's film offshore.
        let local = shoal_at(Vec2::ZERO);
        // Newton inversion for rest + D(rest) = 0. The Jacobian holds the
        // bed fixed, so backtrack when a slope makes a coastal step worse.
        let mut rest = Vec2::ZERO;
        let mut best = Vec2::ZERO;
        let mut shoal = local;
        let mut error = f32::INFINITY;
        for i in 0..if coast.is_some() { 8 } else { 3 } {
            let sh = if i == 0 { local } else { shoal_at(rest) };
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
                let sweep = sh.lean * c + sh.skew * s;
                dx += sh.inshore.x * sweep;
                dz += sh.inshore.y * sweep;
                let kl = sh.k * (sh.lean * s - sh.skew * c);
                jxx -= sh.inshore.x * sh.inshore.x * kl;
                jzz -= sh.inshore.y * sh.inshore.y * kl;
                jxz -= sh.inshore.x * sh.inshore.y * kl;
            }
            let fx = rest.x + dx;
            let fz = rest.y + dz;
            if coast.is_some() {
                let residual = fx * fx + fz * fz;
                if residual >= error {
                    rest = (rest + best) * 0.5;
                    continue;
                }
                best = rest;
                shoal = sh;
                error = residual;
                if error < 1e-8 {
                    break;
                }
            }
            let det = jxx * jzz - jxz * jxz;
            // Non-folding spectra have a positive Jacobian. Guard only
            // its singular limit, not a second (Picard) solver path.
            let inv = 1.0 / det.max(1e-6);
            rest.x -= (jzz * fx - jxz * fz) * inv;
            rest.y -= (-jxz * fx + jxx * fz) * inv;
        }
        if coast.is_some() {
            rest = best;
        }
        // Height and both derivatives share the phase at the accepted rest point.
        let mut point = SurfacePoint::default();
        // The phase falls by ω a second: d/dt of (lean cos θ, A sin θ).
        let mut orbit =
            |dir: Vec2, omega: f32, amplitude: f32, lean: f32, (s, c): (f32, f32), f: f32| {
                point.height += amplitude * s * f;
                let (wv, wa) = (f * omega, f * omega * omega);
                let lean = Vec3::new(dir.x * lean, 0.0, dir.y * lean);
                point.velocity += lean * (s * wv) - Vec3::Y * (amplitude * c * wv);
                point.acceleration += -lean * (c * wa) - Vec3::Y * (amplitude * s * wa);
            };
        for ((w, &phase), &f) in self.waves.iter().zip(&phases).zip(&shoal.open) {
            let theta = w.k * w.direction.dot(rest) + phase;
            orbit(
                w.direction,
                w.omega,
                w.amplitude,
                w.lean,
                math::sin_cos(theta),
                f,
            );
        }
        if shoal.amplitude > 0.0 {
            let (s, c) = math::sin_cos(shoal.phase);
            orbit(
                shoal.inshore,
                shoal.omega,
                shoal.amplitude,
                shoal.lean,
                (s, c),
                1.0,
            );
            // The forward pitch, skew · sin θ along the travel.
            let skew = Vec3::new(shoal.inshore.x, 0.0, shoal.inshore.y) * shoal.skew;
            point.velocity -= skew * (c * shoal.omega);
            point.acceleration -= skew * (s * shoal.omega * shoal.omega);
        }
        // The swash raises and lowers the level itself.
        point.height += local.swash;
        point.velocity.y += local.swash_rate;
        point.acceleration.y += local.swash_accel;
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
/// amplitude, its sweep along its travel (`lean · cos θ + skew · sin θ`:
/// the orbit's and the crest's forward pitch), wavenumber, frequency,
/// direction and phase there, how hard it breaks there (0..1), and the
/// swash's rise of the level there (m) with its rate (m/s) and its
/// acceleration (m/s²).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shoaling {
    pub open: [f32; OCEAN_WAVES],
    pub amplitude: f32,
    pub lean: f32,
    pub skew: f32,
    pub k: f32,
    pub omega: f32,
    pub inshore: Vec2,
    pub phase: f32,
    pub breaking: f32,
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
        skew: 0.0,
        k: 0.0,
        omega: 0.0,
        inshore: Vec2::ZERO,
        phase: 0.0,
        breaking: 0.0,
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

    #[test]
    fn a_receding_train_leaves_run_up_on_the_beach() {
        // A 1:2 beach with only the shore train. Follow a particle from
        // the swash zone out past the run-up, then query over its new xz.
        let depth: Vec<_> = (0..32 * 32).map(|i| (i % 32) as f32 * 0.5 - 7.75).collect();
        let shore = Shore::new(Vec2::splat(-15.5), 1.0, 32, 32, &depth).unwrap();
        let sea = Ocean {
            waves: [OceanWave::default(); OCEAN_WAVES],
        };
        let trains = ShoreTrains::new(2.0, 1.0, 0.0);
        let coast = Coast {
            shore: &shore,
            trains,
            zero: DVec2::ZERO,
        };
        let time = 1.5;
        let phase = Ocean::train_phase(&trains, time);
        let rest = Vec2::X * 1.5;
        let wave = sea.shoaling(shore.sample(rest), &trains, phase);
        let (s, c) = math::sin_cos(wave.phase);
        let at = rest + wave.inshore * (wave.lean * c + wave.skew * s);
        assert!(wave.swash > 0.4);
        assert_eq!(sea.shoaling(shore.sample(at), &trains, phase).swash, 0.0);
        let point = sea.surface_near(at.as_dvec2(), time, Some(&coast));
        assert!((point.height - wave.amplitude * s).abs() < 0.002);
    }
}
