//! `2d-text`: field (MSDF) text in the sprite batch.

use crate::registry::GfxScene;
use crate::stage::text::load_font;
use glam::{Vec2, Vec3};
use og_render::{Background, Camera, RenderScene, Text};

/// Text laid out by og-text and drawn from the shared glyph atlas as
/// distance fields, on a dark blue ground: top left "Origin Engine" large,
/// under it a CJK line (Instrument Sans falling back to Noto Sans SC), a
/// two-line paragraph of Latin, digits and symbols, and a line at about
/// 12 px that must stay legible; bottom middle "rotated" turned 0.35 rad
/// on a layer of its own; bottom right a huge green "&", its field
/// magnified about ten times, edges still sharp. Timed by `og-gfx --costs`.
pub(super) fn text(g: &mut GfxScene) -> Result<(), String> {
    const LINES: &[(&str, f32, f32, f32, [f32; 4])] = &[
        // (text, x, y, em size, colour)
        ("Origin Engine", -9.2, 3.2, 2.4, [1.0, 1.0, 1.0, 1.0]),
        ("原点引擎 文字渲染", -9.2, 0.4, 1.5, [1.0, 0.8, 0.3, 1.0]),
        (
            "Field text: sharp at any size. 0123456789 !?@#&\nThe quick brown fox jumps over the lazy dog.",
            -9.2,
            -1.6,
            0.55,
            [0.6, 0.85, 1.0, 1.0],
        ),
        (
            "tiny 12px-ish text stays legible",
            -9.2,
            -4.2,
            0.32,
            [0.8, 0.8, 0.8, 1.0],
        ),
    ];
    let mut scene = RenderScene::new();
    let font = load_font(&mut scene)?;
    for (text, x, y, size, color) in LINES {
        scene.sprite.texts.push(Text {
            position: Vec3::new(*x, *y, 0.0),
            size: *size,
            color: *color,
            ..font.text(text)
        });
    }
    scene.sprite.texts.push(Text {
        position: Vec3::new(1.0, -4.5, 0.0),
        size: 0.9,
        rotation: 0.35,
        color: [1.0, 0.4, 0.5, 1.0],
        layer: 1,
        ..font.text("rotated")
    });
    scene.sprite.texts.push(Text {
        position: Vec3::new(6.0, -3.0, 0.0),
        size: 4.5,
        color: [0.35, 0.9, 0.5, 1.0],
        ..font.text("&")
    });
    scene.frame.camera = Camera::orthographic_2d(Vec2::ZERO, 10.5);
    // A 2D project's look (`RenderScene::flat`).
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.015, 0.02, 0.035));
    g.scene = scene;
    Ok(())
}
