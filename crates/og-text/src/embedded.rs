//! OpenType bitmap (sbix/CBDT/EBDT) and SVG glyph images, in the same
//! premultiplied sRGB format as COLR. Font images never resolve host files.
use crate::raster::Placement;
use image::{Rgba, RgbaImage};
use ttf_parser::{Face, GlyphId, RasterImageFormat as Format};

/// The tables that hold glyph images: a face without any has none to look
/// up ([`inked`] parses the face).
pub const TABLES: [[u8; 4]; 5] = [*b"sbix", *b"CBDT", *b"EBDT", *b"bdat", *b"SVG "];

/// Whether glyph `id` has an image at `size` device pixels an em: `None`
/// none; `Some(true)` a mono or grey bitmap, which [`paint`] fills with the
/// ink; `Some(false)` an image in its own colours.
pub fn inked(data: &[u8], index: u32, id: u32, size: f32) -> Option<bool> {
    let face = Face::parse(data, index).ok()?;
    let id = GlyphId(u16::try_from(id).ok()?);
    if let Some(glyph) = face.glyph_raster_image(id, size.ceil() as u16) {
        return Some(!matches!(
            glyph.format,
            Format::PNG | Format::BitmapPremulBgra32
        ));
    }
    face.glyph_svg_image(id).map(|_| false)
}

pub fn paint(
    data: &[u8],
    index: u32,
    id: u32,
    size: f32,
    x_offset: f32,
    ink: [f32; 3],
    out: &mut Vec<u8>,
) -> Option<Placement> {
    let face = Face::parse(data, index).ok()?;
    let id = GlyphId(u16::try_from(id).ok()?);
    if let Some(glyph) = face.glyph_raster_image(id, size.ceil() as u16) {
        let mut pixels = match glyph.format {
            Format::PNG => {
                let mut pixels =
                    image::load_from_memory_with_format(glyph.data, image::ImageFormat::Png)
                        .ok()?
                        .into_rgba8();
                for p in pixels.pixels_mut() {
                    for c in 0..3 {
                        p[c] = ((u16::from(p[c]) * u16::from(p[3]) + 127) / 255) as u8;
                    }
                }
                pixels
            }
            Format::BitmapPremulBgra32 => {
                let mut pixels = RgbaImage::from_raw(
                    u32::from(glyph.width),
                    u32::from(glyph.height),
                    glyph.data.to_vec(),
                )?;
                for p in pixels.pixels_mut() {
                    p.0.swap(0, 2);
                }
                pixels
            }
            format => {
                let (bits, packed) = match format {
                    Format::BitmapMono => (1, false),
                    Format::BitmapMonoPacked => (1, true),
                    Format::BitmapGray2 => (2, false),
                    Format::BitmapGray2Packed => (2, true),
                    Format::BitmapGray4 => (4, false),
                    Format::BitmapGray4Packed => (4, true),
                    Format::BitmapGray8 => (8, true),
                    _ => return None,
                };
                let (w, h) = (u32::from(glyph.width), u32::from(glyph.height));
                let stride = if packed {
                    w * bits
                } else {
                    (w * bits).div_ceil(8) * 8
                };
                let mut pixels = RgbaImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let at = y * stride + x * bits;
                        let value = (glyph.data.get((at / 8) as usize)? >> (8 - bits - at % 8))
                            & ((1u16 << bits) - 1) as u8;
                        let alpha = u16::from(value) * 255 / ((1 << bits) - 1);
                        pixels.put_pixel(
                            x,
                            y,
                            Rgba([
                                (ink[0] * alpha as f32).round() as u8,
                                (ink[1] * alpha as f32).round() as u8,
                                (ink[2] * alpha as f32).round() as u8,
                                alpha as u8,
                            ]),
                        );
                    }
                }
                pixels
            }
        };
        let k = size / f32::from(glyph.pixels_per_em.max(1));
        let width = (pixels.width() as f32 * k).ceil().max(1.0) as u32;
        let height = (pixels.height() as f32 * k).ceil().max(1.0) as u32;
        if (width, height) != pixels.dimensions() {
            pixels = image::imageops::resize(
                &pixels,
                width,
                height,
                image::imageops::FilterType::Lanczos3,
            );
        }
        // Lanczos can overshoot each channel independently at an edge.
        // Keep the resampled image premultiplied, as every paint host expects.
        for p in pixels.pixels_mut() {
            for c in 0..3 {
                p[c] = p[c].min(p[3]);
            }
        }
        *out = pixels.into_raw();
        return Some(Placement {
            left: (f32::from(glyph.x) * k + x_offset).round() as i32,
            top: ((f32::from(glyph.y) + f32::from(glyph.height)) * k).round() as i32,
            width,
            height,
        });
    }
    let document = face.glyph_svg_image(id)?;
    let upem = f32::from(face.units_per_em());
    let mut options = resvg::usvg::Options {
        default_size: resvg::usvg::Size::from_wh(upem, upem)?,
        ..Default::default()
    };
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = resvg::usvg::Tree::from_data(document.data, &options).ok()?;
    let node = tree.node_by_id(&format!("glyph{}", id.0));
    let bounds = node
        .and_then(|n| n.abs_layer_bounding_box())
        .unwrap_or_else(|| tree.root().abs_layer_bounding_box());
    let k = size / upem;
    let left = (bounds.x() * k + x_offset).floor();
    let y = (bounds.y() * k).floor();
    let width = ((bounds.right() * k + x_offset).ceil() - left).max(1.0) as u32;
    let height = ((bounds.bottom() * k).ceil() - y).max(1.0) as u32;
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    let transform = tiny_skia::Transform::from_row(k, 0.0, 0.0, k, x_offset - left, -y);
    if let Some(node) = node {
        // render_node normalizes its bounds; put that origin back before
        // mapping font units (y down from the baseline) into the raster.
        resvg::render_node(
            node,
            transform.pre_translate(bounds.x(), bounds.y()),
            &mut pixels.as_mut(),
        )?;
    } else {
        resvg::render(&tree, transform, &mut pixels.as_mut());
    }
    *out = pixels.take();
    Some(Placement {
        left: left as i32,
        top: -y as i32,
        width,
        height,
    })
}
