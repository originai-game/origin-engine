//! What the 2D scenes are dressed with: painted pixel-art sprites, painted
//! backdrops, runs of blocks, and a worn stone floor tile.

use crate::stage::textures::texture;
use glam::Vec2;
use og_render::{ColorSpace, RenderScene, Sprite, TextureHandle};

/// The painted pixel-art sprite `sprites2d/{name}.png` (nearest
/// filtered) and its width over its height.
pub(super) fn painted(scene: &mut RenderScene, name: &str) -> (TextureHandle, f32) {
    let rel = format!("sprites2d/{name}.png");
    let t = crate::stage::kit::picture(scene, &rel, true);
    let img = image::load_from_memory(&crate::stage::assets::asset(&rel).expect("2D sprite"))
        .expect("2D sprite");
    (t, img.width() as f32 / img.height() as f32)
}

/// A painted sprite `name` standing on `foot` (its base's middle),
/// `height` tall, on `layer`; its index.
pub(super) fn stand_painted(
    scene: &mut RenderScene,
    name: &str,
    foot: Vec2,
    height: f32,
    layer: i32,
) -> u32 {
    let (texture, aspect) = painted(scene, name);
    let i = scene.sprite.sprites.len() as u32;
    scene.add_sprite(Sprite {
        texture: Some(texture),
        position: foot.extend(0.0),
        size: Vec2::new(height * aspect, height),
        anchor: Vec2::new(0.5, 0.0),
        layer,
        ..Default::default()
    });
    i
}

/// A painted backdrop (`rel` in the assets) filling a 2D camera's view
/// `height` units tall about `center` (16:9), tinted `tint`, in the layer
/// behind everything.
pub(super) fn backdrop(
    scene: &mut RenderScene,
    rel: &str,
    center: Vec2,
    height: f32,
    tint: [f32; 4],
) {
    let texture = crate::stage::kit::picture(scene, rel, false);
    scene.add_sprite(Sprite {
        texture: Some(texture),
        position: center.extend(0.0),
        size: Vec2::new(height * 16.0 / 9.0, height),
        color: tint,
        layer: -10,
        ..Default::default()
    });
}

/// The box from `min` to `max` built of square `texture` blocks about
/// `block` units across (stretched a little so whole blocks fill it),
/// tinted `tint`.
pub(super) fn blocks(
    scene: &mut RenderScene,
    texture: TextureHandle,
    min: Vec2,
    max: Vec2,
    block: f32,
    tint: [f32; 4],
    layer: i32,
) {
    let span = max - min;
    let (nx, ny) = (
        (span.x / block).round().max(1.0),
        (span.y / block).round().max(1.0),
    );
    let size = Vec2::new(span.x / nx, span.y / ny);
    for j in 0..ny as i32 {
        for i in 0..nx as i32 {
            scene.add_sprite(Sprite {
                texture: Some(texture),
                position: (min + size * (Vec2::new(i as f32, j as f32) + 0.5)).extend(0.0),
                size,
                color: tint,
                layer,
                ..Default::default()
            });
        }
    }
}

/// A worn stone floor tile, darker along its edges.
pub(super) fn tile_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let edge = (u.min(1.0 - u).min(v).min(1.0 - v) * 16.0).min(1.0);
        let n = crate::stage::textures::fbm(u * 5.0, v * 5.0, 2);
        let c = (70.0 + 50.0 * n) * (0.6 + 0.4 * edge);
        [c as u8, (c * 0.95) as u8, (c * 0.9) as u8, 255]
    }))
}
