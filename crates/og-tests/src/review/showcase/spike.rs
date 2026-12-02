//! The engine spike's reference scene: glTF models in rows on a checker
//! ground, under a plain (non-physical) sky.

use crate::registry::GfxScene;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Background, Camera, DirectionalLight, Environment, Material, MaterialHandle, MeshHandle,
    ProceduralSky, Projection, RenderScene, ShadowBounds, shapes,
};

/// `gltf-reference`: the engine spike's reference scene: two glTF models
/// (trickster.glb, a skinned figure; dropship.glb), 25 of each in turned
/// rows on a checker ground, drawn with the plain procedural sky (no
/// look), mipmapped textures and the sun's cascades reaching the rows'
/// far side; the camera orbiting their bounds as the spike's did at its
/// last timed frame.
pub(super) fn gltf_reference(g: &mut GfxScene) -> Result<(), String> {
    let models = [
        crate::scenes::load("trickster.glb")?,
        crate::scenes::load("dropship.glb")?,
    ];
    let mut scene = RenderScene::new();
    let parts: Vec<Parts> = models
        .iter()
        .map(|model| (model.add_to(&mut scene).parts, model.min, model.max))
        .collect();
    layout(&mut scene, &parts, 25, 3.0);
    g.scene = scene;
    Ok(())
}

/// The spike's time for its last timed frame (frame 59 of 60).
const SPIKE_TIME: f32 = 59.0 / 60.0;
const SUN: Vec3 = Vec3::new(0.45, 0.8, 0.35);
const SUN_COLOR: Vec3 = Vec3::new(1.0, 0.95, 0.85);

/// A model's parts (mesh, material) and its bounds.
pub(crate) type Parts = (Vec<(MeshHandle, MaterialHandle)>, Vec3, Vec3);

/// The spike's `reference_scene`: `count` instances of each model on a
/// grid `spacing` metres apart, each scaled to 2 m and turned, a checker
/// ground under them, the camera orbiting their bounds at `SPIKE_TIME`,
/// the sun's cascades reaching the bounds' far side (`ShadowBounds::Auto`)
/// and the plain sky. The arithmetic follows the spike's exactly.
pub(crate) fn layout(scene: &mut RenderScene, models: &[Parts], count: u32, spacing: f32) {
    let n = models.len().max(1) as f32;
    let side_count = (count as f32).sqrt().ceil();
    let ground_size = (side_count * spacing + 6.0).max(12.0);
    let mut min = Vec3::new(-ground_size / 2.0, 0.0, -ground_size / 2.0);
    let mut max = Vec3::new(ground_size / 2.0, 0.0, ground_size / 2.0);
    for (k, (parts, model_min, model_max)) in models.iter().enumerate() {
        let extent = *model_max - *model_min;
        let scale = 2.0 / extent.max_element().max(1e-3);
        let offset = Vec3::new(0.0, 0.0, (k as f32 - (n - 1.0) / 2.0) * spacing * 0.5);
        let side = side_count as u32;
        let corners = [*model_min, *model_max];
        for i in 0..count {
            let x = (i % side) as f32 - (side as f32 - 1.0) / 2.0;
            let z = (i / side) as f32 - (side as f32 - 1.0) / 2.0;
            let rot = Quat::from_rotation_y((i as f32 * 0.7).sin() * 1.2);
            let grid =
                Mat4::from_translation(Vec3::new(x * spacing, -model_min.y * scale, z * spacing))
                    * Mat4::from_quat(rot)
                    * Mat4::from_scale(Vec3::splat(scale));
            let m = Mat4::from_translation(offset) * grid;
            for &(mesh, material) in parts {
                scene.add_instance(mesh, material, m);
            }
            for c in 0..8 {
                let corner = Vec3::new(
                    corners[c & 1].x,
                    corners[(c >> 1) & 1].y,
                    corners[(c >> 2) & 1].z,
                );
                let w = m.transform_point3(corner);
                min = min.min(w);
                max = max.max(w);
            }
        }
    }
    let checker = scene.add_texture(shapes::checker(512, 16));
    let ground_material = scene.add_material(Material {
        base_color: [1.0; 4],
        base_color_texture: Some(checker),
        metallic: 0.0,
        roughness: 0.85,
        ..Default::default()
    });
    let ground = scene.add_mesh(shapes::plane(ground_size, ground_size / 2.0));
    scene.add_instance(ground, ground_material, Mat4::IDENTITY);

    let center = (min + max) / 2.0;
    let radius = (max - min).length() / 2.0;
    let angle = 0.6 + SPIKE_TIME * 0.25;
    let dist = radius * 1.05;
    scene.frame.camera = Camera {
        position: center + Vec3::new(angle.cos() * dist, radius * 0.5, angle.sin() * dist),
        target: center,
        up: Vec3::Y,
        projection: Projection::Perspective {
            fov_y_degrees: 50.0,
        },
        near: 0.1,
        far: radius * 8.0,
        ..Default::default()
    };
    scene.lighting.light = DirectionalLight {
        direction_to_light: SUN,
        color: SUN_COLOR,
        intensity: 4.0,
        cast_shadows: true,
        shadow_bounds: ShadowBounds::Auto,
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: SUN,
            sun_color: SUN_COLOR,
            look: None,
        },
        intensity: 0.55,
        background: Background::Sky,
        ..Environment::default()
    };
}
