//! `assets-gltf-extensions`: glTF extensions carried through the cook.

use super::gltf::{add_model, model};
use crate::registry::GfxScene;
use glam::{Mat4, Vec3};
use og_cook::runtime::ModelParts;
use og_render::{Camera, RenderScene, StandardMaterial, shapes};

/// glTF extensions through the cook (`og_cook::cook_project`, then
/// `Bundle::load_model`), the cooked models of one project drawn as
/// og-runtime draws a model, on a grass-green floor:
/// - back: `KHR_texture_transform` carried into the material, two quads of
///   one atlas, left tiled (3 × 2, turned 0.35 rad, shifted 0.1 along u),
///   right the yellow cell alone. A wrong offset shows another cell on the
///   right, a wrong scale several, a wrong rotation or order tilts the
///   tiles on the left the other way or shears them;
/// - middle: `EXT_mesh_gpu_instancing`, seven boxes growing and turning
///   left to right from one mesh and one material;
/// - front: `KHR_materials_variants`, one model under each variant's
///   materials: left variant 0 (red body, its trim unmapped and so its
///   own grey), right variant 1 (blue body, gold trim).
pub(super) fn extensions(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let ground = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.42, 0.5, 0.38),
        roughness: 1.0,
        ..Default::default()
    });
    let plane = scene.add_mesh(shapes::plane(40.0, 1.0));
    scene.add_instance(plane, ground, Mat4::IDENTITY);
    let draw = |scene: &mut RenderScene, parts: &ModelParts, at: Mat4, variant: Option<usize>| {
        for (k, &(mesh, material, local)) in parts.parts.iter().enumerate() {
            let material = variant.map_or(material, |v| parts.variants[v][k]);
            scene.add_instance(mesh, material, at * local);
        }
    };
    let uv = add_model(&mut scene, &model("uv-transform")?)?;
    draw(
        &mut scene,
        &uv,
        Mat4::from_translation(Vec3::new(0.0, 0.0, -2.2)),
        None,
    );
    let row = add_model(&mut scene, &model("instancing")?)?;
    draw(&mut scene, &row, Mat4::IDENTITY, None);
    // One model, its instances under each variant's materials.
    let sofa = add_model(&mut scene, &model("variants")?)?;
    for (variant, x) in [(0, -1.4), (1, 1.4)] {
        let at = Mat4::from_translation(Vec3::new(x, 0.0, 2.0)) * Mat4::from_rotation_y(0.4);
        draw(&mut scene, &sofa, at, Some(variant));
    }
    let sun = Vec3::new(-0.5, 0.8, 0.6);
    scene.lighting.light.direction_to_light = sun;
    scene.lighting.environment.sky.sun_direction = sun;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 3.0, 7.6),
        target: Vec3::new(0.0, 0.7, -0.2),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
