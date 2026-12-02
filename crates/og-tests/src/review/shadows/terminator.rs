//! Normal maps at the sun's terminator: what a bumped face turned away
//! from the sun keeps dark.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use glam::{Mat4, Vec3};
use og_render::{Camera, RenderScene};

/// `shadows-terminator`: a normal-mapped stone wall and a stone block on
/// cobbles under a low evening sun from the west, 8° off the wall's plane
/// so it grazes the wall's face, and just behind the block's face towards
/// the camera (that face turned a few degrees from it). The grazed wall's
/// stones stand out in light and shade with no stripes; on the block's
/// face, which the sun does not reach, no bump lights up (the shadow
/// terminator term, lighting.wgsl `shadow_terminator`), and the block's
/// shadow runs long across the cobbles.
pub(super) fn terminator(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    kit::ground(&mut scene, "cobbles", 60.0, 2.0);
    physical_light_under(&mut scene, Vec3::new(-1.0, 0.18, -0.05));
    let stone = kit::surface(&mut scene, "stone");
    let wall = scene.add_mesh(kit::block(
        Vec3::new(-6.0, 0.0, -4.0),
        Vec3::new(6.0, 3.5, -3.6),
        2.0,
    ));
    scene.add_instance(wall, stone, Mat4::IDENTITY);
    let block = scene.add_mesh(kit::block(
        Vec3::new(-1.2, 0.0, -1.0),
        Vec3::new(1.2, 1.4, 0.2),
        1.0,
    ));
    scene.add_instance(
        block,
        stone,
        Mat4::from_rotation_y(-0.12) * Mat4::from_translation(Vec3::new(1.5, 0.0, 0.0)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(4.5, 1.6, 5.5),
        target: Vec3::new(0.5, 1.2, -2.5),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
