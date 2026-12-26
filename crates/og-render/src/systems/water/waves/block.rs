//! A body's block of the wave composer in its uniform ([`WavesGpu`],
//! `WavesBlock` in water_waves.wgsl): what its vertices and pixels read of
//! its waves this frame.

use super::WaveFrame;
use super::field::{Field, FieldKey};
use crate::systems::water::body::{WaterBody, WaterForm};
use bytemuck::{Pod, Zeroable};
use glam::{DVec2, Vec2};
use og_env::ocean::{OCEAN_WAVES, Ocean, SeaSpectrum};

/// The most clipmap levels a block holds.
pub(crate) const MAX_LEVELS: usize = 12;
/// The most cascades a wave field has.
pub(crate) const MAX_CASCADES: usize = 4;

/// `WavesBlock` in water_waves.wgsl (its fields documented there).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct WavesGpu {
    pub head: [f32; 4],
    pub clock: [f32; 4],
    pub stats: [f32; 4],
    pub tail: [f32; 4],
    pub trains: [f32; 4],
    pub shore: [f32; 4],
    pub clip: [f32; 4],
    pub rect: [f32; 4],
    pub rect_axis: [f32; 4],
    pub levels: [[f32; 4]; MAX_LEVELS],
    pub cascades: [[f32; 4]; MAX_CASCADES],
    pub bands: [[f32; 4]; MAX_CASCADES],
    pub waves: [[f32; 4]; 2 * OCEAN_WAVES],
    pub shoal: ShoalRows,
}

/// [`shoal_rows`]' rows, one per depth.
type ShoalRows = [[f32; 4]; 64];

/// A sea's Gerstner waves and what a seabed leaves of them together.
pub(super) type ShoaledOcean = (Ocean, ShoalRows);

/// What the seabed leaves of a sea's Gerstner waves together at depths from
/// 0 to 512 m (water_waves.wgsl `shoal_sums`): with `f = tanh(k d)`, the
/// sums over the waves of `a² f / 2`, the root of that of `(a f)² / 2` (as
/// the depth near the shore, so it reads straight between two rows) and that
/// of `k lean f`, then the depth.
pub(super) fn shoal_rows(sea: &Ocean) -> ShoalRows {
    std::array::from_fn(|i| {
        let depth = ((11.0 * i as f64 / 63.0).exp2() - 1.0) / 4.0;
        let [mut once, mut twice, mut steep] = [0.0; 3];
        for w in &sea.waves {
            let (k, a, lean) = (f64::from(w.k), f64::from(w.amplitude), f64::from(w.lean));
            let f = (k * depth).tanh();
            once += a * a * 0.5 * f;
            twice += a * a * 0.5 * f * f;
            steep += k * lean * f;
        }
        [once as f32, twice.sqrt() as f32, steep as f32, depth as f32]
    })
}

/// The sea's Gerstner rows of [`WavesGpu::waves`] at `seconds` and the
/// frame's `origin` (absolute world xz): each wave's vector, amplitude and
/// phase at the origin (f64, so the pattern stays put in the world as the
/// origin moves), then its lean and angular frequency.
pub(crate) fn gerstner_rows(
    sea: &Ocean,
    seconds: f64,
    origin: glam::DVec2,
) -> [[f32; 4]; 2 * OCEAN_WAVES] {
    let mut rows = [[0.0; 4]; 2 * OCEAN_WAVES];
    let phases = sea.phases(seconds, origin);
    for (i, (w, phase)) in sea.waves.iter().zip(phases).enumerate() {
        let k = w.direction * w.k;
        let lean = w.direction * w.lean;
        rows[2 * i] = [k.x, k.y, w.amplitude, phase];
        rows[2 * i + 1] = [lean.x, lean.y, w.omega, 0.0];
    }
    rows
}

/// What a sea's Gerstner waves draw of its slopes (their mean square slope,
/// both axes) and of its Jacobian (the variance of its divergence, the
/// crests' lean).
pub(crate) fn gerstner_moments(sea: &Ocean) -> (f64, f64) {
    sea.waves.iter().fold((0.0, 0.0), |(s, j), w| {
        let (k, a, l) = (f64::from(w.k), f64::from(w.amplitude), f64::from(w.lean));
        (s + (k * a).powi(2) * 0.5, j + (k * l).powi(2) * 0.5)
    })
}

/// The share of a clean sea's mean square slope that lies along the wind at
/// `speed` (m/s): Cox and Munk's (1954) upwind `0.003 + 0.00316 U` over
/// their total `0.003 + 0.00508 U` (crosswind `0.00192 U`).
pub(crate) fn upwind_share(speed: f32) -> f32 {
    let u = speed.max(0.0);
    (0.003 + 0.00316 * u) / (0.003 + 0.00508 * u)
}

/// Body `body`'s block but its clipmap's rows.
pub(super) fn body_block(
    frame: &WaveFrame<'_>,
    body: &WaterBody,
    field: Option<&Field>,
    ocean: Option<&ShoaledOcean>,
) -> WavesGpu {
    let mut g = WavesGpu::zeroed();
    g.clock = [
        crate::systems::water::uniform::clock(frame.seconds),
        frame.dt,
        0.0,
        0.0,
    ];
    let origin = DVec2::new(frame.origin.x, frame.origin.z);
    if let Some(f) = field {
        g.head[1] = f.cascades.len() as f32;
        for (c, &(tile, middle, slopes)) in f.cascades.iter().enumerate() {
            let at = |o: f64| (o / tile).rem_euclid(1.0) as f32;
            g.cascades[c] = [
                (1.0 / tile) as f32,
                at(origin.x),
                at(origin.y),
                (tile / f64::from(f.texels)) as f32,
            ];
            g.bands[c] = [middle as f32, slopes as f32, 0.0, 0.0];
        }
    }
    let field_slopes = field.map_or(0.0, Field::slope_variance);
    let field_jacobian = field.map_or(0.0, |f| f.lambda * f.lambda * f.slope_variance());
    let (sea, amp) = match &body.form {
        WaterForm::Sea(s) => {
            if let Some((o, shoal)) = ocean {
                g.head[0] = og_env::ocean::OCEAN_WAVES as f32;
                g.waves = gerstner_rows(o, frame.seconds, origin);
                g.shoal = *shoal;
            }
            if let Some(shore) = &s.shore {
                let t = &shore.trains;
                g.trains = [
                    t.k,
                    t.omega,
                    t.amplitude,
                    Ocean::train_phase(t, frame.seconds),
                ];
                g.shore = [shore.origin.x, shore.origin.y, 0.0, 0.0];
            }
            let sea = field.map_or_else(|| SeaSpectrum::of(&s.state), |f| f.sea);
            (sea, 1.0)
        }
        WaterForm::Lake(l) => {
            let sea = field.map_or_else(
                || SeaSpectrum::of(&FieldKey::inland(frame.wind).state()),
                |f| f.sea,
            );
            (sea, l.exposure.clamp(0.0, 1.0))
        }
        WaterForm::River(r) => {
            let deepest = r.course.depths().iter().copied().fold(0.0f32, f32::max);
            g.clock[2] = deepest;
            // River ripple phases at the frame origin. Deep water dispersion
            // with surface tension, folded in double precision like the sea.
            for (band, k) in g
                .bands
                .iter_mut()
                .zip([DVec2::new(23.0, 14.0), DVec2::new(-32.0, 61.0)])
            {
                let (omega, _) = super::spectrum::dispersion(k.length());
                band[1] = k.x as f32;
                band[2] = k.y as f32;
                band[3] = (origin.dot(k) - omega * frame.seconds).rem_euclid(std::f64::consts::TAU)
                    as f32;
            }
            let sea = field.map_or_else(
                || SeaSpectrum::of(&FieldKey::inland(frame.wind).state()),
                |f| f.sea,
            );
            (sea, 1.0)
        }
    };
    g.head[3] = amp;
    let (wave_slopes, wave_jacobian) = ocean.map_or((0.0, 0.0), |(o, _)| gerstner_moments(o));
    let speed = sea.wind_speed;
    // Cox and Munk's slopes are a sea's under a wind that raises waves; over a lake or a river the wind raises none
    // under about 1 m/s and its ripples grow in by some 3 m/s (the onset of wind waves on still water: Kahma and
    // Donelan 1988), so a still pond is a mirror.
    let onset = match body.form {
        WaterForm::Sea(_) => 1.0,
        _ => smoothstep(1.0, 3.0, speed),
    };
    let cox_munk = og_env::ocean::cox_munk(speed) * onset;
    let jacobian = (wave_jacobian + field_jacobian * f64::from(amp * amp)).sqrt() as f32;
    g.stats = [sea.significant_height() * amp, jacobian, speed, cox_munk];
    let wind = sea
        .wind
        .map(|w| w.direction)
        .or(sea.swell.map(|s| s.direction))
        .unwrap_or(Vec2::X);
    g.tail = [
        (f64::from(cox_munk) - wave_slopes - field_slopes).max(0.0) as f32,
        upwind_share(speed),
        wind.x,
        wind.y,
    ];
    g
}

use og_core::math::smoothstep;
