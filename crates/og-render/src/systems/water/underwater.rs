//! The eye under a body of water: which body it is under, whether the
//! camera's near plane crosses a surface (the waterline pass then fogs
//! what lies under it pixel by pixel), and the frame's fog and light
//! under it, both from the body's medium (`WaterOptics::underwater_fog`).

use super::body::WaterBody;
use super::extent::{surface, surface_height};
use glam::{Vec2, Vec3};

/// The body the camera's near plane crosses, if any, among those with an
/// underwater view: the eye within the near plane's reach of the surface
/// over it (its half diagonal, at most about twice `near` for a field of
/// view up to 90° at 16:9), inside the body's shape. The frame then draws
/// with the air's fog, and the waterline pass fogs what lies under the
/// surface pixel by pixel, the line between them its meniscus.
pub(crate) fn waterline(
    bodies: &[WaterBody],
    camera: &crate::Camera,
    seconds: f64,
    origin: Vec3,
) -> Option<usize> {
    let eye = camera.position;
    let at = Vec2::new(eye.x, eye.z);
    let reach = 2.1 * camera.near.max(1e-3);
    bodies.iter().position(|b| {
        b.underwater
            && surface_height(b, at, seconds, origin).is_some_and(|h| (eye.y - h).abs() < reach)
    })
}

/// The body the eye at `eye` is under (inside its shape, under its waves),
/// if any, among those with an underwater view. `seconds` and the frame's
/// `origin` place a sea's waves.
pub(crate) fn underwater(
    bodies: &[WaterBody],
    eye: Vec3,
    seconds: f64,
    origin: Vec3,
) -> Option<usize> {
    let at = Vec2::new(eye.x, eye.z);
    bodies.iter().position(|b| {
        b.underwater && surface_height(b, at, seconds, origin).is_some_and(|h| eye.y < h)
    })
}

/// The fog under `body` (its medium's: `WaterOptics::underwater_fog`): its
/// colour, the single scattering albedo lit by the key light's irradiance
/// on a level surface over π (the light a metre of it scatters back,
/// whatever direction), and its density, the mean extinction per metre.
pub(crate) fn fog_colour(body: &WaterBody, light: &crate::DirectionalLight) -> (Vec3, f32) {
    let (albedo, density) = body.optics.underwater_fog();
    let up = light.direction_to_light.normalize_or_zero().y.max(0.0);
    let irradiance = light.color * (light.intensity.max(0.0) * up / std::f32::consts::PI);
    (albedo * irradiance, density)
}

/// The fog of the view under `body` lit by `light` ([`fog_colour`]), the
/// sky left clear (Snell's window shows it). Its light falls off with depth
/// and comes down in shafts (media.wgsl `underwater_light`), which
/// [`underwater_light`] sets.
pub(crate) fn underwater_fog(body: &WaterBody, light: &crate::DirectionalLight) -> crate::Fog {
    let (color, density) = fog_colour(body, light);
    crate::Fog {
        color,
        density,
        start: 0.0,
        end: 0.0,
        max_opacity: 1.0,
        height_density: 0.0,
        sky: 0.0,
        sun_color: color,
        sun_power: 8.0,
        ..Default::default()
    }
}

/// How the light falls off under `body`: its surface's height in the
/// frame, the daylight's attenuation per metre of depth and the sun's own
/// share of the water's light.
///
/// The attenuation is 0.45 of the fog's density: the diffuse attenuation
/// of natural water is its absorption and backscatter, between a third
/// and a half of its beam attenuation (Mobley, Light and Water, 1994,
/// ch. 3 and 5). The sun's share is the light the water volume draws as
/// shafts (volumetric.rs `Medium::Water`): the same light the waves focus
/// into the caustics, so it takes the caustics' strength, up to
/// [`SUN_SHARE`].
pub(crate) fn underwater_light(body: &WaterBody) -> [f32; 3] {
    let (_, at, _, _) = surface(body);
    [
        at.y,
        DIFFUSE_SHARE * body.optics.underwater_fog().1,
        SUN_SHARE * body.caustics.clamp(0.0, 1.0),
    ]
}

/// The diffuse attenuation of daylight in water over its beam attenuation
/// ([`underwater_light`]): also how fast the caustics fade with depth.
pub(crate) const DIFFUSE_SHARE: f32 = 0.45;

/// The most of the water's own light that is the sun's, still in its
/// beam: the rest is the sky's and what the water has scattered about,
/// which is even. (Under a clear sky the sun is some four fifths of the
/// light entering the water; scattering spreads it with depth.)
const SUN_SHARE: f32 = 0.6;
