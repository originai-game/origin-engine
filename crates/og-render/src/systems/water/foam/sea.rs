//! What the field reads of the sea it steps, from its waves' block
//! ([`WavesGpu`]): the waves at a step's time, the deviation of the
//! Jacobian a level's texels resolve, and the surface's drift.

use crate::systems::water::waves::WavesGpu;
use glam::Vec2;

/// The sea's waves `ago` seconds before the frame's: each Gerstner wave's
/// and the shore trains' phase turned back (it grows by ω a second back
/// in time), in f64 and folded, so a step far back draws its very crests.
pub(super) fn rephased(waves: &WavesGpu, ago: f64) -> WavesGpu {
    let mut w = *waves;
    let tau = std::f64::consts::TAU;
    for i in 0..w.head[0] as usize {
        let omega = f64::from(w.waves[2 * i + 1][2]);
        w.waves[2 * i][3] = (f64::from(w.waves[2 * i][3]) + omega * ago).rem_euclid(tau) as f32;
    }
    w.trains[3] = (f64::from(w.trains[3]) + f64::from(w.trains[1]) * ago).rem_euclid(tau) as f32;
    w
}

/// The share of a wave of wavenumber `k` (rad/m) whose variance a texel
/// `texel` metres across holds (water_waves.wgsl pixel_keep's, squared).
fn kept(k: f32, texel: f32) -> f32 {
    (-0.25 * (k * texel).powi(2)).exp()
}

/// The deviation of the Jacobian the sea's waves give a surface read over
/// texels `texel` metres across, its field weighed by `field` (water_waves
/// wgsl `stats.y` is its whole): each Gerstner wave's divergence's
/// variance `(k l)² / 2`, the field's shared over its cascades by the slope
/// variance each holds, every wave's kept as a texel holds it.
pub(super) fn resolved_sigma(waves: &WavesGpu, texel: f32, field: f32) -> f32 {
    let mut whole = 0.0;
    let mut held = 0.0;
    for i in 0..waves.head[0] as usize {
        let a = waves.waves[2 * i];
        let b = waves.waves[2 * i + 1];
        let k = Vec2::new(a[0], a[1]).length();
        let v = (k * Vec2::new(b[0], b[1]).length()).powi(2) * 0.5;
        whole += v;
        held += v * kept(k, texel);
    }
    let cascades = &waves.bands[..waves.head[1] as usize];
    let slopes: f32 = cascades.iter().map(|b| b[1]).sum();
    let field_whole = (waves.stats[1].powi(2) - whole).max(0.0);
    if slopes > 0.0 {
        for b in cascades {
            held += field_whole * b[1] / slopes * kept(b[0], texel) * field * field;
        }
    }
    held.sqrt()
}

/// The sea's wind (m/s, frame xz).
pub(super) fn wind(waves: &WavesGpu) -> Vec2 {
    Vec2::new(waves.tail[2], waves.tail[3]) * waves.stats[2]
}

/// The sea's surface drift (m/s, frame xz): the wind's (3 % of it) and the
/// waves' Stokes drift at the surface, `ω k a²` along each Gerstner wave
/// and, for each cascade of the field, its phase speed `√(g / k)` times
/// twice the mean square slope it holds, along the wind.
pub(super) fn drift(waves: &WavesGpu) -> Vec2 {
    let mut d = wind(waves) * WIND_DRIFT;
    for i in 0..waves.head[0] as usize {
        let a = waves.waves[2 * i];
        let omega = waves.waves[2 * i + 1][2];
        d += Vec2::new(a[0], a[1]) * (omega * a[2] * a[2]);
    }
    let along = Vec2::new(waves.tail[2], waves.tail[3]);
    for b in &waves.bands[..waves.head[1] as usize] {
        if b[0] > 0.0 {
            d += along * ((og_env::ocean::GRAVITY / b[0]).sqrt() * 2.0 * b[1]);
        }
    }
    d
}

/// The wind's surface drift, a share of its speed (web-ocean's 3 %).
pub(super) const WIND_DRIFT: f32 = 0.03;
