//! `2d-water`: a side-on 2D water body (`Water2d`).

use super::set::tile_texture;
use crate::registry::GfxScene;
use crate::stage::sprites::crate_texture;
use glam::{Vec2, Vec3};
use og_render::{Background, Camera, RenderScene, Sprite, Water2d};

/// A side-on level through 2D water: a tiled stone wall behind; across the
/// lower half a `Water2d` body whose surface columns carry a splash right
/// of centre and travelling waves; left, a crate half under the surface on
/// layer 1, drawn before the water (layer 2) so it shows through it; right,
/// a wooden post on layer 3 in front of the water. Timed by `og-gfx
/// --costs`.
pub(super) fn water(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let tile = tile_texture(&mut scene);
    let crate_tex = crate_texture(&mut scene);
    for y in -7..7 {
        for x in -12..12 {
            scene.add_sprite(Sprite {
                texture: Some(tile),
                position: Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0),
                size: Vec2::ONE,
                color: [0.55, 0.6, 0.7, 1.0],
                layer: 0,
                ..Default::default()
            });
        }
    }
    scene.add_sprite(Sprite {
        texture: Some(crate_tex),
        position: Vec3::new(-2.5, -1.4, 0.0),
        size: Vec2::splat(1.4),
        rotation: 0.2,
        layer: 1,
        ..Default::default()
    });
    scene.add_sprite(Sprite {
        position: Vec3::new(4.0, -2.0, 0.0),
        size: Vec2::new(0.5, 6.0),
        color: [0.35, 0.24, 0.15, 1.0],
        layer: 3,
        ..Default::default()
    });
    let columns = 96;
    let surface = (0..columns)
        .map(|i| {
            let x = i as f32 / (columns - 1) as f32 * 20.0 - 10.0;
            let splash = 0.6 * (-(x - 1.0) * (x - 1.0) * 1.5).exp()
                - 0.25 * (-(x - 1.0) * (x - 1.0) * 0.3).exp();
            splash + 0.08 * (x * 1.7).sin() + 0.05 * (x * 3.1 + 1.0).sin()
        })
        .collect();
    scene.sprite.water_2d.push(Water2d {
        origin: Vec2::new(-10.0, -1.2),
        width: 20.0,
        depth: 6.0,
        surface,
        layer: 2,
        ..Default::default()
    });
    scene.frame.camera = Camera::orthographic_2d(Vec2::ZERO, 12.0);
    // A 2D project's look (`RenderScene::flat`).
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.05, 0.06, 0.09));
    g.scene = scene;
    Ok(())
}
