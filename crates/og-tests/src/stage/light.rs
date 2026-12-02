//! The scenes' lighting, every preset the day-night look (`og_render::
//! day_night`) under Earth's physical sky: a scene lit at an hour
//! ([`physical_light`]) or under a sun it aims ([`physical_light_under`]),
//! the island's afternoon ([`afternoon`]), a fair day under drifting
//! cumulus ([`fair_sky`]), a moonlit night ([`night`]); and an interior
//! with no sky at all ([`dark`]).

use glam::Vec3;
use og_render::{
    Background, DayNightLook, DirectionalLight, Environment, PhysicalAtmosphere, ProceduralSky,
    RenderScene, day_night,
};

/// `scene` lit by `look`: its key light, its sky drawn and lighting the
/// land at its ambient, the eye's adaptation. Returns the look.
pub fn physical_look(scene: &mut RenderScene, look: DayNightLook) -> DayNightLook {
    scene.lighting.light = look.key();
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
            look: Some(look.sky),
        },
        intensity: look.ambient,
        background: Background::Procedural {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
        },
        ..Environment::default()
    };
    scene.atmosphere.adaptation = look.adaptation;
    look
}

/// `scene` lit at `hours` under the physical sky of `air` (the sun's path
/// tilted 25°, rising at 70°). Returns the look.
pub fn physical_light(
    scene: &mut RenderScene,
    hours: f32,
    air: PhysicalAtmosphere,
) -> DayNightLook {
    physical_look(scene, day_night(hours, 25.0, 70.0).with_atmosphere(&air))
}

/// `scene` lit with the sun at `sun` (towards it) over Earth's air: for a
/// shot that aims its sun.
pub fn physical_light_under(scene: &mut RenderScene, sun: Vec3) -> DayNightLook {
    let look =
        og_render::day_night_under(sun.normalize()).with_atmosphere(&PhysicalAtmosphere::EARTH);
    physical_look(scene, look)
}

/// The island's afternoon sun: 27° up in the south-east.
const AFTERNOON_SUN: Vec3 = Vec3::new(0.62, 0.45, 0.4);

/// The island's afternoon: the sun 27° up, its shadows reaching 400 m
/// (the island is seen across hundreds of metres).
pub fn afternoon(scene: &mut RenderScene) {
    physical_light_under(scene, AFTERNOON_SUN);
    scene.lighting.light.max_shadow_distance = 400.0;
}

/// A fair day at `hours` (6 at the horizon, 12 noon) over the scene: the
/// sun raised to that hour's height on the bearing the scene's light
/// already faces, lighting it under the physical sky (the light's shadow
/// settings kept), and fair-weather cumulus with their shadows on the land,
/// drifted some minutes on the wind. The sky is drawn per pixel, which the
/// clouds need.
pub fn fair_sky(scene: &mut RenderScene, hours: f32) {
    let before = scene.lighting.light;
    let height = ((hours - 6.0) / 24.0 * std::f32::consts::TAU).sin();
    let toward = before.direction_to_light;
    let bearing = Vec3::new(toward.x, 0.0, toward.z).normalize_or(Vec3::NEG_Z);
    let sun = bearing * (1.0 - height * height).max(0.0).sqrt() + Vec3::Y * height;
    physical_light_under(scene, sun);
    scene.lighting.light = DirectionalLight {
        max_shadow_distance: before.max_shadow_distance,
        cast_shadows: before.cast_shadows,
        ..scene.lighting.light
    };
    let clouds = og_render::Clouds {
        low: og_render::CloudLayer {
            coverage: 0.4,
            ..og_render::CloudLayer::default()
        },
        high: og_render::CirrusLayer {
            coverage: 0.15,
            ..og_render::CirrusLayer::default()
        },
        scale: 6000.0,
        detail: 0.55,
        ..og_render::Clouds::default()
    };
    clouds.light_scene(scene);
    scene.atmosphere.clouds = Some(clouds);
    // Their shapes some minutes into the wind's drift.
    scene.frame.tick = 9000;
}

/// Night over `scene`: a moonlit sky well after sunset, faint enough that
/// the local lights carry the shot.
pub fn night(scene: &mut RenderScene) {
    physical_light_under(scene, Vec3::new(-0.4, -0.25, -0.88));
}

/// An interior no daylight reaches: no sun, a near-black background, the
/// sky's light at `ambient` (what fills the room besides its own lights).
pub fn dark(scene: &mut RenderScene, ambient: f32) {
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.lighting.environment = Environment {
        intensity: ambient,
        background: Background::Color(Vec3::new(0.004, 0.006, 0.015)),
        ..Default::default()
    };
}

/// A sunlit sky toward `sun` at `intensity`, its procedural sky lighting
/// the scene at 1 (no day-night look: `water-planar-two`'s flat light).
pub fn sky(scene: &mut RenderScene, sun: Vec3, intensity: f32) {
    scene.lighting.light = DirectionalLight {
        direction_to_light: sun,
        intensity,
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: sun,
            ..Default::default()
        },
        intensity: 1.0,
        background: Background::Sky,
        ..Environment::default()
    };
}
