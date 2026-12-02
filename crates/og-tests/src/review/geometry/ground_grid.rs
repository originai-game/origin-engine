//! `geometry-ground-grid`: a 1,600 m plane with its UVs repeated.

use crate::registry::GfxScene;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, ColorSpace, Material, Mips, RenderScene, TextureData, shapes};

/// One tile of the grid: a dark slate fill with a pale line along its
/// edges (two texels each side, so tiled copies meet in a four-texel line).
fn grid_tile(size: u32) -> TextureData {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let edge = |c: u32| c < 2 || c >= size - 2;
            let px = if edge(x) || edge(y) {
                [150, 200, 210, 255]
            } else {
                [38, 44, 52, 255]
            };
            rgba.extend_from_slice(&px);
        }
    }
    TextureData {
        width: size,
        height: size,
        rgba,
        color_space: ColorSpace::Srgb,
        mips: Mips::Generate,
    }
}

/// A large ground's repeated texture from near to the horizon: a 1,600 m
/// ground built as og.render.planeGeometry builds it (the xy plane turned
/// -π/2 about x), its UVs repeated 160 times (`uvRepeat`, `shapes::
/// repeat_uv`), so the grid tile lies every 10 m; seen from 6 m up, the
/// grid must stay a grid into the distance (mips and anisotropy), never
/// one stretched tile. Red posts stand on the grid lines every 10 m down
/// the middle, so each cell's length reads against them.
pub(super) fn ground_grid(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let tile = scene.add_texture(grid_tile(128));
    let ground = scene.add_material(Material {
        base_color_texture: Some(tile),
        roughness: 0.9,
        ..Default::default()
    });
    let mut plane = shapes::plane_xy(1600.0, 1600.0);
    shapes::repeat_uv(&mut plane, Vec2::splat(160.0));
    let plane = scene.add_mesh(plane);
    scene.add_instance(
        plane,
        ground,
        Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    );
    let post = scene.add_mesh(shapes::cuboid(Vec3::new(0.4, 2.0, 0.4)));
    let red = scene.add_material(Material {
        base_color: [0.8, 0.15, 0.1, 1.0],
        roughness: 0.6,
        ..Default::default()
    });
    for k in 1..=8 {
        scene.add_instance(
            post,
            red,
            Mat4::from_translation(Vec3::new(0.0, 1.0, -10.0 * k as f32)),
        );
    }
    scene.frame.camera = Camera {
        position: Vec3::new(4.0, 6.0, 4.0),
        target: Vec3::new(0.0, 0.0, -35.0),
        far: 2000.0,
        ..Default::default()
    };
    let sun = Vec3::new(0.5, 0.7, 0.3);
    scene.lighting.light.direction_to_light = sun;
    scene.lighting.environment.sky.sun_direction = sun;
    g.scene = scene;
    Ok(())
}
