//! What the 2D scenes are dressed with: painted pixel-art sprites, painted
//! backdrops, runs of blocks, and the procedural tile and crate textures.

use crate::scenes::texture;
use glam::{Vec2, Vec3};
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
        let n = crate::fx_scenes::fbm(u * 5.0, v * 5.0, 2);
        let c = (70.0 + 50.0 * n) * (0.6 + 0.4 * edge);
        [c as u8, (c * 0.95) as u8, (c * 0.9) as u8, 255]
    }))
}

/// A wooden crate: a dark frame and cross brace over grained boards.
pub(super) fn crate_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let border = u.min(1.0 - u).min(v).min(1.0 - v) < 0.1;
        let diag = ((u - v).abs() < 0.08) || ((u + v - 1.0).abs() < 0.08);
        let n = crate::fx_scenes::fbm(u * 3.0, v * 9.0, 4);
        let (r, g, b) = if border || diag {
            (120.0, 80.0, 40.0)
        } else {
            (170.0 + 40.0 * n, 120.0 + 30.0 * n, 60.0)
        };
        [r as u8, g as u8, b as u8, 255]
    }))
}

/// [`crate_texture`]'s normal map (linear): the frame and the brace raised
/// over the boards, bevelled at their edges, as a 2D game's tool bakes one
/// from a height map.
pub(super) fn crate_normals(scene: &mut RenderScene) -> TextureHandle {
    // Height: the frame and brace at 1 falling to the boards' 0 over a
    // bevel of 0.04 of the crate.
    let height = |u: f32, v: f32| {
        let border = u.min(1.0 - u).min(v).min(1.0 - v);
        let diag = (u - v).abs().min((u + v - 1.0).abs()) / std::f32::consts::SQRT_2;
        let rise = |d: f32, w: f32| (1.0 - ((d - w) / 0.04).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        rise(border, 0.1).max(rise(diag, 0.057))
    };
    scene.add_texture(texture(64, ColorSpace::Linear, |u, v| {
        let e = 1.0 / 64.0;
        let dx = height(u + e, v) - height(u - e, v);
        // v runs down the image; the normal's y is up.
        let dy = height(u, v - e) - height(u, v + e);
        let n = Vec3::new(-dx * 4.0, -dy * 4.0, 1.0).normalize();
        let enc = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
        [enc(n.x), enc(n.y), enc(n.z), 255]
    }))
}
