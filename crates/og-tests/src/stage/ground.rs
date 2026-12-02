//! What the scenes stand on: a checker ([`ground`]), packed dirt and
//! patchy grass ([`terrain`]), a plain untextured plane ([`plain_ground`]),
//! and grass running out to hills round the scene's own ground
//! ([`meadow`]).

use crate::stage::kit;
use crate::stage::textures::{smooth, texture, tiling_fbm};
use glam::{Mat4, Vec2, Vec3};
use og_render::{ColorSpace, Material, RenderScene, StandardMaterial, shapes};

/// A checker ground `size` metres square at y = 0, its cells `cell_m`
/// metres, of `roughness`: what a measurement reads distances and edges
/// against.
pub fn ground(scene: &mut RenderScene, size: f32, cell_m: f32, roughness: f32) {
    let checker = scene.add_texture(shapes::checker(512, 16));
    let material = scene.add_material(Material {
        base_color_texture: Some(checker),
        roughness,
        ..Default::default()
    });
    let mesh = scene.add_mesh(shapes::plane(size, size / (16.0 * cell_m)));
    scene.add_instance(mesh, material, Mat4::IDENTITY);
}

/// A ground of packed dirt and patchy grass `size` metres square (its
/// texture repeating every 4 m), for the effect scenes' camps.
pub fn terrain(scene: &mut RenderScene, size: f32) {
    let tex = scene.add_texture(texture(512, ColorSpace::Srgb, |u, v| {
        let grass = smooth(0.45, 0.62, tiling_fbm(u, v, 4, 3));
        let detail = tiling_fbm(u, v, 24, 9);
        let pebbles = smooth(0.7, 0.76, tiling_fbm(u, v, 48, 13));
        let dirt = [96.0, 76.0, 56.0];
        let green = [62.0, 84.0, 40.0];
        let mut c = [0.0f32; 3];
        for i in 0..3 {
            c[i] = (dirt[i] + (green[i] - dirt[i]) * grass) * (0.7 + 0.6 * detail);
            c[i] = c[i] * (1.0 - pebbles * 0.35) + 130.0 * pebbles * 0.35;
        }
        [c[0] as u8, c[1] as u8, c[2] as u8, 255]
    }));
    let material = scene.add_material(Material {
        base_color_texture: Some(tex),
        roughness: 0.92,
        ..Default::default()
    });
    let mesh = scene.add_mesh(shapes::plane(size, size / 4.0));
    scene.add_instance(mesh, material, Mat4::IDENTITY);
}

/// A flat, untextured ground plane of `size` metres at height 0.
pub fn plain_ground(scene: &mut RenderScene, size: f32, color: Vec3) {
    let plane = scene.add_mesh(shapes::plane(size, 1.0));
    let m = scene.add_standard_material(StandardMaterial {
        color,
        roughness: 0.9,
        ..Default::default()
    });
    scene.add_instance(plane, m, Mat4::IDENTITY);
}

/// The kit's grass 520 m across at height `y`, round the scene's own
/// ground where that covers `around` (its xz corners; the grass leaves it
/// open), under hills all round, low towards `open` (a bearing in xz, for a
/// low sun to stand on the horizon).
pub fn meadow(scene: &mut RenderScene, around: Option<[Vec2; 2]>, y: f32, open: Option<Vec2>) {
    const E: f32 = 260.0;
    let grass = kit::surface_tinted(scene, "grass", [0.86, 1.0, 0.72]);
    let parts = match around {
        None => vec![(Vec2::splat(-E), Vec2::splat(E))],
        Some([lo, hi]) => vec![
            (Vec2::splat(-E), Vec2::new(lo.x, E)),
            (Vec2::new(hi.x, -E), Vec2::splat(E)),
            (Vec2::new(lo.x, -E), Vec2::new(hi.x, lo.y)),
            (Vec2::new(lo.x, hi.y), Vec2::new(hi.x, E)),
        ],
    };
    for (min, max) in parts {
        let mesh = scene.add_mesh(kit::slab(min, max, y, 7.0));
        scene.add_instance(mesh, grass, Mat4::IDENTITY);
    }
    kit::hills(scene, open);
}
