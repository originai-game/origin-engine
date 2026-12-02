//! The materials' showroom: a sculpture court open to the sky.

use crate::stage::ground::meadow;
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::RenderScene;

/// The showroom the materials scenes stand in: a
/// museum's sculpture court open to the sky, a polished stone floor 24 m
/// by 20 m from z -6, a cream plaster back wall 5 m tall under a stone
/// cornice behind it, four columns before the wall either side of the
/// middle, and the [`meadow`] beyond.
pub fn showroom(scene: &mut RenderScene) {
    meadow(scene, None, 0.0, None);
    let floor = kit::surface_finish(scene, "stone", [0.95, 0.92, 0.86], 0.45);
    let slab = scene.add_mesh(kit::slab(
        Vec2::new(-12.0, -6.0),
        Vec2::new(12.0, 14.0),
        0.01,
        2.0,
    ));
    scene.add_instance(slab, floor, Mat4::IDENTITY);
    let plaster = kit::plaster(scene, [0.78, 0.7, 0.58]);
    let wall = scene.add_mesh(kit::block(
        Vec3::new(-12.0, 0.0, -6.6),
        Vec3::new(12.0, 5.0, -6.0),
        2.0,
    ));
    scene.add_instance(wall, plaster, Mat4::IDENTITY);
    let stone = kit::surface_tinted(scene, "stone", [0.92, 0.88, 0.8]);
    for (min, max) in [
        (Vec3::new(-12.3, 5.0, -6.8), Vec3::new(12.3, 5.4, -5.8)),
        (Vec3::new(-12.3, 0.0, -6.1), Vec3::new(12.3, 0.35, -5.8)),
    ] {
        let block = scene.add_mesh(kit::block(min, max, 1.5));
        scene.add_instance(block, stone, Mat4::IDENTITY);
    }
    let column = kit::prop(scene, "column");
    for x in [-10.5f32, -6.5, 6.5, 10.5] {
        column.place(scene, Vec3::new(x, 0.0, -5.2), 0.0, 4.6);
    }
}
