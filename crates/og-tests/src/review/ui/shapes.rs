//! `ui-shapes`: every geometry of og-render's `ui` module in the overlay,
//! one to a cell.

use super::overlay::{backing, cell, inset, overlay_scene, rect, rgb, shape, solid};
use crate::registry::GfxScene;
use og_core::glam::Vec2;
use og_render::{UiAlign, UiCap, UiCorner, UiGeometry, UiJoin, UiMode, UiShape, UiStroke};

/// `ui-shapes` (`docs/ui.md` §5.1): the UI pass's geometry, one primitive
/// to a cell on its backing card in four rows. Row 0: rectangles with each
/// corner shape (round, squircle, bevel, notch), one with four radii, a
/// capsule. Row 1: a circle, an ellipse, a ring, arcs with round and butt
/// caps, a pie. Row 2: a hexagon, a star, a rounded triangle and star,
/// zigzag polylines with round and miter joins. Row 3: a flattened Bézier,
/// a dashed outline, a dotted ring, one outline stroked inside, across and
/// outside (a white hairline marks it), a rectangle turned 30°, a closed
/// bevelled outline.
pub(super) fn shapes(g: &mut GfxScene) -> Result<(), String> {
    g.scene = overlay_scene(|_, o| {
        let ink = [
            rgb(255, 183, 77),
            rgb(77, 208, 225),
            rgb(186, 104, 200),
            rgb(129, 199, 132),
            rgb(239, 83, 80),
            rgb(255, 241, 118),
        ];
        for row in 0..4 {
            for col in 0..6 {
                backing(o, cell(col, row));
            }
        }
        let tau = std::f32::consts::TAU;
        // Row 0: corner shapes, four radii, a capsule.
        let corners = [
            rect([28.0; 4], UiCorner::Round),
            rect([48.0; 4], UiCorner::Squircle(4.0)),
            rect([28.0; 4], UiCorner::Bevel),
            rect([28.0; 4], UiCorner::Notch),
            rect([0.0, 20.0, 40.0, 60.0], UiCorner::Round),
        ];
        for (col, g) in corners.into_iter().enumerate() {
            o.ui.shapes
                .push(shape(g, inset(cell(col, 0), 20.0), solid(ink[col])));
        }
        let c = cell(5, 0);
        o.ui.shapes.push(shape(
            rect([30.0; 4], UiCorner::Round),
            [c[0] + 20.0, c[1] + 45.0, 140.0, 60.0],
            solid(ink[5]),
        ));
        // Row 1: circle, ellipse, ring, arcs with round and butt caps, a pie.
        let square = |col: usize, row: usize| {
            let c = cell(col, row);
            [c[0] + 25.0, c[1] + 10.0, 130.0, 130.0]
        };
        o.ui.shapes
            .push(shape(UiGeometry::Ellipse, square(0, 1), solid(ink[0])));
        o.ui.shapes.push(shape(
            UiGeometry::Ellipse,
            inset(cell(1, 1), 15.0),
            solid(ink[1]),
        ));
        let arc = |start: f32, sweep: f32, thickness: f32, cap: UiCap| UiGeometry::Arc {
            start,
            sweep,
            thickness,
            cap,
        };
        o.ui.shapes.push(shape(
            arc(0.0, tau, 16.0, UiCap::Butt),
            square(2, 1),
            solid(ink[2]),
        ));
        o.ui.shapes.push(shape(
            arc(-tau / 4.0, 0.75 * tau, 18.0, UiCap::Round),
            square(3, 1),
            solid(ink[3]),
        ));
        o.ui.shapes.push(shape(
            arc(-tau / 4.0, tau / 3.0, 26.0, UiCap::Butt),
            square(4, 1),
            solid(ink[4]),
        ));
        o.ui.shapes.push(shape(
            arc(-tau / 4.0, 0.7 * tau, 65.0, UiCap::Butt),
            square(5, 1),
            solid(ink[5]),
        ));
        // Row 2: polygons and stars, polylines with joins and caps.
        let polygon = |sides: u32, inner: f32, rounding: f32| UiGeometry::Polygon {
            sides,
            inner,
            rounding,
            rotation: 0.0,
        };
        let polys = [
            polygon(6, 1.0, 0.0),
            polygon(5, 0.45, 0.0),
            polygon(3, 1.0, 12.0),
            polygon(8, 0.6, 4.0),
        ];
        for (col, g) in polys.into_iter().enumerate() {
            o.ui.shapes.push(shape(g, square(col, 2), solid(ink[col])));
        }
        let zigzag: Vec<Vec2> = (0..5)
            .map(|i| {
                Vec2::new(
                    -60.0 + 30.0 * i as f32,
                    if i % 2 == 0 { 35.0 } else { -35.0 },
                )
            })
            .collect();
        for (col, cap, join) in [
            (4, UiCap::Round, UiJoin::Round),
            (5, UiCap::Square, UiJoin::Miter(4.0)),
        ] {
            o.ui.shapes.push(shape(
                UiGeometry::Polyline {
                    points: zigzag.clone(),
                    closed: false,
                    filled: false,
                    width: 12.0,
                    cap,
                    join,
                },
                cell(col, 2),
                solid(ink[col]),
            ));
        }
        // Row 3: a Bézier, dashed strokes, strokes by alignment, a turned
        // rectangle, a closed bevelled outline.
        let bezier = og_render::flatten_cubic(
            Vec2::new(-70.0, 50.0),
            Vec2::new(-40.0, -90.0),
            Vec2::new(40.0, 90.0),
            Vec2::new(70.0, -50.0),
            0.25,
        );
        o.ui.shapes.push(shape(
            UiGeometry::Polyline {
                points: bezier,
                closed: false,
                filled: false,
                width: 6.0,
                cap: UiCap::Round,
                join: UiJoin::Round,
            },
            cell(0, 3),
            solid(ink[0]),
        ));
        let stroke = |width: f32, align: UiAlign, dash: [f32; 2], cap: UiCap| {
            UiMode::Stroke(UiStroke {
                width,
                align,
                dash,
                dash_offset: 0.0,
                dash_cap: cap,
            })
        };
        o.ui.shapes.push(UiShape {
            mode: stroke(4.0, UiAlign::Center, [14.0, 8.0], UiCap::Butt),
            ..shape(
                rect([18.0; 4], UiCorner::Round),
                inset(cell(1, 3), 22.0),
                solid(ink[1]),
            )
        });
        o.ui.shapes.push(UiShape {
            mode: stroke(8.0, UiAlign::Center, [0.1, 16.0], UiCap::Round),
            ..shape(UiGeometry::Ellipse, square(2, 3), solid(ink[2]))
        });
        // Inside, across and outside the same outline (a hairline marks it).
        let c = cell(3, 3);
        for (k, align) in [UiAlign::Inside, UiAlign::Center, UiAlign::Outside]
            .into_iter()
            .enumerate()
        {
            let r = [c[0] + 18.0 + 52.0 * k as f32, c[1] + 50.0, 40.0, 50.0];
            o.ui.shapes.push(UiShape {
                mode: stroke(8.0, align, [0.0, 0.0], UiCap::Butt),
                ..shape(rect([6.0; 4], UiCorner::Round), r, solid(ink[3]))
            });
            o.ui.shapes.push(UiShape {
                mode: stroke(1.0, UiAlign::Center, [0.0, 0.0], UiCap::Butt),
                ..shape(rect([6.0; 4], UiCorner::Round), r, solid([1.0; 4]))
            });
        }
        let (s, co) = 30f32.to_radians().sin_cos();
        o.ui.shapes.push(UiShape {
            transform: [co, s, -s, co],
            ..shape(
                rect([12.0; 4], UiCorner::Squircle(5.0)),
                inset(cell(4, 3), 35.0),
                solid(ink[4]),
            )
        });
        o.ui.shapes.push(shape(
            UiGeometry::Polyline {
                points: vec![
                    Vec2::new(0.0, -55.0),
                    Vec2::new(60.0, 45.0),
                    Vec2::new(-60.0, 45.0),
                ],
                closed: true,
                filled: false,
                width: 10.0,
                cap: UiCap::Butt,
                join: UiJoin::Bevel,
            },
            cell(5, 3),
            solid(ink[5]),
        ));
    });
    Ok(())
}
