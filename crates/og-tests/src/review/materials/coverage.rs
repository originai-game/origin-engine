//! Alpha to coverage under 4x MSAA.

use crate::registry::GfxScene;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Antialias, Background, Camera, ColorSpace, RenderScene, StandardMaterial, shapes};

/// Alpha to coverage (`StandardMaterial::alphaToCoverage`) under 4x MSAA
/// (`Antialias::Msaa4`, the one scene drawn so; the compatibility tier
/// falls back to FXAA): a green card 4 m square straight ahead on black,
/// unlit, its alpha a radial ramp (1 at the centre to 0 at the edge) cut
/// at 0.5, the cut's edge dithered over the samples instead of stepped.
/// The coverage as authored, in the flat look on black.
pub(super) fn materials_alpha_to_coverage(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    scene.lighting.light.intensity = 0.0;
    let ramp = scene.add_texture(crate::stage::textures::texture(
        256,
        ColorSpace::Srgb,
        |u, v| {
            let r = (Vec2::new(u, v) - 0.5).length() * 2.0;
            [
                255,
                255,
                255,
                ((1.0 - r).clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        },
    ));
    let card = scene.add_mesh(shapes::plane_xy(4.0, 4.0));
    let m = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.0, 1.0, 0.0),
        map: ramp.slot(),
        alphaTest: 0.5,
        alphaToCoverage: 1,
        unlit: 1,
        ..Default::default()
    });
    scene.add_instance(card, m, Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 5.0),
        target: Vec3::ZERO,
        ..Default::default()
    };
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    g.scene = scene;
    g.desc.antialias = Antialias::Msaa4;
    Ok(())
}
