//! A hash the light and fluid scenes share, and the moon over the
//! colonnade.

use glam::Vec3;
use og_render::RenderScene;

/// A small integer hash to [0, 1) (deterministic colours and placements).
pub(crate) fn hash01(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Where [`moon_scene`] puts the moon: up and to the right of the
/// colonnade camera's view.
pub fn moon_direction() -> Vec3 {
    let cam = crate::atmo_scenes::colonnade_camera();
    let forward = (cam.target - cam.position).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    (forward + Vec3::Y * 0.24 + right * 0.18).normalize()
}

/// The colonnade at 23:00 (the day-night look) with a moon of `size`
/// degrees and `phase` in view, lighting the scene from where it hangs.
pub fn moon_scene(phase: f32, size: f32) -> RenderScene {
    let mut scene = crate::atmo_scenes::day_night_scene(23.0, false);
    let moon = moon_direction();
    if let Some(look) = scene.lighting.environment.sky.look.as_mut() {
        look.moon_size = size;
        look.moon_phase = phase;
        look.moon_direction = moon;
    }
    scene.lighting.light.direction_to_light = moon;
    scene
}
