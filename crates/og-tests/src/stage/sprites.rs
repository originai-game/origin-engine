//! What the 2D scenes draw sprites with: a soft disc, a 2x2 atlas of
//! shapes and a ring ([`sprite_textures`]), and a crate's face and its
//! relief ([`crate_texture`], [`crate_normals`]).

use crate::stage::textures::{fbm, texture};
use glam::Vec3;
use og_render::{ColorSpace, RenderScene, TextureHandle};

/// Sprite textures: a soft disc, a 2x2 atlas of shapes, a ring.
pub fn sprite_textures(scene: &mut RenderScene) -> [TextureHandle; 3] {
    let disc = scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let a = ((1.0 - d) * 4.0).clamp(0.0, 1.0);
        [255, 255, 255, (a * 255.0) as u8]
    }));
    let atlas = scene.add_texture(texture(128, ColorSpace::Srgb, |u, v| {
        let (qu, qv) = ((u * 2.0).fract(), (v * 2.0).fract());
        let quadrant = (u >= 0.5) as u8 + 2 * (v >= 0.5) as u8;
        let inside = match quadrant {
            0 => (qu - 0.5).abs() < 0.4 && (qv - 0.5).abs() < 0.4,
            1 => (qu - 0.5).abs() + (qv - 0.5).abs() < 0.45,
            2 => qv > 0.1 && (qu - 0.5).abs() < (qv - 0.1) * 0.5,
            _ => ((qu - 0.5).powi(2) + (qv - 0.5).powi(2)).sqrt() < 0.42,
        };
        let colors = [
            [255, 200, 60],
            [80, 220, 255],
            [140, 255, 120],
            [255, 110, 200],
        ];
        let c = colors[quadrant as usize];
        [c[0], c[1], c[2], if inside { 255 } else { 0 }]
    }));
    let ring = scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let a = (1.0 - ((d - 0.75).abs() * 8.0)).clamp(0.0, 1.0);
        [255, 255, 255, (a * 255.0) as u8]
    }));
    [disc, atlas, ring]
}

/// A wooden crate: a dark frame and cross brace over grained boards.
pub fn crate_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let border = u.min(1.0 - u).min(v).min(1.0 - v) < 0.1;
        let diag = ((u - v).abs() < 0.08) || ((u + v - 1.0).abs() < 0.08);
        let n = fbm(u * 3.0, v * 9.0, 4);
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
pub fn crate_normals(scene: &mut RenderScene) -> TextureHandle {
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
