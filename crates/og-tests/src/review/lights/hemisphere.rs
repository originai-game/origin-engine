//! The hemisphere light under a stone loggia.

use crate::registry::GfxScene;
use crate::shadow_scenes::meadow;
use crate::sky_scenes::physical_light_under;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec3};
use og_render::{Camera, RenderScene, StandardMaterial, shapes};

/// `lights-hemisphere`: a stone loggia on a lawn, its sun put out so the
/// hemisphere light (`lighting.hemisphere`: a cool sky colour above, the
/// warm ground's below, at 2) carries the shot with the sky's own light:
/// every surface takes the sky's colour as it faces up and the ground's
/// as it faces down, so the pale ball under the columns reads cool on top
/// and warm beneath, the loggia's floor cool and its vault's underside
/// warm.
pub(super) fn hemisphere(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    meadow(&mut scene, None);
    physical_light_under(&mut scene, Vec3::new(0.3, 0.6, -0.5));
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.lighting.hemisphere = ([0.55, 0.64, 0.82], [0.95, 0.58, 0.3], 2.0);
    let stone = kit::surface_tinted(&mut scene, "stone", [0.95, 0.9, 0.84]);
    let column = kit::prop(&mut scene, "column");
    for k in 0..6 {
        column.place(
            &mut scene,
            Vec3::new(-10.0 + 4.0 * k as f32, 0.3, -9.0),
            0.3 * k as f32,
            5.2,
        );
    }
    for (min, max) in [
        (Vec3::new(-12.0, 5.5, -16.0), Vec3::new(12.0, 6.3, -8.0)),
        (Vec3::new(-12.0, 0.0, -16.0), Vec3::new(12.0, 0.3, -8.0)),
        (Vec3::new(-12.0, 0.3, -16.0), Vec3::new(12.0, 5.5, -15.4)),
    ] {
        let mesh = scene.add_mesh(kit::block(min, max, 2.4));
        scene.add_instance(mesh, stone, Mat4::IDENTITY);
    }
    kit::prop(&mut scene, "stone_bench").place(&mut scene, Vec3::new(1.4, 0.3, -14.4), 0.0, 0.48);
    // Under the columns, a pale ball on a plinth: its top takes the sky's
    // cool, its underside the warm ground's, the gradient between them the
    // hemisphere light itself.
    let plinth = scene.add_mesh(kit::block(
        Vec3::new(-2.1, 0.3, -12.6),
        Vec3::new(-0.9, 0.95, -11.4),
        1.0,
    ));
    scene.add_instance(plinth, stone, Mat4::IDENTITY);
    let ball = scene.add_mesh(shapes::sphere(48, 32));
    let pale = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.6),
        roughness: 0.45,
        ..Default::default()
    });
    scene.add_instance(
        ball,
        pale,
        Mat4::from_scale_rotation_translation(
            Vec3::splat(1.1),
            Quat::IDENTITY,
            Vec3::new(-1.5, 1.5, -12.0),
        ),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(-4.8, 1.2, -9.4),
        target: Vec3::new(-1.4, 1.4, -12.1),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
