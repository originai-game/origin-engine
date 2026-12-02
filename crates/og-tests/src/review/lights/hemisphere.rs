//! A two-coloured sky under a stone loggia.

use crate::registry::GfxScene;
use crate::shadow_scenes::meadow;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Background, Camera, ProceduralSky, RenderScene, SkyLook, StandardMaterial, shapes,
};

/// `lights-hemisphere`: a stone loggia on a lawn, its sun put out so a
/// gradient sky (a cool zenith over a warm ground, three.js's
/// HemisphereLight as the sky it describes) carries the shot with its own
/// light: every surface takes the sky's colour as it faces up and the
/// ground's as it faces down, so the pale ball under the columns reads
/// cool on top and warm beneath, the loggia's floor cool and its vault's
/// underside warm, where the loggia does not hide that sky.
pub(super) fn hemisphere(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    meadow(&mut scene, None);
    let sun = Vec3::new(0.3, 0.6, -0.5).normalize();
    scene.lighting.environment.sky = ProceduralSky {
        sun_direction: sun,
        sun_color: Vec3::ONE,
        look: Some(SkyLook {
            zenith: Vec3::new(0.55, 0.64, 0.82),
            horizon: Vec3::new(0.75, 0.61, 0.56),
            ground: Vec3::new(0.95, 0.58, 0.3),
            sun_size: 0.0,
            glow: 0.0,
            brightness: 2.0 / std::f32::consts::PI,
            ..SkyLook::DEFAULT
        }),
    };
    scene.lighting.environment.background = Background::Procedural {
        sun_direction: sun,
        sun_color: Vec3::ONE,
    };
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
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
