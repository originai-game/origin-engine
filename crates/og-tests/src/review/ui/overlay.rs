//! What the UI scenes draw with: an overlay of 1280×720 CSS px over a dark
//! ground in the flat look (a UI project's default look: no tone curve, no
//! bloom, a fixed exposure, so the UI draws in its authored colours), the
//! cells a frame is laid out in so it reads as a table of what the pass
//! draws, and the shapes and paints the cells hold.

use og_core::glam::{Vec2, Vec3};
use og_render::{
    Background, Overlay, RenderScene, UiCorner, UiGeometry, UiGradient, UiGradientKind, UiPaint,
    UiShape, UiStop,
};

/// The overlay's size in CSS px.
pub(super) const W: f32 = 1280.0;
pub(super) const H: f32 = 720.0;

/// The cells: 6 columns of 180×150 CSS px from (40, 40), 200 and 170 apart.
pub(super) fn cell(col: usize, row: usize) -> [f32; 4] {
    [
        40.0 + col as f32 * 200.0,
        40.0 + row as f32 * 170.0,
        180.0,
        150.0,
    ]
}

/// `r` shrunk by `by` on every side.
pub(super) fn inset(r: [f32; 4], by: f32) -> [f32; 4] {
    [r[0] + by, r[1] + by, r[2] - 2.0 * by, r[3] - 2.0 * by]
}

pub(super) fn shape(geometry: UiGeometry, r: [f32; 4], paint: UiPaint) -> UiShape {
    UiShape {
        geometry,
        paint,
        ..UiShape::rect(r, 0.0, [1.0; 4])
    }
}

pub(super) fn rect(radii: [f32; 4], corner: UiCorner) -> UiGeometry {
    UiGeometry::Rect { radii, corner }
}

pub(super) fn solid(c: [f32; 4]) -> UiPaint {
    UiPaint::Solid(c)
}

/// sRGB bytes as linear RGBA.
pub(super) fn rgb(r: u8, g: u8, b: u8) -> [f32; 4] {
    let l = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [l(r), l(g), l(b), 1.0]
}

pub(super) fn gradient(
    kind: UiGradientKind,
    from: Vec2,
    to: Vec2,
    stops: &[(f32, [f32; 4])],
) -> UiGradient {
    UiGradient {
        kind,
        from,
        to,
        stops: stops
            .iter()
            .map(|&(offset, color)| UiStop { offset, color })
            .collect(),
        ..UiGradient::default()
    }
}

/// A scene with an overlay `build` fills over a dark slate ground, in the
/// flat look.
pub(super) fn overlay_scene(build: impl FnOnce(&mut RenderScene, &mut Overlay)) -> RenderScene {
    let mut scene = RenderScene::new();
    let mut o = Overlay::new(W, H, 0.0);
    build(&mut scene, &mut o);
    scene.ui.overlay = Some(o);
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.012, 0.014, 0.02));
    scene
}

/// A cell's backing card, so each primitive reads against a ground.
pub(super) fn backing(o: &mut Overlay, r: [f32; 4]) {
    o.ui.shapes
        .push(UiShape::rect(r, 10.0, [0.03, 0.035, 0.045, 1.0]));
}
