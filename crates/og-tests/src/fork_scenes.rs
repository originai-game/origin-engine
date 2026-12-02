//! A plain sunlit sky and an untextured ground (`review::water`'s fields
//! stand on them).

use glam::{Mat4, Vec3};
use og_render::{
    Background, DirectionalLight, Environment, ProceduralSky, RenderScene, StandardMaterial, shapes,
};

/// A sunlit sky that also lights the scene.
pub(crate) fn sky(scene: &mut RenderScene, sun: Vec3, intensity: f32) {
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

/// A flat, untextured ground plane of `size` metres at height 0.
pub(crate) fn plain_ground(scene: &mut RenderScene, size: f32, color: Vec3) {
    let plane = scene.add_mesh(shapes::plane(size, 1.0));
    let m = scene.add_standard_material(StandardMaterial {
        color,
        roughness: 0.9,
        ..Default::default()
    });
    scene.add_instance(plane, m, Mat4::IDENTITY);
}
