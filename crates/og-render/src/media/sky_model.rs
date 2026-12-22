//! The sky: the one procedural sky every frame without an environment map
//! is drawn under and lit by. Earth's air by default (a physical
//! atmosphere, `sky_physical.rs`), the sun and the moon above it, the stars
//! behind it. What the land and the sky are lit by comes from the same
//! bodies through the same air: the sun's colour and illuminance on the
//! land ([`Sky::sunlight`]) are its light above the air ([`SUN_ILLUMINANCE`]
//! times the key light's multiplier) after crossing the air to the viewer,
//! which is also the light the sky scatters, so the land is never lit by a
//! sun the sky does not show. The moon likewise, by its phase.

use crate::PhysicalAtmosphere;
use glam::Vec3;

pub use crate::sky_physical::SUN_ILLUMINANCE;

/// The sky drawn behind the scene and lighting it. See the module
/// documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// The air the sun and the moon shine through.
    pub air: PhysicalAtmosphere,
    /// The sun disc's angular radius, in degrees (0: no disc). The key
    /// light's angular radius (`DirectionalLight::angular_radius`): the
    /// disc drawn is the source of its shadows' penumbra.
    pub sun_size: f32,
    /// The moon disc's angular radius, in degrees (0: no moon, and no
    /// moonlight).
    pub moon_size: f32,
    /// How much of the moon is lit: 0 new, 0.25 the first quarter (its
    /// right half lit), 0.5 full, 0.75 the last quarter (its left half).
    pub moon_phase: f32,
    /// Towards the moon; zero: opposite the sun.
    pub moon_direction: Vec3,
    /// The stars' brightness: 0 none, 1 the night sky's.
    pub stars: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Sky {
            air: PhysicalAtmosphere::EARTH,
            sun_size: SUN_SIZE,
            moon_size: MOON_SIZE,
            moon_phase: 0.5,
            moon_direction: Vec3::ZERO,
            stars: 1.0,
        }
    }
}

/// The sun's angular radius seen from the Earth, its mean semi-diameter
/// (16′), in degrees.
pub const SUN_SIZE: f32 = 0.2666;
/// The sun's colour above the air: a 5778 K black body's in linear sRGB,
/// what [`PhysicalAtmosphere`] takes the air's colours out of.
pub const SUN_WHITE: Vec3 = Vec3::new(1.078, 0.951, 0.889);
/// The vec4s of the frame uniform's sky block ([`ProceduralSky::gpu`]).
pub(crate) const SKY_VEC4S: usize = 5;
/// The sun disc's radiance per unit of its light above the air at the real
/// sun's size (a bright disc, far under the real sun's 14 700 a unit, that
/// bloom spreads into the glow round it); a wider disc shares that light
/// over its area.
const SUN_DISC: f32 = 360.0;
/// The moon disc's radiance per unit of its light above the air: the sun
/// disc's ([`SUN_DISC`]) at the moon's size, so the moon stands over the
/// moonlit land as the sun over the sunlit (a bright disc the bloom keeps to
/// a glow, not the real disc's 54 000 a unit, which would flood the frame).
const MOON_DISC: f32 = SUN_DISC * (SUN_SIZE / MOON_SIZE) * (SUN_SIZE / MOON_SIZE);

/// The procedural sky a frame draws and is lit by: [`Sky`] under its sun
/// towards `sun_direction` shining `sun_light` above the air (the key
/// light's tint times its multiplier, in [`SUN_WHITE`]: the sky's sun is the
/// key light's sun). A change of it regenerates the image-based light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProceduralSky {
    /// Towards the sun (below the horizon at night).
    pub sun_direction: Vec3,
    /// The sun's light above the air, relative to the real sun's
    /// ([`SUN_WHITE`] at 1).
    pub sun_light: Vec3,
    pub sky: Sky,
}

impl Default for ProceduralSky {
    fn default() -> Self {
        ProceduralSky {
            sun_direction: crate::DirectionalLight::default().direction_to_light,
            sun_light: SUN_WHITE,
            sky: Sky::default(),
        }
    }
}

impl ProceduralSky {
    /// The moon's light above the air (what the air scatters of it), in
    /// the sun's units: the sky's by its phase, as strong as the sun the
    /// key light makes.
    pub fn moon_light(&self) -> Vec3 {
        self.sky.moon_above() * luminance(self.sun_light) / luminance(SUN_WHITE)
    }

    /// The frame uniform's sky block (frame.wgsl `sky_*`, [`SKY_VEC4S`]).
    pub(crate) fn gpu(&self) -> [[f32; 4]; SKY_VEC4S] {
        let sun = self.sun_direction.normalize_or(Vec3::Y);
        let size = self.sky.sun_size.clamp(0.0, 20.0).to_radians();
        let disc = if size > 0.0 {
            SUN_DISC * (SUN_SIZE.to_radians() / size).powi(2)
        } else {
            0.0
        };
        let mut g = [
            sun.extend(1.0).to_array(),
            self.sun_light.max(Vec3::ZERO).extend(size).to_array(),
            [disc, 0.0, 0.0, self.sky.stars.max(0.0)],
            [0.0; 4],
            [0.0; 4],
        ];
        let moon = self.sky.moon_size.clamp(0.0, 20.0);
        if moon > 0.0 {
            let full =
                Vec3::ONE * MOONLIGHT_SHARE * luminance(self.sun_light) / luminance(SUN_WHITE);
            g[2][1] = moon_phase_light(self.sky.moon_phase) / MOON_DISC;
            g[3] = self
                .sky
                .moon_toward(sun)
                .extend(moon.to_radians())
                .to_array();
            g[4] = (full * MOON_DISC)
                .extend(self.sky.moon_phase.rem_euclid(1.0))
                .to_array();
        }
        g
    }
}
/// The moon's mean angular radius seen from the Earth (15.5′), in degrees.
pub const MOON_SIZE: f32 = 0.259;

/// A body's light on the land: towards it, its linear colour (luminance 1)
/// and its illuminance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyLight {
    pub direction: Vec3,
    pub color: Vec3,
    pub intensity: f32,
}

impl Sky {
    /// Towards the moon: `moon_direction`, or opposite `sun`.
    pub fn moon_toward(&self, sun: Vec3) -> Vec3 {
        self.moon_direction.normalize_or(-sun.normalize_or(Vec3::Y))
    }

    /// The share of the sun's light above the air that the moon sends
    /// down by its phase ([`moon_phase_light`]): 0 without a moon.
    pub fn moon_share(&self) -> f32 {
        if self.moon_size <= 0.0 {
            return 0.0;
        }
        MOONLIGHT_SHARE * moon_phase_light(self.moon_phase)
    }

    /// The moon's light above the air, per unit of the sun's (the light
    /// the air scatters of it): its colour times [`Sky::moon_share`].
    pub fn moon_above(&self) -> Vec3 {
        Vec3::splat(self.moon_share())
    }

    /// The sun's light on the land towards unit `toward`, for a sun of
    /// `scale` (the key light's multiplier, 1 the real sun's) shining
    /// [`SUN_WHITE`] tinted by `tint` above the air: its colour after
    /// crossing the air to a viewer `altitude` metres up (reddened and
    /// dimmed low down, gone once the planet hides it) and its
    /// illuminance.
    pub fn sunlight(&self, toward: Vec3, tint: Vec3, scale: f32, altitude: f32) -> BodyLight {
        let toward = toward.normalize_or(Vec3::Y);
        let through =
            self.air.sun_transmittance(altitude, toward.y) * SUN_WHITE * tint.max(Vec3::ZERO);
        let k = luminance(through);
        BodyLight {
            direction: toward,
            color: if k > 1e-6 { through / k } else { Vec3::ONE },
            intensity: SUN_ILLUMINANCE * k * scale.max(0.0),
        }
    }

    /// The moon's light on the land, opposite `sun` unless the sky sets
    /// its own direction, by its phase and through the air as the sun's
    /// is, low and orange as it rises; `scale` as [`Sky::sunlight`]'s.
    pub fn moonlight(&self, sun: Vec3, scale: f32, altitude: f32) -> BodyLight {
        let toward = self.moon_toward(sun);
        let mut light = self.sunlight(toward, Vec3::ONE, scale, altitude);
        light.intensity *= self.moon_share();
        light
    }
}

/// The sky's two bodies as lights on the land at one moment: the sun
/// towards `sun` and the moon, each by its own height through the air
/// ([`Sky::bodies`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyBodies {
    pub sun: BodyLight,
    pub moon: BodyLight,
}

impl Sky {
    /// The sun towards unit `sun` and the moon (opposite it unless the sky
    /// sets its own direction), their light times `scale` (the key light's
    /// multiplier), for a viewer `altitude` metres up. A pure function of
    /// its inputs, so a clock driven by the tick lights the same on every
    /// run.
    pub fn bodies(&self, sun: Vec3, scale: f32, altitude: f32) -> SkyBodies {
        let sun = sun.normalize_or(Vec3::Y);
        SkyBodies {
            sun: self.sunlight(sun, Vec3::ONE, scale, altitude),
            moon: self.moonlight(sun, scale, altitude),
        }
    }
}

impl SkyBodies {
    /// The sun's and the moon's lights as directional lights with `base`'s
    /// shadow settings: the key light's candidates (`crate::key_light`
    /// draws the brighter, handing over between them at dusk and dawn).
    pub fn lights(&self, base: &crate::DirectionalLight) -> [crate::DirectionalLight; 2] {
        [self.sun, self.moon].map(|b| crate::DirectionalLight {
            direction_to_light: b.direction,
            color: b.color,
            intensity: b.intensity,
            ..*base
        })
    }

    /// The light the key light draws of the two alone, with `base`'s shadow
    /// settings.
    pub fn key(&self, base: &crate::DirectionalLight) -> crate::DirectionalLight {
        let lights = self.lights(base);
        crate::key_light(&lights).map_or(lights[0], |k| k.light)
    }
}

fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// The full moon's light over the sun's: some 0.27 lx against the sun's
/// 100 000 lx, the moon's geometric albedo (0.12) over the disc's solid
/// angle (Jensen et al. 2001, §4). Its colour is the sunlight it reflects;
/// a night looks blue through the eye's dark vision, not the moon's.
const MOONLIGHT_SHARE: f32 = 2.7e-6;

/// The moon's light at `phase` (0 new, 0.25 the first quarter, 0.5 full,
/// 0.75 the last quarter) over the full moon's: the light a sphere of
/// Lommel–Seeliger regolith sends back at the phase angle φ, 1 - sin(φ/2)
/// tan(φ/2) ln(cot(φ/4)) (Jensen, Durand, Stark, Premože, Dorsey and
/// Shirley, "A Physically-Based Night Sky Model", SIGGRAPH 2001, §4.1).
/// About 0.38 at a quarter, 0 at new moon.
pub fn moon_phase_light(phase: f32) -> f32 {
    let phi = (std::f32::consts::TAU * (phase.rem_euclid(1.0) - 0.5).abs())
        .min(std::f32::consts::PI - 1e-3);
    if phi < 1e-4 {
        return 1.0;
    }
    let h = 0.5 * phi;
    (1.0 - h.sin() * h.tan() * (1.0 / (0.25 * phi).tan()).ln()).clamp(0.0, 1.0)
}

/// Towards the sun at `hours` (0..24; 6 sunrise, 12 noon, 18 sunset) for a
/// sun that rises at the heading `azimuth` (degrees about +y from +z
/// towards +x, `og_core::facing`'s: 90 rises in +x) and whose path is
/// tilted `tilt` degrees from overhead towards the heading `azimuth` + 90.
/// A pure function of its inputs, so a day-night clock driven by the tick
/// puts the sun in the same place on every run and after a restore.
pub fn sun_at_hour(hours: f32, tilt: f32, azimuth: f32) -> Vec3 {
    let a = (hours.rem_euclid(24.0) - 6.0) / 24.0 * std::f32::consts::TAU;
    let tilt = tilt.to_radians();
    // The path of a sun rising in +x; a heading counts from +z, a quarter
    // turn before it.
    let path = Vec3::new(a.cos(), a.sin() * tilt.cos(), -a.sin() * tilt.sin());
    glam::Quat::from_rotation_y((azimuth - 90.0).to_radians()) * path
}
