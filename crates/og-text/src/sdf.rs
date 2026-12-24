//! A glyph's multi-channel true signed distance field (MTSDF), made at run
//! time from the same skrifa outline the coverage raster reads: the second
//! raster tier, for world and facing text, text under a transform that is
//! not axis-aligned or that changes every frame, glyphs above the coverage
//! cache's size, and effects (outline, glow) drawn from the field.
//!
//! This module is the adapter only: skrifa draws the unhinted outline into
//! fdsm's shape, [`crate::overlap`] resolves overlapping contours, and fdsm
//! colours the edges, generates the field, corrects its signs and its
//! errors, in the steps the cook's atlas took. fdsm is vendored with libm's
//! maths (third_party/fdsm/PATCHED.md), so both hosts make the same bytes.

use fdsm::bezier::scanline::FillRule;
use fdsm::bezier::{Point, Segment};
use fdsm::shape::{Contour, Shape};
use fdsm::transform::Transform;
use skrifa::instance::{LocationRef, NormalizedCoord, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

/// Field pixels per em.
pub const EM_PX: f32 = og_draw::glyphs::FIELD_EM_PX;
/// The distances the field holds, field pixels across: `-RANGE / 2` to
/// `RANGE / 2` around the edge.
pub const RANGE: f32 = og_draw::glyphs::FIELD_RANGE;

/// A glyph's field: `width` × `height` RGBA texels, rows from the top,
/// whose top left texel sits `left` field pixels right of the pen and `top`
/// above the baseline. Red, green and blue hold the multi-channel distance,
/// alpha the true distance, each 0 at `-RANGE / 2` and 255 at `RANGE / 2`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Makes glyph `id`'s field at variation `coords` into `out` (replaced).
/// `None` when the face has no outline for it; a glyph with no ink (a
/// space) is a field of zero size.
pub fn field(
    font: &FontRef,
    id: GlyphId,
    coords: &[NormalizedCoord],
    out: &mut Vec<u8>,
) -> Option<Field> {
    out.clear();
    let mut pen = ShapePen::default();
    if id.to_u32() == 0 {
        // A missing cluster must be visible even in a face with an empty
        // .notdef and no U+FFFD. One solid diamond in the text's own ink.
        pen.move_to(0.04 * EM_PX, 0.35 * EM_PX);
        pen.line_to(0.28 * EM_PX, 0.68 * EM_PX);
        pen.line_to(0.52 * EM_PX, 0.35 * EM_PX);
        pen.line_to(0.28 * EM_PX, 0.02 * EM_PX);
    } else {
        let outline = font.outline_glyphs().get(id)?;
        let settings = DrawSettings::unhinted(Size::new(EM_PX), LocationRef::new(coords));
        outline.draw(settings, &mut pen).ok()?;
    }
    pen.close();
    let shape = crate::overlap::remove_overlaps(pen.shape);
    let Some([x0, y0, x1, y1]) = bounds(&shape) else {
        return Some(Field::default());
    };
    let pad = (RANGE / 2.0).ceil() as i32 + 1;
    let left = x0.floor() as i32 - pad;
    let bottom = y0.floor() as i32 - pad;
    let width = (x1.ceil() as i32 + pad - left) as u32;
    let height = (y1.ceil() as i32 + pad - bottom) as u32;
    let mut shape = shape;
    shape.transform(&nalgebra::convert::<_, nalgebra::Affine2<f64>>(
        nalgebra::Translation2::new(-f64::from(left), -f64::from(bottom)),
    ));
    let colored = Shape::edge_coloring_simple(shape, 0.03, 0x6f67_7465_7874);
    let prepared = colored.prepare();
    let range = f64::from(RANGE);
    let mut f: image::ImageBuffer<image::Rgba<f32>, Vec<f32>> =
        image::ImageBuffer::new(width, height);
    fdsm::generate::generate_mtsdf(&prepared, range, &mut f);
    // The cook's order: signs first, then error correction without
    // distance checks.
    fdsm::render::correct_sign_mtsdf(&mut f, &prepared, FillRule::Nonzero);
    let mut correction = fdsm::correct_error::ErrorCorrectionConfig::default();
    correction.distance_check = fdsm::correct_error::DistanceCheckMode::Never;
    fdsm::correct_error::correct_error_mtsdf(&mut f, &colored, &prepared, range, &correction);
    // Field rows are y up; out's rows run from the top.
    out.reserve((width * height * 4) as usize);
    for y in (0..height).rev() {
        for x in 0..width {
            for &v in &f.get_pixel(x, y).0 {
                out.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
    }
    Some(Field {
        left,
        top: bottom + height as i32,
        width,
        height,
    })
}

/// A shape's control-point box (left, bottom, right, top), which holds
/// its curves; `None` for no contour.
fn bounds(shape: &Shape<Contour>) -> Option<[f64; 4]> {
    let mut b: Option<[f64; 4]> = None;
    for s in shape.contours.iter().flat_map(|c| &c.segments) {
        for i in 0..=s.order() as usize + 1 {
            let p = s.control_point(i);
            let v = b.get_or_insert([p.x, p.y, p.x, p.y]);
            *v = [v[0].min(p.x), v[1].min(p.y), v[2].max(p.x), v[3].max(p.y)];
        }
    }
    b.filter(|b| b[2] > b[0] && b[3] > b[1])
}

/// An outline pen building fdsm's shape, each contour closed.
#[derive(Default)]
struct ShapePen {
    shape: Shape<Contour>,
    start: Option<Point>,
    at: Point,
}

impl ShapePen {
    fn push(&mut self, s: Segment) {
        if let Some(c) = self.shape.contours.last_mut() {
            c.segments.push(s);
        }
    }

    fn p(x: f32, y: f32) -> Point {
        Point::new(f64::from(x), f64::from(y))
    }
}

impl OutlinePen for ShapePen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        let p = Self::p(x, y);
        self.start = Some(p);
        self.at = p;
        self.shape.contours.push(Contour::default());
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = Self::p(x, y);
        if p != self.at {
            self.push(Segment::line(self.at, p));
        }
        self.at = p;
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let p = Self::p(x, y);
        self.push(Segment::quad(self.at, Self::p(cx, cy), p));
        self.at = p;
    }

    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        let p = Self::p(x, y);
        self.push(Segment::cubic(
            self.at,
            Self::p(c0x, c0y),
            Self::p(c1x, c1y),
            p,
        ));
        self.at = p;
    }

    fn close(&mut self) {
        if let Some(start) = self.start.take()
            && start != self.at
        {
            self.push(Segment::line(self.at, start));
            self.at = start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fdsm's `generate_mtsdf` measures a tile's nearest segments only
    /// (third_party/fdsm/PATCHED.md); its `generate_msdf` measures them all.
    #[test]
    fn a_tiled_field_is_the_field_of_every_segment() {
        let mut pen = ShapePen::default();
        // A round letter with a hole, a hairline a pixel from it, and an S
        // of cubics: long and short segments of every order.
        pen.move_to(8.0, 20.0);
        pen.quad_to(8.0, 38.0, 22.0, 38.0);
        pen.quad_to(36.0, 38.0, 36.0, 20.0);
        pen.line_to(35.5, 8.25);
        pen.quad_to(20.0, 3.0, 8.0, 20.0);
        pen.move_to(16.0, 20.0);
        pen.line_to(22.0, 12.0);
        pen.line_to(28.0, 20.0);
        pen.line_to(22.0, 31.0);
        pen.move_to(37.0, 7.0);
        pen.line_to(37.5, 39.0);
        pen.line_to(38.0, 7.0);
        pen.move_to(42.0, 10.0);
        pen.curve_to(60.0, 4.0, 40.0, 40.0, 58.0, 36.0);
        pen.curve_to(50.0, 44.0, 40.0, 30.0, 42.0, 10.0);
        pen.close();
        let shape = Shape::edge_coloring_simple(pen.shape, 0.03, 7).prepare();
        // No multiple of the tile, so the last ones are cut.
        let (w, h) = (67, 47);
        let mut tiled: image::ImageBuffer<image::Rgba<f32>, Vec<f32>> =
            image::ImageBuffer::new(w, h);
        let mut whole: image::ImageBuffer<image::Rgb<f32>, Vec<f32>> =
            image::ImageBuffer::new(w, h);
        // A range past the field's size: no distance is clamped.
        fdsm::generate::generate_mtsdf(&shape, 400.0, &mut tiled);
        fdsm::generate::generate_msdf(&shape, 400.0, &mut whole);
        for (t, w) in tiled.pixels().zip(whole.pixels()) {
            assert_eq!(t.0[..3], w.0);
        }
    }
}
