//! The eye under a body of water: which body it is under, whether the
//! camera's near plane crosses a surface (the waterline pass then fogs
//! what lies under it pixel by pixel), and what the frame's fog holds
//! under it ([`Underwater`]): the body's medium, per colour, and how
//! daylight falls off in it (media.wgsl `underwater_*`).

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

/// The view under a body ([`Underwater::fog`], media.wgsl
/// `underwater_*`): the frame's fog becomes its water, lit by the daylight
/// that enters through its surface (the sun's and the sky's, as the shader
/// has them), which falls off with depth by the diffuse attenuation,
/// [`DIFFUSE_SHARE`] of the extinction, colour by colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Underwater {
    /// The surface's height in the frame.
    pub surface: f32,
    /// What the water scatters per metre (1/m, rgb).
    pub scattering: Vec3,
    /// What it takes out per metre, absorbed or scattered (1/m, rgb).
    pub extinction: Vec3,
    /// Its extinction as the eye sees it (`WaterOptics::seen_extinction`).
    pub seen: f32,
    /// The share of the sun's light in the water that the water volume
    /// draws as shafts (volumetric.rs `Medium::Water`): 0 without the
    /// volume, when the fog keeps all of it.
    pub shafts: f32,
}

impl Underwater {
    /// Makes `air`'s fog this water (media.wgsl `underwater_*`):
    /// fog_color its scattering per metre (w 2), fog_distance x its
    /// extinction as the eye sees it (what reads one rate: the volume,
    /// [`AtmosphereGpu::fog_clear`]), fog_height x the surface's height
    /// and y the daylight's diffuse attenuation over the extinction,
    /// fog_sun its extinction per metre (rgb) and the share of the sun's
    /// light the volume draws as shafts (w).
    ///
    /// [`AtmosphereGpu::fog_clear`]: crate::media::atmosphere::AtmosphereGpu::fog_clear
    pub(crate) fn fog(&self, air: &mut crate::media::atmosphere::AtmosphereGpu) {
        air.fog_color = self.scattering.extend(2.0).to_array();
        air.fog_distance = [self.seen, 0.0, 0.0, 1.0];
        air.fog_height = [self.surface, DIFFUSE_SHARE, 0.0, 0.0];
        air.fog_sun = self.extinction.extend(self.shafts).to_array();
    }

    /// The view under `body`, its sun's share drawn as shafts: the same
    /// light the waves focus into the caustics, so it takes the caustics'
    /// strength, up to [`SUN_SHARE`].
    pub(crate) fn of(body: &WaterBody) -> Underwater {
        let (_, at, _, _) = surface(body);
        Underwater {
            surface: at.y,
            scattering: body.optics.scattering.max(Vec3::ZERO),
            extinction: body.optics.extinction().max(Vec3::splat(1e-4)),
            seen: body.optics.seen_extinction().max(1e-4),
            shafts: SUN_SHARE * body.caustics.clamp(0.0, 1.0),
        }
    }
}

/// The diffuse attenuation of daylight in water over its beam attenuation:
/// natural water's is its absorption and backscatter, between a third and
/// a half of its beam attenuation (Mobley, Light and Water, 1994, ch. 3
/// and 5). Also how fast the caustics fade with depth.
pub(crate) const DIFFUSE_SHARE: f32 = 0.45;

/// The most of the sun's light in the water that is still in its beam:
/// the rest the water has scattered about, which is even. (Scattering
/// spreads the beam with depth.)
const SUN_SHARE: f32 = 0.6;
