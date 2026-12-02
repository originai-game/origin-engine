//! The weather scenes' ground and walls: generated colour and relief
//! textures for packed earth, concrete and sandstone, and plain slabs and
//! boxes of a material.

use crate::weather_scenes::{fbm, put, texture};
use glam::{Mat4, Vec3};
use og_render::{ColorSpace, RenderScene, StandardMaterial, TextureData, shapes};

/// A ground's relief as an AO map (red: its crevices dark): the weather
/// fills the low parts first. Broad dips (a worn road's ruts and
/// hollows) and a fine grain.
pub(super) fn relief(seed: u32) -> TextureData {
    texture(256, ColorSpace::Linear, |u, v| {
        let h = 0.7 * fbm(u, v, 4, seed) + 0.3 * fbm(u, v, 32, seed + 9);
        [h; 3]
    })
}

/// A ground colour: `base` broken up by blotches and grain (sRGB).
pub(super) fn mottled(base: [f32; 3], seed: u32) -> TextureData {
    texture(256, ColorSpace::Srgb, |u, v| {
        let t = 0.75 + 0.35 * fbm(u, v, 8, seed) + 0.15 * (fbm(u, v, 64, seed + 5) - 0.5);
        base.map(|c| c * t)
    })
}

/// A flat ground `size` metres across with its colour and relief tiled
/// `repeat` times.
pub(super) fn ground(scene: &mut RenderScene, size: f32, repeat: f32, m: StandardMaterial) {
    let mesh = scene.add_mesh(shapes::plane(size, repeat));
    put(scene, mesh, m, Mat4::IDENTITY);
}

/// A box of `size` centred at `at`.
pub(super) fn bx(scene: &mut RenderScene, size: Vec3, at: Vec3, m: StandardMaterial) {
    let mesh = scene.add_mesh(shapes::cuboid(size));
    put(scene, mesh, m, Mat4::from_translation(at));
}
