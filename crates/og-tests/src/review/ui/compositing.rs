//! `ui-compositing`: how UI shapes combine with what is under them and
//! with each other: shadows and glows, blend modes and opacity over a
//! busy ground, clips, and layers captured off the screen and composited
//! through the built-in materials, a custom one and masks.

use super::overlay::{gradient, inset, overlay_scene, rect, rgb, shape, solid};
use crate::registry::GfxScene;
use og_core::glam::Vec2;
use og_render::{
    Overlay, UiBlend, UiBuiltin, UiCap, UiClip, UiCorner, UiGeometry, UiGradientKind, UiLayer,
    UiMask, UiMaterial, UiMode, UiPaint, UiShape,
};

/// The frame's cells: 7 columns of 160×150 CSS px from (32, 40), 176 and
/// 170 apart, in 4 rows.
fn slot(col: usize, row: usize) -> [f32; 4] {
    [
        32.0 + col as f32 * 176.0,
        40.0 + row as f32 * 170.0,
        160.0,
        150.0,
    ]
}

/// Bright diagonal stripes over the frame, under everything (layer 0).
fn stripes(o: &mut Overlay) {
    let colors = [
        rgb(244, 67, 54),
        rgb(255, 193, 7),
        rgb(76, 175, 80),
        rgb(33, 150, 243),
        rgb(156, 39, 176),
    ];
    let (s, c) = 35f32.to_radians().sin_cos();
    for k in 0..14 {
        let x = -200.0 + k as f32 * 120.0;
        o.ui.shapes.push(UiShape {
            transform: [c, s, -s, c],
            ..UiShape::rect([x, -300.0, 40.0, 1400.0], 0.0, colors[k % colors.len()])
        });
    }
}

/// Rows 0 and 1: shadows and glows on a grey band, then the blend modes
/// and a half opaque card, each straddling the band's lower edge so it
/// shows over the grey and over the stripes.
fn shadows_and_blends(o: &mut Overlay) {
    o.ui.shapes.push(UiShape::rect(
        [20.0, 20.0, 1240.0, 300.0],
        24.0,
        [0.18, 0.19, 0.21, 1.0],
    ));
    let card = |col: usize, row: usize| inset(slot(col, row), 22.0);
    let r = rect([16.0; 4], UiCorner::Round);
    let fill = [0.93, 0.94, 0.96, 1.0];
    let with = |s: UiShape, mode, color| UiShape {
        mode,
        paint: solid(color),
        ..s
    };
    let base = |col, row| shape(r.clone(), card(col, row), solid(fill));
    let layer = |mut s: UiShape, l| {
        s.layer = l;
        s
    };
    // Row 0: two drop shadows (key and ambient), an inner shadow, an outer
    // and an inner glow, a spread shadow and a star's glow.
    let b = base(0, 0);
    o.ui.shapes.push(layer(
        with(
            b.clone(),
            UiMode::Shadow {
                offset: Vec2::new(0.0, 2.0),
                blur: 4.0,
                spread: 0.0,
            },
            [0.0, 0.0, 0.0, 0.5],
        ),
        1,
    ));
    o.ui.shapes.push(layer(
        with(
            b.clone(),
            UiMode::Shadow {
                offset: Vec2::new(0.0, 14.0),
                blur: 28.0,
                spread: 0.0,
            },
            [0.0, 0.0, 0.0, 0.6],
        ),
        1,
    ));
    o.ui.shapes.push(layer(b, 1));
    o.ui.shapes.push(layer(base(1, 0), 1));
    o.ui.shapes.push(layer(
        with(
            base(1, 0),
            UiMode::InnerShadow {
                offset: Vec2::new(0.0, 6.0),
                blur: 12.0,
                spread: 0.0,
            },
            [0.0, 0.0, 0.0, 0.7],
        ),
        1,
    ));
    let dark = [0.05, 0.06, 0.09, 1.0];
    let b = shape(r.clone(), card(2, 0), solid(dark));
    o.ui.shapes.push(layer(
        with(
            b.clone(),
            UiMode::Shadow {
                offset: Vec2::ZERO,
                blur: 24.0,
                spread: 2.0,
            },
            rgb(0, 229, 255),
        ),
        1,
    ));
    o.ui.shapes.push(layer(b, 1));
    let b = shape(r.clone(), card(3, 0), solid(dark));
    o.ui.shapes.push(layer(b.clone(), 1));
    o.ui.shapes.push(layer(
        with(
            b,
            UiMode::InnerShadow {
                offset: Vec2::ZERO,
                blur: 20.0,
                spread: 0.0,
            },
            rgb(255, 64, 129),
        ),
        1,
    ));
    let b = shape(UiGeometry::Ellipse, card(4, 0), solid(rgb(255, 193, 7)));
    o.ui.shapes.push(layer(
        with(
            b.clone(),
            UiMode::Shadow {
                offset: Vec2::new(8.0, 8.0),
                blur: 0.0,
                spread: 6.0,
            },
            [0.0, 0.0, 0.0, 0.8],
        ),
        1,
    ));
    o.ui.shapes.push(layer(b, 1));
    let star = UiGeometry::Polygon {
        sides: 5,
        inner: 0.45,
        rounding: 3.0,
        rotation: 0.0,
    };
    let b = shape(star, card(5, 0), solid(rgb(255, 235, 59)));
    o.ui.shapes.push(layer(
        with(
            b.clone(),
            UiMode::Shadow {
                offset: Vec2::ZERO,
                blur: 18.0,
                spread: 0.0,
            },
            rgb(255, 160, 0),
        ),
        1,
    ));
    o.ui.shapes.push(layer(b, 1));
    // Row 1: the blend modes, then the half opaque card.
    let modes = [
        UiBlend::Multiply,
        UiBlend::Screen,
        UiBlend::Add,
        UiBlend::Overlay,
        UiBlend::SoftLight,
        UiBlend::ColorDodge,
    ];
    let straddle = |col: usize| {
        let c = slot(col, 1);
        [c[0] + 15.0, c[1] + 40.0, 130.0, 110.0]
    };
    for (col, blend) in modes.into_iter().enumerate() {
        o.ui.shapes.push(layer(
            UiShape {
                blend,
                ..UiShape::rect(straddle(col), 12.0, [0.25, 0.55, 0.95, 1.0])
            },
            1,
        ));
    }
    o.ui.shapes.push(layer(
        UiShape {
            opacity: 0.5,
            ..UiShape::rect(straddle(6), 12.0, fill)
        },
        1,
    ));
}

/// A small card for a layer: a gradient ground, a star and a ring.
fn layer_card(o: &mut Overlay, r: [f32; 4], layer: i32) {
    o.ui.shapes.push(UiShape {
        layer,
        ..shape(
            rect([16.0; 4], UiCorner::Round),
            r,
            UiPaint::Gradient(gradient(
                UiGradientKind::Linear,
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 1.0),
                &[(0.0, rgb(98, 0, 234)), (1.0, rgb(0, 191, 165))],
            )),
        )
    });
    let mid = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
    o.ui.shapes.push(UiShape {
        layer: layer + 1,
        ..shape(
            UiGeometry::Polygon {
                sides: 5,
                inner: 0.45,
                rounding: 2.0,
                rotation: 0.0,
            },
            [mid[0] - 40.0, mid[1] - 40.0, 80.0, 80.0],
            solid(rgb(255, 235, 59)),
        )
    });
    o.ui.shapes.push(UiShape {
        layer: layer + 1,
        ..shape(
            UiGeometry::Arc {
                start: 0.0,
                sweep: std::f32::consts::TAU,
                thickness: 5.0,
                cap: UiCap::Butt,
            },
            [mid[0] - 55.0, mid[1] - 55.0, 110.0, 110.0],
            solid([1.0; 4]),
        )
    });
}

/// Rows 2 and 3 on their backing cards: two clips, then twelve layers.
fn clips_and_layers(scene: &mut og_render::RenderScene, o: &mut Overlay) {
    for row in 2..4 {
        for col in 0..7 {
            o.ui.shapes.push(UiShape::rect(
                slot(col, row),
                10.0,
                [0.03, 0.035, 0.045, 1.0],
            ));
        }
    }
    // Content cut to a circle (antialiased), and rows of a list cut to a
    // rounded panel and its rectangle.
    let c = slot(0, 2);
    let rect_clip = o.add_clip(c);
    let circle = [c[0] + 10.0, c[1] + 5.0, 140.0, 140.0];
    o.ui.clips.push(UiClip {
        rect: rect_clip,
        geometry: UiGeometry::Ellipse,
        center: Vec2::new(circle[0] + 70.0, circle[1] + 70.0),
        half: Vec2::splat(70.0),
        transform: [1.0, 0.0, 0.0, 1.0],
        parent: None,
    });
    let clip0 = o.ui.clips.len() as u32 - 1;
    for k in 0..6 {
        o.ui.shapes.push(UiShape {
            clip: Some(clip0),
            layer: 1,
            ..UiShape::rect(
                [c[0], c[1] + k as f32 * 25.0, c[2], 25.0],
                0.0,
                if k % 2 == 0 {
                    rgb(255, 112, 67)
                } else {
                    rgb(255, 204, 128)
                },
            )
        });
    }
    let c = slot(1, 2);
    let panel_clip = o.add_clip(c);
    o.ui.clips.push(UiClip {
        rect: panel_clip,
        geometry: rect([28.0; 4], UiCorner::Squircle(4.0)),
        center: Vec2::new(c[0] + c[2] / 2.0, c[1] + c[3] / 2.0),
        half: Vec2::new(c[2] / 2.0, c[3] / 2.0),
        transform: [1.0, 0.0, 0.0, 1.0],
        parent: None,
    });
    let clip1 = o.ui.clips.len() as u32 - 1;
    for k in 0..5 {
        o.ui.shapes.push(UiShape {
            clip: Some(clip1),
            layer: 1,
            ..UiShape::rect(
                [
                    c[0] - 10.0,
                    c[1] - 12.0 + k as f32 * 36.0,
                    c[2] + 20.0,
                    30.0,
                ],
                6.0,
                rgb(77, 208, 225),
            )
        });
    }
    // The layers: each card captures its own two overlay layers and
    // composites at layer 50 in its cell.
    let add = |o: &mut Overlay,
               k: usize,
               cell_r: [f32; 4],
               material: UiMaterial,
               params: [[f32; 4]; og_render::UI_MATERIAL_PARAMS],
               mask: Option<UiMask>| {
        let base = 100 + 10 * k as i32;
        let r = inset(cell_r, 12.0);
        layer_card(o, r, base);
        o.ui.layers.push(UiLayer {
            capture: [base, base + 9],
            rect: inset(cell_r, -8.0),
            material,
            params,
            mask,
            target: None,
            ground: None,
            filter: None,
            backdrop: false,
        });
        let n = o.ui.layers.len() as u32 - 1;
        o.ui.shapes.push(UiShape {
            layer: 50,
            ..shape(
                rect([0.0; 4], UiCorner::Round),
                inset(cell_r, -8.0),
                UiPaint::Layer(n),
            )
        });
    };
    let none = [[0.0; 4]; og_render::UI_MATERIAL_PARAMS];
    let p = |a: [f32; 4], b: [f32; 4]| {
        let mut out = none;
        out[0] = a;
        out[1] = b;
        out
    };
    let fade = gradient(
        UiGradientKind::Linear,
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 1.0),
        &[
            (0.0, [1.0; 4]),
            (0.6, [1.0; 4]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ],
    );
    let duotone = scene.add_ui_material(og_render::example_ui_material());
    let dissolve = p([0.45, 0.06, 18.0, 0.0], rgb(255, 145, 0));
    let cases: [(UiMaterial, _, Option<UiMask>); 12] = [
        (UiMaterial::Plain, none, Some(UiMask::Gradient(fade))),
        (UiMaterial::Builtin(UiBuiltin::Dissolve), dissolve, None),
        (
            UiMaterial::Builtin(UiBuiltin::Hologram),
            p([4.0, 0.0, 2.0, 0.5], rgb(0, 229, 255)),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Pixelate),
            p([8.0, 0.0, 0.0, 0.0], [0.0; 4]),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Outline),
            p([3.0, 0.0, 0.0, 0.0], [1.0; 4]),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Blur),
            p([6.0, 0.0, 0.0, 0.0], [0.0; 4]),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Shine),
            p([0.5, 0.15, 0.8, 0.9], [1.0; 4]),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::ColorAdjust),
            p([0.0, 0.0, 1.0, 1.0], [0.0; 4]),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Ripple),
            p([3.0, 24.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Glitch),
            p([0.8, 10.0, 6.0, 0.0], [0.0; 4]),
            None,
        ),
        (
            UiMaterial::Custom(duotone),
            og_render::example_ui_material().defaults(),
            None,
        ),
        (
            UiMaterial::Builtin(UiBuiltin::Dissolve),
            dissolve,
            Some(UiMask::Gradient(gradient(
                UiGradientKind::Radial,
                Vec2::new(0.5, 0.5),
                Vec2::new(0.5, 0.5),
                &[
                    (0.0, [1.0; 4]),
                    (0.8, [1.0; 4]),
                    (1.0, [1.0, 1.0, 1.0, 0.0]),
                ],
            ))),
        ),
    ];
    for (k, (material, params, mask)) in cases.into_iter().enumerate() {
        // After the two clips, along rows 2 and 3.
        let (col, row) = ((k + 2) % 7, 2 + (k + 2) / 7);
        add(o, k, slot(col, row), material, params, mask);
    }
    o.ui.time = 1.25;
}

/// `ui-compositing` (`docs/ui.md` §5.3–§5.4): what UI shapes do to what is
/// under them, over saturated diagonal stripes. Row 0, on a grey band:
/// key and ambient drop shadows, an inner shadow, a cyan outer glow, a
/// pink inner glow, a hard spread shadow under a disc, a star's amber
/// glow. Row 1, each card half on the band and half over the stripes:
/// Multiply, Screen, Add, Overlay, SoftLight and ColorDodge, then a card
/// at half opacity. Rows 2 and 3, on backing cards: stripes cut to a
/// circle, a list cut to a squircle panel, then twelve cards (a gradient,
/// a star, a ring) each captured as a layer and composited through: a
/// gradient mask, Dissolve, Hologram, Pixelate, Outline, Blur, Shine,
/// ColorAdjust, Ripple, Glitch, a custom duotone material, Dissolve under
/// a radial mask; the materials at UI time 1.25 s.
pub(super) fn compositing(g: &mut GfxScene) -> Result<(), String> {
    g.scene = overlay_scene(|scene, o| {
        stripes(o);
        shadows_and_blends(o);
        clips_and_layers(scene, o);
    });
    Ok(())
}
