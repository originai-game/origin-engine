//! The materials' showroom (a sculpture court open to the sky) and the
//! procedural masks the material scenes paint with.

use glam::{Mat4, Vec2, Vec3};
use og_render::{ColorSpace, Mips, RenderScene, TextureData};

/// A procedural texture of `size`² from a function of uv (0..1, v down)
/// to RGBA in 0..1.
pub(crate) fn texture(
    size: u32,
    color_space: ColorSpace,
    f: impl Fn(f32, f32) -> [f32; 4],
) -> TextureData {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let c = f(
                (x as f32 + 0.5) / size as f32,
                (y as f32 + 0.5) / size as f32,
            );
            rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    TextureData {
        width: size,
        height: size,
        rgba,
        color_space,
        mips: Mips::Generate,
    }
}

/// `n` stripes along u (across v with `across`): white on, black off (a
/// mask in every channel).
pub fn stripes(size: u32, n: f32, across: bool) -> TextureData {
    texture(size, ColorSpace::Linear, |u, v| {
        let t = if across { v } else { u };
        let on = if (t * n).fract() < 0.5 { 1.0 } else { 0.0 };
        [on, on, on, 1.0]
    })
}

/// A ramp down the image (v) in every channel: 0 at the top, 1 at the bottom.
pub fn ramp(size: u32) -> TextureData {
    texture(size, ColorSpace::Linear, |_, v| [v, v, v, v])
}

/// The showroom the materials scenes stand in, turned `yaw` about +y: a
/// museum's sculpture court open to the sky, a polished stone floor 24 m
/// by 20 m from z -6, a cream plaster back wall 5 m tall under a stone
/// cornice behind it, four columns before the wall either side of the
/// middle, and the lawn and hills beyond.
pub(crate) fn showroom(scene: &mut RenderScene, yaw: f32) {
    use crate::stage::kit;
    let turn = Mat4::from_rotation_y(yaw);
    let grass = kit::surface_tinted(scene, "grass", [0.82, 0.95, 0.66]);
    let lawn = scene.add_mesh(kit::slab(
        Vec2::splat(-260.0),
        Vec2::splat(260.0),
        -0.02,
        7.0,
    ));
    scene.add_instance(lawn, grass, Mat4::IDENTITY);
    kit::hills(scene, None);
    let floor = kit::surface_finish(scene, "stone", [0.95, 0.92, 0.86], 0.45);
    let slab = scene.add_mesh(kit::slab(
        Vec2::new(-12.0, -6.0),
        Vec2::new(12.0, 14.0),
        0.0,
        2.0,
    ));
    scene.add_instance(slab, floor, turn);
    let plaster = kit::plaster(scene, [0.78, 0.7, 0.58]);
    let wall = scene.add_mesh(kit::block(
        Vec3::new(-12.0, 0.0, -6.6),
        Vec3::new(12.0, 5.0, -6.0),
        2.0,
    ));
    scene.add_instance(wall, plaster, turn);
    let stone = kit::surface_tinted(scene, "stone", [0.92, 0.88, 0.8]);
    for (min, max) in [
        (Vec3::new(-12.3, 5.0, -6.8), Vec3::new(12.3, 5.4, -5.8)),
        (Vec3::new(-12.3, 0.0, -6.1), Vec3::new(12.3, 0.35, -5.8)),
    ] {
        let block = scene.add_mesh(kit::block(min, max, 1.5));
        scene.add_instance(block, stone, turn);
    }
    let column = kit::prop(scene, "column");
    for x in [-10.5f32, -6.5, 6.5, 10.5] {
        column.place(
            scene,
            turn.transform_point3(Vec3::new(x, 0.0, -5.2)),
            yaw,
            4.6,
        );
    }
}
