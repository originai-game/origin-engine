//! OpenType bitmap (`sbix`/`CBDT`/`EBDT`/`bdat`) and SVG (`SVG `) glyph images,
//! read purely via `skrifa` / `read-fonts` (zero `ttf-parser` dependency).
//! PNG bitmap decoding is gated behind the `bitmap-glyphs` feature and SVG rendering
//! behind the `svg-glyphs` feature so shipping WASM builds carry neither by default.

use crate::raster::Placement;
use skrifa::bitmap::{BitmapData, BitmapStrikes};
use skrifa::instance::Size;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId};

/// The tables that hold glyph images: a face without any has none to look
/// up ([`inked`] parses the face).
pub const TABLES: [[u8; 4]; 5] = [*b"sbix", *b"CBDT", *b"EBDT", *b"bdat", *b"SVG "];

/// Whether glyph `id` has an image at `size` device pixels an em: `None`
/// none; `Some(true)` a mono or grey bitmap, which [`paint`] fills with the
/// ink; `Some(false)` an image in its own colours.
pub fn inked(data: &[u8], index: u32, id: u32, size: f32) -> Option<bool> {
    let font = FontRef::from_index(data, index).ok()?;
    let gid = GlyphId::new(id);
    #[cfg(feature = "bitmap-glyphs")]
    {
        let strikes = BitmapStrikes::new(&font);
        if let Some(glyph) = strikes.glyph_for_size(Size::new(size.max(1.0)), gid) {
            return Some(matches!(glyph.data, BitmapData::Mask(_)));
        }
    }
    #[cfg(not(feature = "bitmap-glyphs"))]
    {
        let _ = (&BitmapStrikes::new(&font), Size::new(size.max(1.0)), gid);
        let _ = core::mem::size_of::<BitmapData<'_>>();
    }
    #[cfg(feature = "svg-glyphs")]
    if let Ok(svg) = font.svg()
        && let Ok(Some(_)) = svg.glyph_data(gid)
    {
        return Some(false);
    }
    #[cfg(not(feature = "svg-glyphs"))]
    {
        let _ = font.svg();
    }
    None
}

#[allow(unused_variables, clippy::ptr_arg)]
pub fn paint(
    data: &[u8],
    index: u32,
    id: u32,
    size: f32,
    x_offset: f32,
    ink: [f32; 3],
    out: &mut Vec<u8>,
) -> Option<Placement> {
    let font = FontRef::from_index(data, index).ok()?;
    let gid = GlyphId::new(id);

    #[cfg(feature = "bitmap-glyphs")]
    {
        let strikes = BitmapStrikes::new(&font);
        if let Some(glyph) = strikes.glyph_for_size(Size::new(size.max(1.0)), gid) {
            return paint_bitmap(glyph, size, x_offset, ink, out);
        }
    }

    #[cfg(feature = "svg-glyphs")]
    if let Ok(svg) = font.svg()
        && let Ok(Some(document)) = svg.glyph_data(gid)
    {
        return paint_svg(&font, id, document, size, x_offset, out);
    }

    None
}

#[cfg(feature = "bitmap-glyphs")]
fn paint_bitmap(
    glyph: skrifa::bitmap::BitmapGlyph<'_>,
    size: f32,
    x_offset: f32,
    ink: [f32; 3],
    out: &mut Vec<u8>,
) -> Option<Placement> {
    use image::{Rgba, RgbaImage};
    use skrifa::bitmap::Origin;

    let mut pixels = match glyph.data {
        BitmapData::Png(bytes) => {
            let mut pixels = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                .ok()?
                .into_rgba8();
            for p in pixels.pixels_mut() {
                for c in 0..3 {
                    p[c] = ((u16::from(p[c]) * u16::from(p[3]) + 127) / 255) as u8;
                }
            }
            pixels
        }
        BitmapData::Bgra(bytes) => {
            let mut pixels = RgbaImage::from_raw(glyph.width, glyph.height, bytes.to_vec())?;
            for p in pixels.pixels_mut() {
                p.0.swap(0, 2);
            }
            pixels
        }
        BitmapData::Mask(mask) => {
            let decoded = mask.decode(glyph.width, glyph.height).ok()?;
            let mut pixels = RgbaImage::new(glyph.width, glyph.height);
            for (idx, &alpha) in decoded.iter().enumerate() {
                let x = (idx as u32) % glyph.width;
                let y = (idx as u32) / glyph.width;
                pixels.put_pixel(
                    x,
                    y,
                    Rgba([
                        (ink[0] * f32::from(alpha)).round() as u8,
                        (ink[1] * f32::from(alpha)).round() as u8,
                        (ink[2] * f32::from(alpha)).round() as u8,
                        alpha,
                    ]),
                );
            }
            pixels
        }
    };
    let k = size / glyph.ppem_x.max(1.0);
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
    for p in pixels.pixels_mut() {
        for c in 0..3 {
            p[c] = p[c].min(p[3]);
        }
    }
    *out = pixels.into_raw();
    let left = ((glyph.bearing_x + glyph.inner_bearing_x) * k + x_offset).round() as i32;
    let top = match glyph.placement_origin {
        Origin::TopLeft => ((glyph.bearing_y + glyph.inner_bearing_y) * k).round() as i32,
        Origin::BottomLeft => {
            ((glyph.bearing_y + glyph.inner_bearing_y + glyph.height as f32) * k).round() as i32
        }
    };
    Some(Placement {
        left,
        top,
        width,
        height,
    })
}

#[cfg(feature = "svg-glyphs")]
fn paint_svg(
    font: &FontRef<'_>,
    id: u32,
    document: &[u8],
    size: f32,
    x_offset: f32,
    out: &mut Vec<u8>,
) -> Option<Placement> {
    let upem = f32::from(font.head().ok()?.units_per_em().max(1));
    let mut options = resvg::usvg::Options {
        default_size: resvg::usvg::Size::from_wh(upem, upem)?,
        ..Default::default()
    };
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = resvg::usvg::Tree::from_data(document, &options).ok()?;
    let node = tree.node_by_id(&format!("glyph{id}"));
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
