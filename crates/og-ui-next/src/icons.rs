//! The engine's built-in icons (Lucide, `third_party/lucide`) as one table
//! of stroke segments in their 24-unit space, made once when the first
//! icon paints and shared by every paint arena: an icon is a quad naming
//! its span, which the paint shader strokes 2 units wide and round.
//!
//! An icon set cooked like a font (og-cook's `cook::icons`) is an
//! [`IconFace`]: its icons' distance fields, in the shared glyph atlas,
//! drawn as a [`og_draw::paint::PaintKind::Raster`] quad like a text
//! glyph's, crisp at any size and tinted by their ink.

use og_draw::TextureHandle;
use og_draw::glyphs::{Atlas, FIELD_EM_PX, GlyphKey, GlyphTier, NO_PLOT};
use og_draw::paint::{IconSegment, PaintKind, PaintQuad};
use std::sync::{Arc, OnceLock};

/// The table and each icon's span of it, by name.
pub struct Icons {
    pub segments: Arc<[IconSegment]>,
    spans: Vec<(&'static str, u32, u32)>,
}

impl Icons {
    /// Icon `name`'s first segment and their count.
    pub fn find(&self, name: &str) -> Option<(u32, u32)> {
        self.spans
            .iter()
            .find(|(n, ..)| *n == name)
            .map(|&(_, first, count)| (first, count))
    }
}

/// The built-in icons' table.
pub fn icons() -> &'static Icons {
    static ICONS: OnceLock<Icons> = OnceLock::new();
    ICONS.get_or_init(|| {
        let mut segments = Vec::new();
        let mut spans = Vec::new();
        for &name in crate::default_icons::DEFAULT_ICON_NAMES {
            let first = segments.len() as u32;
            let svg = crate::default_icons::svg(name)
                .and_then(|s| crate::svg::parse_xml(s).ok())
                .expect("bundled Lucide SVG");
            for el in &svg.children {
                let Ok(Some(path)) =
                    crate::svg::shape_path(&el.name, &|n| el.get(n), [0.0, 0.0, 24.0, 24.0])
                else {
                    continue;
                };
                for (points, closed) in crate::svg::subpaths(&path) {
                    flatten(&points, closed, &mut segments);
                }
            }
            spans.push((name, first, segments.len() as u32 - first));
        }
        Icons {
            segments: segments.into(),
            spans,
        }
    })
}

/// A subpath (its start, then three points a cubic) as segments: a cubic
/// whose controls lie on its chord is one, a curve one per 1.5 units of
/// its control polygon (2 to 16).
fn flatten(points: &[[f32; 2]], closed: bool, out: &mut Vec<IconSegment>) {
    let Some(&start) = points.first() else {
        return;
    };
    let mut at = start;
    let (cubics, _) = points[1..].as_chunks::<3>();
    for &[p1, p2, p3] in cubics {
        let off = |p: [f32; 2]| {
            let (dx, dy) = (p3[0] - at[0], p3[1] - at[1]);
            let len = (dx * dx + dy * dy).sqrt().max(1e-6);
            ((p[0] - at[0]) * dy - (p[1] - at[1]) * dx).abs() / len
        };
        if off(p1) < 0.01 && off(p2) < 0.01 {
            out.push([at[0], at[1], p3[0], p3[1]]);
            at = p3;
            continue;
        }
        let d = |a: [f32; 2], b: [f32; 2]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            (dx * dx + dy * dy).sqrt()
        };
        let n = ((d(at, p1) + d(p1, p2) + d(p2, p3)) / 1.5)
            .ceil()
            .clamp(2.0, 16.0) as usize;
        let mut prev = at;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            let b = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let p = [
                b[0] * at[0] + b[1] * p1[0] + b[2] * p2[0] + b[3] * p3[0],
                b[0] * at[1] + b[1] * p1[1] + b[2] * p2[1] + b[3] * p3[1],
            ];
            out.push([prev[0], prev[1], p[0], p[1]]);
            prev = p;
        }
        at = p3;
    }
    if closed && (at[0] - start[0]).abs() + (at[1] - start[1]).abs() > 1e-4 {
        out.push([at[0], at[1], start[0], start[1]]);
    }
}

/// The icon atlas `Ui::icon` draws from: a grid of equal cells of a
/// texture, or an icon set cooked like a font (`face`: `file.icons`,
/// og-cook's `cook::icons`), whose icons are distance-field
/// glyphs drawn crisp at any size and tinted by their ink.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IconAtlas {
    pub texture: Option<TextureHandle>,
    pub columns: u32,
    pub rows: u32,
    /// Optional names, one per cell in reading order, for `icon_named`;
    /// an icon set's names, glyph U+E000 + i being icon i.
    pub names: Vec<String>,
    /// An icon set: its icons in the glyph atlas (`texture` is then unused).
    pub face: Option<Arc<IconFace>>,
    /// The texture's cells are full-colour pictures, drawn in their own
    /// colours as an `<img>` is; false, masks drawn in the icon's ink, as a
    /// CSS `mask-image` over `currentColor` is. An icon set is masks.
    pub pictures: bool,
    /// The atlas that draws the names this one lacks (`UiDesc.fallbackIcons`):
    /// a game's whole set under a style pack's few painted icons.
    pub fallback: Option<Box<IconAtlas>>,
    /// The style pack's icon sets (its `iconSet`s, the top layer's first,
    /// each the next's `under`): what draws the names the game's icons
    /// lack, before the engine's default vectors.
    pub under: Option<Arc<IconAtlas>>,
}

/// An icon set's icons in the shared glyph atlas, one cell each: the
/// cooked field of icon `i` ([`ICON_PUA`] + i), resampled to the atlas's
/// own scale ([`FIELD_EM_PX`] pixels an em). Its pixels stay in the face,
/// so a plot the atlas dropped after [`og_draw::glyphs::UNUSED_FRAMES`]
/// unused frames (an icon a menu drew once is drawn again minutes later)
/// is put back the next time its icon paints.
#[derive(Clone, Debug, PartialEq)]
pub struct IconFace {
    /// The atlas's face id naming this set (past every text face's).
    pub id: u32,
    /// Each icon's cell, in atlas pixels.
    pub cells: Arc<[Cell]>,
    /// Its icons drawn in tones, as stickers.
    pub tones: Tones,
}

/// An icon set's toned icons (og-cook's `tones` section): each is drawn
/// as a sticker, its silhouette (the icon's own glyph) moved by the
/// shadow's offset in the `icon-shadow` colour and grown by the outline
/// in `icon-outline`, then each of its glyphs in its colour role (an
/// empty role: the icon's ink), so a pack's theme recolours every tone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tones {
    /// The outline's width and the shadow's offset (x, y), in em.
    pub sticker: [f32; 3],
    /// Each toned icon (by index, ascending) and its glyphs.
    pub icons: Vec<(u32, ToneGlyphs)>,
}

/// A toned icon's glyphs and their colour roles, in paint order.
pub type ToneGlyphs = Vec<(u32, Box<str>)>;

impl Tones {
    /// The `tones` section's text: `sticker <outline> <dx> <dy>`, then one
    /// line an icon, `<icon> <glyph>:<role> …`. A line it cannot read is
    /// left out (that icon draws in one tone).
    pub fn parse(text: &str) -> Tones {
        let mut out = Tones::default();
        for line in text.lines() {
            let mut words = line.split_ascii_whitespace();
            match words.next() {
                Some("sticker") => {
                    for v in &mut out.sticker {
                        *v = words.next().and_then(|w| w.parse().ok()).unwrap_or(0.0);
                    }
                }
                Some(icon) => {
                    let Ok(icon) = icon.parse::<u32>() else {
                        continue;
                    };
                    let glyphs: Option<ToneGlyphs> = words
                        .map(|w| {
                            let (g, role) = w.split_once(':')?;
                            Some((g.parse().ok()?, role.into()))
                        })
                        .collect();
                    if let Some(glyphs) = glyphs.filter(|g| !g.is_empty()) {
                        out.icons.push((icon, glyphs));
                    }
                }
                None => {}
            }
        }
        out.icons.sort_by_key(|(i, _)| *i);
        out
    }

    /// Icon `icon`'s glyphs and their colour roles, when it has tones.
    pub fn of(&self, icon: u32) -> Option<&[(u32, Box<str>)]> {
        self.icons
            .binary_search_by_key(&icon, |(i, _)| *i)
            .ok()
            .map(|k| self.icons[k].1.as_slice())
    }
}

/// One icon's field: its placement and pixels, as
/// [`og_draw::glyphs::Atlas::insert`] takes them.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// `left` pixels right of the pen and `top` above the baseline: the
    /// em square's edges (`-edge`, `1 + edge` of it).
    pub left: i16,
    pub top: i16,
    pub width: u32,
    pub height: u32,
    /// The distance range, atlas pixels across.
    pub range: f32,
    /// The field's pixels, rows from the top, RGBA (every channel the
    /// true distance, as og-ui's run-time glyphs read them).
    pub pixels: Arc<[u8]>,
}

/// Where an icon of the atlas is drawn from ([`IconAtlas::find`]).
#[derive(Clone, Debug, PartialEq)]
pub enum IconCell {
    /// An icon set's distance-field glyph: its face, the icon's index.
    Face(Arc<IconFace>, u32),
    /// A cell of a texture grid, `[u0, v0, u1, v1]`.
    Image(TextureHandle, [f32; 4]),
    /// A lazily parsed engine vector, after every game-supplied icon layer.
    Builtin(&'static str),
}

/// A picture rich text draws inline by name (`[img=<name>]`): a texture
/// region, one em tall at `aspect` (width over height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InlineImage {
    pub texture: TextureHandle,
    /// `[u0, v0, u1, v1]`, v down.
    pub uv: [f32; 4],
    pub aspect: f32,
}

impl IconFace {
    /// Icon `index`'s quad, its field drawn from the atlas in `square`
    /// (the em box it fills, `size` × `size` at the baseline's bottom):
    /// looked up, else its cell put in ([`Atlas::insert`]; the atlas
    /// drops it after [`UNUSED_FRAMES`] unused frames and this puts it
    /// back). The quad's colour and clip are the painter's; `None` when
    /// the atlas has no room for it this frame (the next has).
    pub fn quad(
        &self,
        atlas: &mut Atlas,
        index: u32,
        square: [f32; 4],
    ) -> Option<(PaintQuad, u32)> {
        let cell = self.cells.get(index as usize)?;
        let key = GlyphKey::new(GlyphTier::Field, self.id, 0, ICON_PUA + index, 0);
        let slot = match atlas.get(&key) {
            Some(slot) => slot,
            None => atlas.insert(
                key,
                (i32::from(cell.left), i32::from(cell.top)),
                (cell.width, cell.height),
                &cell.pixels,
            )?,
        };
        if slot.plot == NO_PLOT {
            return None;
        }
        // Atlas pixels to CSS px: an em square of atlas pixels is `size`
        // of them on screen.
        let em = square[2] / FIELD_EM_PX;
        let (sx, sy) = (f32::from(slot.x), f32::from(slot.y));
        Some((
            PaintQuad {
                rect: [
                    square[0] + f32::from(slot.left) * em,
                    square[1] + square[3] - f32::from(slot.top) * em,
                    f32::from(slot.width) * em,
                    f32::from(slot.height) * em,
                ],
                clip: [0.0; 4],
                color: [0.0; 4],
                radius: [0.0; 4],
                p: [0.0, 0.0, cell.range, 0.0],
                kind: PaintKind::Raster as u32,
                a: GlyphTier::Field as u32,
                b: u32::from(slot.page),
                xf: 0,
                uv: [
                    sx,
                    sy,
                    sx + f32::from(slot.width),
                    sy + f32::from(slot.height),
                ],
                wipe: [0.0; 4],
                mask: 0,
                filter: 0,
                round: 0,
                blend: 0,
                alpha: 0,
            },
            slot.plot,
        ))
    }
}

/// The code point of an icon set's first icon (og-cook's `ICON_PUA`).
pub const ICON_PUA: u32 = 0xE000;

impl IconAtlas {
    /// The UV rectangle of cell `index`.
    pub fn uv(&self, index: u32) -> [f32; 4] {
        let (c, r) = (self.columns.max(1), self.rows.max(1));
        let (x, y) = ((index % c) as f32, ((index / c) % r) as f32);
        let (w, h) = (1.0 / c as f32, 1.0 / r as f32);
        [x * w, y * h, (x + 1.0) * w, (y + 1.0) * h]
    }

    pub fn index_of(&self, name: &str) -> Option<u32> {
        self.names.iter().position(|n| n == name).map(|i| i as u32)
    }

    /// Whether it draws anything (a texture, or an icon set's face).
    pub fn is_drawn(&self) -> bool {
        self.texture.is_some() || self.face.is_some()
    }

    /// The icon named `name`: from this atlas where it draws one, else
    /// from its fallback's, then the engine's default vector set.
    pub fn find(&self, name: &str) -> Option<IconCell> {
        self.find_drawn(name).map(|(cell, _)| cell)
    }

    /// The icon named `name`, and whether it is a full-colour picture
    /// (its atlas's `pictures`), drawn in its own colours.
    pub fn find_drawn(&self, name: &str) -> Option<(IconCell, bool)> {
        self.find_layered(name).or_else(|| {
            crate::default_icons::find(name).map(|name| (IconCell::Builtin(name), false))
        })
    }

    /// The icon named `name` from this atlas, its fallbacks, then the
    /// pack's sets under it; not the default vectors.
    fn find_layered(&self, name: &str) -> Option<(IconCell, bool)> {
        let own = self.index_of(name).and_then(|k| {
            if let Some(face) = &self.face {
                Some((IconCell::Face(face.clone(), k), false))
            } else {
                self.texture
                    .map(|t| (IconCell::Image(t, self.uv(k)), self.pictures))
            }
        });
        own.or_else(|| self.fallback.as_deref()?.find_layered(name))
            .or_else(|| self.under.as_deref()?.find_layered(name))
    }

    /// This atlas and the fallbacks under it, top first.
    pub fn layers(&self) -> impl Iterator<Item = &IconAtlas> {
        std::iter::successors(Some(self), |a| a.fallback.as_deref())
    }
}
