//! `ui-paints`: the paints a UI shape fills or strokes with.

use super::overlay::{backing, cell, gradient, inset, overlay_scene, rect, rgb, shape, solid};
use crate::registry::GfxScene;
use og_core::glam::Vec2;
use og_render::{
    ColorSpace, Mips, RenderScene, TextureData, TextureHandle, UiAlign, UiCap, UiCorner, UiEdge,
    UiFit, UiGeometry, UiGradient, UiGradientKind, UiImage, UiMode, UiPaint, UiShape, UiSpread,
    UiStroke,
};

/// A 64×64 test image: a 16 px frame with orange corners (a white dot in
/// each) and teal edges round a navy and blue checker, so a fit, a crop and
/// a nine-slice show where each part went.
fn frame_image(scene: &mut RenderScene) -> TextureHandle {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u32 {
        for x in 0..64u32 {
            let edge_x = !(16..48).contains(&x);
            let edge_y = !(16..48).contains(&y);
            let c: [u8; 3] = if edge_x && edge_y {
                let (cx, cy) = (if x < 16 { 8 } else { 56 }, if y < 16 { 8 } else { 56 });
                let d2 = (x as i32 - cx).pow(2) + (y as i32 - cy).pow(2);
                if d2 < 16 {
                    [255, 255, 255]
                } else {
                    [245, 124, 0]
                }
            } else if edge_x || edge_y {
                [0, 150, 136]
            } else if ((x / 8) + (y / 8)) % 2 == 0 {
                [26, 35, 126]
            } else {
                [66, 165, 245]
            };
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    scene.add_texture(TextureData {
        width: 64,
        height: 64,
        rgba,
        color_space: ColorSpace::Srgb,
        mips: Mips::None,
    })
}

/// A 128×64 picture: a sky gradient, a sun left of centre and a hill.
fn picture(scene: &mut RenderScene) -> TextureHandle {
    let mut rgba = Vec::with_capacity(128 * 64 * 4);
    for y in 0..64u32 {
        for x in 0..128u32 {
            let t = y as f32 / 63.0;
            let mut c = [
                (40.0 + 150.0 * t) as u8,
                (90.0 + 100.0 * t) as u8,
                (200.0 - 40.0 * t) as u8,
            ];
            let (dx, dy) = (x as f32 - 40.0, y as f32 - 22.0);
            if dx * dx + dy * dy < 100.0 {
                c = [255, 214, 79];
            }
            let hill = 50.0 - 14.0 * ((x as f32 - 90.0) / 30.0).cos().max(0.0);
            if y as f32 > hill {
                c = [56, 142, 60];
            }
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    scene.add_texture(TextureData {
        width: 128,
        height: 64,
        rgba,
        color_space: ColorSpace::Srgb,
        mips: Mips::None,
    })
}

/// `ui-paints` (`docs/ui.md` §5.2): the UI pass's paints, one to a cell.
/// Row 0: gradients in OKLab: blue to yellow (no grey middle), a diagonal
/// rainbow, radial, conic, diamond, and a band repeated by `Reflect`.
/// Row 1: a picture by each fit (fill, cover, contain to the top, none)
/// and [`frame_image`] nine-sliced, stretched with its centre and round
/// without it. Row 2: a turned, scrolling pattern in a circle; strokes
/// painted with a gradient inside, across and outside an outline (a white
/// hairline marks it); a dashed conic ring.
pub(super) fn paints(g: &mut GfxScene) -> Result<(), String> {
    g.scene = overlay_scene(|scene, o| {
        let frame = frame_image(scene);
        let pic = picture(scene);
        for row in 0..3 {
            for col in 0..6 {
                backing(o, cell(col, row));
            }
        }
        let blue = rgb(33, 66, 255);
        let yellow = rgb(255, 230, 0);
        let card = |col: usize, row: usize| inset(cell(col, row), 14.0);
        let round = rect([14.0; 4], UiCorner::Round);
        // Row 0: blue to yellow through OKLab (no grey middle), a rainbow,
        // radial, conic, diamond, and a repeating reflected band.
        let rainbow = [
            (0.0, rgb(229, 57, 53)),
            (0.2, rgb(251, 140, 0)),
            (0.4, rgb(253, 216, 53)),
            (0.6, rgb(67, 160, 71)),
            (0.8, rgb(30, 136, 229)),
            (1.0, rgb(142, 36, 170)),
        ];
        let grads = [
            gradient(
                UiGradientKind::Linear,
                Vec2::new(0.0, 0.5),
                Vec2::new(1.0, 0.5),
                &[(0.0, blue), (1.0, yellow)],
            ),
            gradient(
                UiGradientKind::Linear,
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 1.0),
                &rainbow,
            ),
            gradient(
                UiGradientKind::Radial,
                Vec2::new(0.5, 0.5),
                Vec2::new(0.5, 0.5),
                &[
                    (0.0, [1.0; 4]),
                    (0.5, rgb(255, 112, 67)),
                    (1.0, rgb(40, 20, 60)),
                ],
            ),
            gradient(
                UiGradientKind::Conic,
                Vec2::new(0.5, 0.5),
                Vec2::new(-std::f32::consts::FRAC_PI_2, 0.0),
                &rainbow,
            ),
            gradient(
                UiGradientKind::Diamond,
                Vec2::new(0.5, 0.5),
                Vec2::new(0.5, 0.5),
                &[(0.0, yellow), (1.0, rgb(0, 121, 107))],
            ),
            UiGradient {
                spread: UiSpread::Reflect,
                ..gradient(
                    UiGradientKind::Linear,
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.25, 0.0),
                    &[(0.0, rgb(255, 64, 129)), (1.0, rgb(48, 63, 159))],
                )
            },
        ];
        for (col, g) in grads.into_iter().enumerate() {
            o.ui.shapes
                .push(shape(round.clone(), card(col, 0), UiPaint::Gradient(g)));
        }
        // Row 1: fill, cover, contain (focal left), none, nine-slices.
        let image = |texture, size: Vec2, fit| {
            UiPaint::Image(UiImage {
                texture,
                uv: [0.0, 0.0, 1.0, 1.0],
                size,
                density: 1.0,
                tint: [1.0; 4],
                fit,
                focal: Vec2::splat(0.5),
                luminance: false,
                offset: Default::default(),
                nearest: false,
                orient: true,
            })
        };
        let pic_size = Vec2::new(128.0, 64.0);
        o.ui.shapes.push(shape(
            round.clone(),
            card(0, 1),
            image(pic, pic_size, UiFit::Fill),
        ));
        o.ui.shapes.push(shape(
            round.clone(),
            card(1, 1),
            image(pic, pic_size, UiFit::Cover),
        ));
        let mut contain = image(pic, pic_size, UiFit::Contain);
        if let UiPaint::Image(im) = &mut contain {
            im.focal = Vec2::new(0.5, 0.0);
        }
        o.ui.shapes.push(shape(round.clone(), card(2, 1), contain));
        o.ui.shapes.push(shape(
            round.clone(),
            card(3, 1),
            image(pic, pic_size, UiFit::None),
        ));
        let slice = |edges, center| UiFit::NineSlice {
            source: [16.0; 4],
            dest: [24.0; 4],
            edges,
            center,
        };
        let s64 = Vec2::splat(64.0);
        o.ui.shapes.push(shape(
            rect([0.0; 4], UiCorner::Round),
            card(4, 1),
            image(frame, s64, slice(UiEdge::Stretch, true)),
        ));
        o.ui.shapes.push(shape(
            rect([0.0; 4], UiCorner::Round),
            card(5, 1),
            image(frame, s64, slice(UiEdge::Round, false)),
        ));
        // Row 2: a pattern, strokes with their own paint and alignment.
        o.ui.shapes.push(shape(
            UiGeometry::Ellipse,
            card(0, 2),
            image(
                frame,
                s64,
                UiFit::Pattern {
                    tile: Vec2::splat(40.0),
                    rotation: 0.4,
                    offset: Vec2::new(5.0, 0.0),
                    scroll: Vec2::new(30.0, 0.0),
                },
            ),
        ));
        let stroke = |width: f32, align: UiAlign| {
            UiMode::Stroke(UiStroke {
                width,
                align,
                ..UiStroke::default()
            })
        };
        let border = gradient(
            UiGradientKind::Linear,
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 1.0),
            &[(0.0, rgb(0, 229, 255)), (1.0, rgb(213, 0, 249))],
        );
        o.ui.shapes
            .push(UiShape::rect(card(1, 2), 18.0, [0.06, 0.07, 0.1, 1.0]));
        o.ui.shapes.push(UiShape {
            mode: stroke(6.0, UiAlign::Inside),
            ..shape(
                rect([18.0; 4], UiCorner::Round),
                card(1, 2),
                UiPaint::Gradient(border.clone()),
            )
        });
        for (col, align) in [
            (2, UiAlign::Inside),
            (3, UiAlign::Center),
            (4, UiAlign::Outside),
        ] {
            let r = inset(cell(col, 2), 30.0);
            o.ui.shapes.push(UiShape {
                mode: stroke(12.0, align),
                ..shape(
                    rect([20.0; 4], UiCorner::Squircle(4.0)),
                    r,
                    UiPaint::Gradient(border.clone()),
                )
            });
            o.ui.shapes.push(UiShape {
                mode: stroke(1.0, UiAlign::Center),
                ..shape(rect([20.0; 4], UiCorner::Squircle(4.0)), r, solid([1.0; 4]))
            });
        }
        o.ui.shapes.push(UiShape {
            mode: UiMode::Stroke(UiStroke {
                width: 10.0,
                align: UiAlign::Inside,
                dash: [18.0, 10.0],
                dash_offset: 0.0,
                dash_cap: UiCap::Round,
            }),
            ..shape(
                UiGeometry::Ellipse,
                card(5, 2),
                UiPaint::Gradient(gradient(
                    UiGradientKind::Conic,
                    Vec2::new(0.5, 0.5),
                    Vec2::ZERO,
                    &[(0.0, yellow), (0.5, rgb(255, 61, 0)), (1.0, yellow)],
                )),
            )
        });
    });
    Ok(())
}
