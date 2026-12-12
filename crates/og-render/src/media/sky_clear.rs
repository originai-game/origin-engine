//! The clear sky's light the clouds are lit by besides the sun (sky_look.wgsl
//! `clear_sky_light`, `low_sky_light`): the sky as drawn without its clouds,
//! integrated on the CPU over a few hemispheres. The live sky's capture holds
//! the clouds themselves, and clouds lit by their own capture converged
//! several times too dark (an overcast noon drawn as night).

use crate::ProceduralSky;
use glam::Vec3;

/// CPU twin of `sky.wgsl` `sky_rolloff`: rolls off strongly saturated sky
/// highlights while preserving hue, so clear-sky cloud ambient matches the
/// drawn physical sky at sunset/sunrise instead of over-lighting clouds.
fn sky_rolloff(c: Vec3, knee: f32, chroma: f32) -> Vec3 {
    let m = c.x.max(c.y).max(c.z);
    if m <= knee {
        return c;
    }
    let saturation = 1.0 - c.x.min(c.y).min(c.z) / m;
    let w = ramp(0.3, 0.7, saturation);
    let rolled = knee + (m - knee) / (1.0 + (m - knee) / knee);
    let over = ramp(knee, 3.0 * knee, m);
    let exp = 1.0 + chroma * w * over;
    let ratio = c / m;
    let hue = Vec3::new(
        ratio.x.max(0.0).powf(exp),
        ratio.y.max(0.0).powf(exp),
        ratio.z.max(0.0).powf(exp),
    );
    mix3(c, hue * rolled, w)
}

/// The clear sky's radiance along unit `d` as the sky pass draws it
/// (sky.wgsl `sky_physical_look`) without the sun's disc, the stars or the
/// moon's disc: the air's scattering of the sun and the moon and the
/// night's floor, rolled off as the sky is.
fn clear_sky(p: &ProceduralSky, d: Vec3) -> Vec3 {
    let air = &p.sky.air;
    let sun = p.sun_direction.normalize_or(Vec3::Y);
    let moon = p.moon_light();
    let moonlit = if moon == Vec3::ZERO {
        Vec3::ZERO
    } else {
        air.radiance(air.altitude, d, p.sky.moon_toward(sun), 8) * moon
    };
    let raw =
        air.radiance(air.altitude, d, sun, 8) * p.sun_light + moonlit + air.night.max(Vec3::ZERO);
    sky_rolloff(raw, 0.6, 0.8)
}

/// The clear sky's light on surfaces facing overhead, then horizontally
/// towards the sun's bearing, away from it and across it: the cosine
/// weighted mean of [`clear_sky`] over each hemisphere (the irradiance over
/// π, as the image-based light holds it), by a fixed quadrature of three
/// rings of eight. What the clouds are lit by besides the sun (sky_look.wgsl
/// `clear_sky_light`): the sky above and around them, which holds no
/// clouds.
fn clear_sky_light(p: &ProceduralSky) -> [Vec3; 4] {
    let s = p.sun_direction.normalize_or(Vec3::Y);
    let toward = Vec3::new(s.x, 0.0, s.z).normalize_or(Vec3::Z);
    let across = Vec3::new(-toward.z, 0.0, toward.x);
    [Vec3::Y, toward, -toward, across].map(|n| clear_sky_mean(p, n))
}

/// Cached `(clear_sky_light, clear_sky_mean(NEG_Y))` keyed by the exact
/// sky: 120 CPU atmosphere marches a frame spared while the sky and the sun
/// hold still.
pub(crate) fn clear_sky_light_cached(p: &ProceduralSky) -> ([Vec3; 4], Vec3) {
    const CAP: usize = 8;
    type Entry = (ProceduralSky, ([Vec3; 4], Vec3));
    static CACHE: std::sync::Mutex<Vec<Entry>> = std::sync::Mutex::new(Vec::new());
    {
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = cache.iter().position(|(k, _)| k == p) {
            let entry = cache.remove(i);
            let out = entry.1;
            cache.push(entry);
            return out;
        }
    }
    let out = (clear_sky_light(p), clear_sky_mean(p, Vec3::NEG_Y));
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = cache.iter().position(|(k, _)| k == p) {
        let entry = cache.remove(i);
        let existing = entry.1;
        cache.push(entry);
        return existing;
    }
    if cache.len() >= CAP {
        cache.remove(0);
    }
    cache.push((*p, out));
    out
}

/// Clear-sky luminance on an upward-facing surface, before camera exposure.
fn overhead(p: &ProceduralSky) -> f32 {
    clear_sky_light_cached(p).0[0]
        .dot(Vec3::new(0.2126, 0.7152, 0.0722))
        .max(1e-12)
}

pub(crate) fn live_light(scene: &crate::RenderScene) -> Option<f32> {
    scene
        .sky_captured()
        .then(|| overhead(&scene.lighting.environment.sky))
}

/// Two stops from the light a cache was built under, or a switch to/from a live sky.
pub(crate) fn light_changed(old: Option<f32>, now: Option<f32>) -> bool {
    match (old, now) {
        (Some(a), Some(b)) => a.max(b) >= 4.0 * a.min(b),
        _ => old != now,
    }
}

/// The scale the sky's own images hold its radiance in (the Sky-View LUT,
/// the live sky's capture and what is filtered from it: half floats, which
/// hold nothing under 6·10⁻⁸ and have their precision only above 6·10⁻⁵):
/// the power of four that brings the clear sky's mean overhead to a
/// sixteenth or more, never under 1 (a day's sky is stored as it is). A
/// moonless sky's 7·10⁻⁹ would be stored as black and a moonlit one's
/// 5·10⁻⁷ in three bits. Each image keeps the scale's inverse square root
/// in its alpha, which its readers multiply by twice: a power of two no
/// smaller than 2⁻¹⁴, so a half float holds it exactly (the inverse itself,
/// 2⁻²⁵ for a moonless sky, is under the least a half float holds: stored
/// as 0, which put the sky's light out). From the sky alone, not the
/// exposure: what the sky lights is the same whatever the eye is adapted
/// to.
pub(crate) fn stored_scale(p: &ProceduralSky) -> f32 {
    let fours = ((0.25 / overhead(p)).log2() * 0.5).floor();
    (2.0 * fours.clamp(0.0, 14.0)).exp2()
}

/// The cosine weighted mean of [`clear_sky`] over the hemisphere about unit
/// `n` ([`clear_sky_light`]). About straight down it is what lies under
/// the horizon: the ground the sky draws there, which a surface facing
/// the horizon takes half of its light from (sky_look.wgsl
/// `low_sky_light` takes it out again).
fn clear_sky_mean(p: &ProceduralSky, n: Vec3) -> Vec3 {
    let t = if n.y.abs() > 0.5 { Vec3::X } else { Vec3::Y };
    let b = n.cross(t).normalize();
    let t = b.cross(n);
    let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
    for theta in [15.0f32, 45.0, 75.0] {
        let (st, ct) = theta.to_radians().sin_cos();
        for k in 0..8 {
            let (sp, cp) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let d = (n * ct + (t * cp + b * sp) * st).normalize();
            let w = ct * st;
            sum += clear_sky(p, d) * w;
            weight += w;
        }
    }
    sum / weight
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn ramp(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
