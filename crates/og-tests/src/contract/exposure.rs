//! The dim scene `tests/exposure.rs` meters: a dusk lit at any brightness,
//! so metered exposure has a known change to follow.

use crate::stage::ground::ground;
use glam::{Mat4, Vec3};
use og_render::{
    Background, Camera, DirectionalLight, Environment, Material, ProceduralSky, RenderScene, shapes,
};

/// A dusk scene of warm spheres and cool blocks on a checker, lit by
/// [`dim_light`] at 1.
pub fn dim_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    ground(&mut scene, 40.0, 1.0, 0.8);
    let sphere = scene.add_mesh(shapes::sphere(32, 24));
    let block = scene.add_mesh(shapes::cuboid(Vec3::new(1.5, 2.5, 1.5)));
    let warm = scene.add_material(Material {
        base_color: [0.9, 0.5, 0.25, 1.0],
        roughness: 0.4,
        ..Default::default()
    });
    let cool = scene.add_material(Material {
        base_color: [0.3, 0.5, 0.8, 1.0],
        roughness: 0.7,
        ..Default::default()
    });
    for i in 0..5 {
        let x = -6.0 + i as f32 * 3.0;
        scene.add_instance(sphere, warm, Mat4::from_translation(Vec3::new(x, 0.5, 0.0)));
        scene.add_instance(
            block,
            cool,
            Mat4::from_translation(Vec3::new(x + 1.5, 1.25, -4.0)),
        );
    }
    let sun = Vec3::new(-0.6, 0.25, 0.4);
    scene.lighting.light = DirectionalLight {
        direction_to_light: sun,
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: sun,
            sun_color: Vec3::new(1.0, 0.7, 0.45),
            look: None,
        },
        ..Environment::default()
    };
    dim_light(&mut scene, 1.0);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 3.0, 10.0),
        target: Vec3::new(0.0, 1.0, -1.0),
        ..Default::default()
    };
    scene
}

/// [`dim_scene`]'s light, sky and background at `brightness` times a dusk:
/// the exposure test's whole change between its frames.
pub fn dim_light(scene: &mut RenderScene, brightness: f32) {
    scene.lighting.light.intensity = 0.15 * brightness;
    scene.lighting.environment.intensity = 0.03 * brightness;
    scene.lighting.environment.background =
        Background::Color(Vec3::new(0.01, 0.012, 0.02) * brightness);
}
