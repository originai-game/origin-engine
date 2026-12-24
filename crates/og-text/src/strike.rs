//! A laid-out run's glyphs put into the glyph atlas (`og_draw::glyphs`):
//! each one rastered the first time it is drawn at a size, a subpixel bin
//! and a form (its fill, its outline's stroke or its blurred shadow) and
//! found there afterwards. A colour glyph is painted into the colour tier,
//! every other into the coverage tier.
//!
//! This module only names a raster ([`og_draw::glyphs::GlyphKey`]) and
//! calls [`crate::raster`] and [`crate::colr`] for its pixels; a glyph the
//! atlas holds costs one lookup and no allocation. Whether a glyph is a
//! colour one, and whether its colours take the ink, is read from its face
//! once per face, glyph and size ([`Strikes::is_color`]). A colour glyph
//! that never names the text colour is keyed without the ink, so a text
//! whose colour moves keeps its rasters.
//!
//! World and overlay text ([`text_glyphs`]) lays a string out whole each
//! call; [`TextCache`] keeps each string's glyph list while its font, the
//! atlas plots it reads and the ink its colour glyphs take stay.

use crate::fonts::{Collection, FaceId};
use crate::layout::{Alignment, GlyphRun, Style, Text};
use crate::raster::{Glyph, Placement, Rasterizer};
use og_draw::glyphs::{Atlas, GlyphKey, GlyphSlot, GlyphTier, NO_PLOT, UNUSED_FRAMES};
use skrifa::instance::NormalizedCoord;
use skrifa::outline::HintingInstance;
use skrifa::raw::types::Tag;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// What of a glyph is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Its outline, filled.
    Fill,
    /// The band this many device pixels wide centred on its outline
    /// (`-webkit-text-stroke`).
    Stroke(f32),
    /// Its fill blurred by this CSS blur radius in device pixels (a
    /// shadow or a glow).
    Shadow(f32),
}

/// One face at one size and location, as a laid-out run draws it: what
/// its glyphs' keys share.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    key: GlyphKey,
    face: FaceId,
    /// Device pixels per em, as keyed (whole 1/64).
    size: f32,
    /// The tangent of a synthetic slant, as keyed.
    skew: f32,
    /// A synthetic bold's stroke, device pixels.
    embolden: f32,
    /// Pixel-art grid cells per em (`0` = smooth antialiased raster).
    pixel_grid: u8,
}

impl Strike {
    /// Device pixels per em, as its glyphs are keyed.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// A synthetic bold's stroke width, device pixels; 0 none.
    pub fn embolden(&self) -> f32 {
        self.embolden
    }

    /// Pixel-art grid cells per em (`0` = smooth AA).
    pub fn pixel_grid(&self) -> u8 {
        self.pixel_grid
    }
}

/// The hinting instances kept: beyond this many the single least-recently-used
/// entry is evicted (no cliff clear).
const HINTERS: usize = 96;

/// Key for a cached `HintingInstance`: `(face_id, face_index, size_64ths, location_id)`.
type HinterKey = (u32, u32, u32, u32);

/// Bounded 96-entry LRU cache of hinting instances (O(1) lookup, single-entry LRU eviction).
#[derive(Default)]
struct HinterLru {
    entries: HashMap<HinterKey, (Option<HintingInstance>, u64)>,
    clock: u64,
}

impl HinterLru {
    fn get_or_insert_with(
        &mut self,
        key: HinterKey,
        make: impl FnOnce() -> Option<HintingInstance>,
    ) -> Option<&HintingInstance> {
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        if let Some(slot) = self.entries.get_mut(&key) {
            slot.1 = tick;
            return slot.0.as_ref();
        }
        if self.entries.len() >= HINTERS
            && let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, last))| *last)
                .map(|(&k, _)| k)
        {
            self.entries.remove(&oldest_key);
        }
        let instance = make();
        self.entries.insert(key, (instance, tick));
        self.entries.get(&key).and_then(|(h, _)| h.as_ref())
    }
}

/// The most distance fields one frame of the atlas ([`Atlas::frame`])
/// makes for a painter that spreads them ([`Strikes::field`]). A field
/// takes a millisecond or several, a rich CJK glyph the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    /// All of them now: the text is drawn once, whole.
    Now,
    /// The painter has nothing else to draw for the glyph, so a new text
    /// gets most of its fields at once.
    Missing,
    /// The painter draws the glyph's coverage until its field is there, so
    /// a text that scales costs a frame one field and sharpens over
    /// several.
    StoodIn,
    /// None: only a field the atlas holds already.
    Made,
}

impl Spread {
    fn a_frame(self) -> u32 {
        match self {
            Spread::Now => u32::MAX,
            Spread::Missing => 8,
            Spread::StoodIn => 1,
            Spread::Made => 0,
        }
    }
}

/// The glyph kinds a face keeps before they are read again.
const KINDS: usize = 1 << 14;

/// How a glyph draws ([`Strikes::is_color`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// From its outline.
    Outline,
    /// In its own colours (COLR, a bitmap or an SVG image), which take the
    /// text colour when `inked`.
    Color { inked: bool },
}

/// What a face file's face is known to hold: whether it has glyph images
/// at all, and each glyph's [`Kind`] by size (whole pixels; 0 when it has
/// no images, whose kinds no size changes).
struct FaceKinds {
    /// The file, so its address is never another file's while this is kept.
    file: Weak<Vec<u8>>,
    images: bool,
    kinds: HashMap<(u32, u16), Kind>,
}

/// Rasters glyphs into the atlas, keeping the rasterizer's scratch memory,
/// a hinting instance per face, size and location, and what each glyph
/// drawn is ([`Kind`]).
#[derive(Default)]
pub struct Strikes {
    raster: Rasterizer,
    /// By face, index, size (1/64 px) and location (96-entry LRU, zero cliff clear).
    hinters: HinterLru,
    /// By face file (its address) and face index.
    faces: HashMap<(usize, u32), FaceKinds>,
    /// The atlas and its frame the fields made so far were made in.
    fields: ((u64, u64), u32),
    coords: Vec<NormalizedCoord>,
    palette: Vec<[f32; 4]>,
    mask: Vec<u8>,
    other: Vec<u8>,
    blurred: Vec<u8>,
    scratch: Vec<f32>,
}

impl Strikes {
    pub fn new() -> Self {
        Self::default()
    }

    /// `run`'s strike at `scale` device pixels a CSS px, hinted (text
    /// drawn axis-aligned) or not.
    pub fn strike(
        &mut self,
        atlas: &mut Atlas,
        run: &GlyphRun,
        scale: f32,
        hinted: bool,
    ) -> Strike {
        self.strike_pixel(atlas, run, scale, hinted, 0)
    }

    /// `run`'s strike at `scale` device pixels a CSS px, with an optional
    /// integer pixel-art grid (`pixel_grid > 0` rasters solid integer cells
    /// via [`crate::glyphs::pixel_cells`]).
    pub fn strike_pixel(
        &mut self,
        atlas: &mut Atlas,
        run: &GlyphRun,
        scale: f32,
        hinted: bool,
        pixel_grid: u8,
    ) -> Strike {
        // A size is whole 1/64 px, so a scale animating by less never
        // makes a raster of its own.
        let size = ((run.size * scale * 64.0).round().max(1.0)) as u32;
        let px = size as f32 / 64.0;
        // Skia's fake bold: the outline stroked by the size over 24 at 9 px
        // and under, over 32 at 36 px and over, between them in between.
        let embolden = if run.embolden {
            let k = ((px - 9.0) / 27.0).clamp(0.0, 1.0);
            px * (1.0 / 24.0 + k * (1.0 / 32.0 - 1.0 / 24.0))
        } else {
            0.0
        };
        let skew = run.skew.map_or(0, |deg| {
            (libm::tanf(deg.to_radians()) * 256.0).round() as i16
        });
        let mut key = GlyphKey::new(GlyphTier::Coverage, run.face.0, run.index, 0, size);
        key.location = atlas.location(run.coords);
        key.hinted = hinted && pixel_grid == 0;
        key.pixel_grid = pixel_grid;
        key.embolden = (embolden * 64.0).round().min(f32::from(u16::MAX)) as u16;
        key.skew = skew;
        Strike {
            key,
            face: run.face,
            size: px,
            skew: f32::from(skew) / 256.0,
            embolden: f32::from(key.embolden) / 64.0,
            pixel_grid,
        }
    }

    /// Where glyph `id` of `strike` is in the atlas, drawn as `form` with
    /// its pen in quarter `bin` of a pixel, and its tier: rastered from
    /// `fonts` and `coords` (the run's location) when the atlas lacks it.
    /// `ink` is the text colour a colour glyph's foreground entry takes
    /// (sRGB). `None` when the face has no such glyph or the atlas no
    /// room for it this frame.
    #[allow(clippy::too_many_arguments)]
    pub fn glyph(
        &mut self,
        fonts: &Collection,
        atlas: &mut Atlas,
        strike: &Strike,
        coords: &[i16],
        id: u32,
        bin: u8,
        form: Form,
        ink: [f32; 3],
    ) -> Option<(GlyphTier, GlyphSlot)> {
        if id == 0 {
            return None; // Always use the visible missing-character field.
        }
        let q = |px: f32| (px * 64.0).round().clamp(1.0, f32::from(u16::MAX)) as u16;
        let mut key = GlyphKey {
            glyph: id,
            bin: if strike.pixel_grid > 0 { 0 } else { bin },
            ..strike.key
        };
        match form {
            Form::Fill => {}
            Form::Stroke(w) => {
                key.stroke = q(w);
                key.pixel_grid = 0;
            }
            Form::Shadow(r) => {
                key.blur = q(r);
                key.pixel_grid = 0;
            }
        }
        if let Some(slot) = atlas.get(&key) {
            return Some((GlyphTier::Coverage, slot));
        }
        // Crisp integer pixel-art glyph rasterization: bypass smooth AA outline
        // rasterizer and emit exact `cell_px × cell_px` solid-255 blocks.
        if strike.pixel_grid > 0 && matches!(form, Form::Fill) {
            let font = FontRef::from_index(fonts.file(strike.face), strike.key.index).ok()?;
            let cells =
                crate::glyphs::pixel_cells(&font, GlyphId::new(id), u32::from(strike.pixel_grid));
            let cell_px = (strike.size / f32::from(strike.pixel_grid))
                .round()
                .max(1.0) as u32;
            let Some([bx0, by0, bx1, by1]) = cells.bounds() else {
                let slot = atlas.insert(key, (0, 0), (0, 0), &[])?;
                return Some((GlyphTier::Coverage, slot));
            };
            let bw = (bx1 - bx0) as u32;
            let bh = (by1 - by0) as u32;
            let w = bw * cell_px;
            let h = bh * cell_px;
            self.mask.clear();
            self.mask.resize((w * h) as usize, 0);
            for cj in by0..by1 {
                let src_j = (cj - cells.y0) as u32;
                let dst_y0 = (by1 - 1 - cj) as u32 * cell_px;
                for ci in bx0..bx1 {
                    let src_i = (ci - cells.x0) as u32;
                    if cells.filled[(src_j * cells.width + src_i) as usize] {
                        let dst_x0 = (ci - bx0) as u32 * cell_px;
                        for dy in 0..cell_px {
                            let row = ((dst_y0 + dy) * w + dst_x0) as usize;
                            self.mask[row..row + cell_px as usize].fill(255);
                        }
                    }
                }
            }
            let left = bx0 * cell_px as i32;
            let top = by1 * cell_px as i32;
            let slot = atlas.insert(key, (left, top), (w, h), &self.mask)?;
            return Some((GlyphTier::Coverage, slot));
        }
        // A colour glyph's fill is its own colours, keyed by the ink only
        // when they take it; its stroke and shadow are its outline's, when
        // it has one.
        let colour = match (form, self.kind(fonts, strike, id)) {
            (Form::Fill, Kind::Color { inked }) => {
                let color = GlyphKey {
                    tier: GlyphTier::Color,
                    hinted: false,
                    embolden: 0,
                    skew: 0,
                    ink: if inked {
                        [
                            (ink[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                            (ink[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                            (ink[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                            255,
                        ]
                    } else {
                        [0; 4]
                    },
                    ..key
                };
                if let Some(slot) = atlas.get(&color) {
                    return Some((GlyphTier::Color, slot));
                }
                Some(color)
            }
            _ => None,
        };
        let font = FontRef::from_index(fonts.file(strike.face), strike.key.index).ok()?;
        self.coords.clear();
        self.coords
            .extend(coords.iter().map(|c| NormalizedCoord::from_bits(*c)));
        let x_offset = f32::from(bin) * 0.25;
        if let Some(color) = colour
            && font.color_glyphs().get(GlyphId::new(id)).is_some()
        {
            self.palette.clear();
            if let Some(p) = font.color_palettes().get(0) {
                self.palette.extend(
                    p.colors()
                        .iter()
                        .map(|c| [c.red, c.green, c.blue, c.alpha].map(|v| f32::from(v) / 255.0)),
                );
            }
            let at = crate::colr::paint(
                crate::colr::ColorGlyph {
                    font: &font,
                    id: GlyphId::new(id),
                    size: strike.size,
                    coords: &self.coords,
                    x_offset,
                    palette: &self.palette,
                    foreground: [ink[0], ink[1], ink[2], 1.0],
                },
                &mut self.mask,
            )?;
            let slot = atlas.insert(color, (at.left, at.top), (at.width, at.height), &self.mask)?;
            return Some((GlyphTier::Color, slot));
        }
        if let Some(color) = colour
            && let Some(at) = crate::embedded::paint(
                fonts.file(strike.face),
                strike.key.index,
                id,
                strike.size,
                x_offset,
                ink,
                &mut self.mask,
            )
        {
            let slot = atlas.insert(color, (at.left, at.top), (at.width, at.height), &self.mask)?;
            return Some((GlyphTier::Color, slot));
        }
        let hinting = if strike.key.hinted {
            let k = (
                strike.face.0,
                strike.key.index,
                strike.key.size,
                strike.key.location,
            );
            let coords = &self.coords;
            self.hinters
                .get_or_insert_with(k, || crate::raster::hinter(&font, strike.size, coords))
        } else {
            None
        };
        let glyph = Glyph {
            font: &font,
            id: GlyphId::new(id),
            size: strike.size,
            coords: &self.coords,
            hinting,
            x_offset,
            skew: strike.skew,
        };
        let at = match form {
            Form::Stroke(w) => self.raster.raster_stroke(glyph, w, &mut self.mask)?,
            Form::Fill | Form::Shadow(_) => {
                let mut at = self.raster.raster(glyph, &mut self.mask)?;
                if strike.embolden > 0.0
                    && let Some(band) =
                        self.raster
                            .raster_stroke(glyph, strike.embolden, &mut self.other)
                {
                    at = union(at, &mut self.mask, band, &self.other, &mut self.blurred);
                }
                at
            }
        };
        let at = match form {
            Form::Shadow(radius) if at.width > 0 && at.height > 0 => {
                let b = crate::raster::blur(
                    &self.mask,
                    at.width,
                    at.height,
                    radius,
                    &mut self.scratch,
                    &mut self.blurred,
                );
                std::mem::swap(&mut self.mask, &mut self.blurred);
                Placement {
                    left: at.left - b.pad as i32,
                    top: at.top + b.pad as i32,
                    width: b.width,
                    height: b.height,
                }
            }
            _ => at,
        };
        let slot = atlas.insert(key, (at.left, at.top), (at.width, at.height), &self.mask)?;
        Some((GlyphTier::Coverage, slot))
    }

    /// Where glyph `id` of `strike`'s face is in the atlas's field tier:
    /// one distance field for every size and transform
    /// ([`crate::sdf::field`]: [`crate::sdf::EM_PX`] field pixels an em),
    /// made when the atlas lacks it. Synthetic bold and slant are the
    /// painter's (a grown threshold, a transform). `None` when the face has
    /// no outline for it, or this frame made as many as `spread` lets it or
    /// the atlas has no room: ask again next frame.
    pub fn field(
        &mut self,
        fonts: &Collection,
        atlas: &mut Atlas,
        strike: &Strike,
        coords: &[i16],
        id: u32,
        spread: Spread,
    ) -> Option<GlyphSlot> {
        let mut key = GlyphKey::new(GlyphTier::Field, strike.face.0, strike.key.index, id, 0);
        key.location = strike.key.location;
        if let Some(slot) = atlas.get(&key) {
            return Some(slot);
        }
        let now = (atlas.id(), atlas.frame());
        if self.fields.0 != now {
            self.fields = (now, 0);
        }
        if self.fields.1 >= spread.a_frame() {
            return None;
        }
        self.fields.1 += 1;
        let font = FontRef::from_index(fonts.file(strike.face), strike.key.index).ok()?;
        self.coords.clear();
        self.coords
            .extend(coords.iter().map(|c| NormalizedCoord::from_bits(*c)));
        let f = crate::sdf::field(&font, GlyphId::new(id), &self.coords, &mut self.mask)?;
        atlas.insert(key, (f.left, f.top), (f.width, f.height), &self.mask)
    }

    /// Whether glyph `id` of `strike`'s face is a colour or embedded image glyph,
    /// which must be rasterized to the colour tier rather than an outline SDF.
    pub fn is_color(&mut self, fonts: &Collection, strike: &Strike, id: u32) -> bool {
        self.kind(fonts, strike, id) != Kind::Outline
    }

    /// Whether glyph `id` of `strike`'s face is a colour glyph whose
    /// colours take the text colour: its raster follows the ink.
    pub fn follows_ink(&mut self, fonts: &Collection, strike: &Strike, id: u32) -> bool {
        self.kind(fonts, strike, id) == Kind::Color { inked: true }
    }

    /// How glyph `id` of `strike`'s face draws, read from the face the
    /// first time it is asked at a size.
    fn kind(&mut self, fonts: &Collection, strike: &Strike, id: u32) -> Kind {
        let file = fonts.file(strike.face);
        let index = strike.key.index;
        let at = (Arc::as_ptr(file) as usize, index);
        if !self.faces.contains_key(&at) {
            // A face file dropped since leaves its entry dead: those go
            // before another is kept.
            self.faces.retain(|_, f| f.file.strong_count() > 0);
            let images = FontRef::from_index(file, index).is_ok_and(|f| {
                crate::embedded::TABLES
                    .iter()
                    .any(|t| f.table_data(Tag::new(t)).is_some())
            });
            self.faces.insert(
                at,
                FaceKinds {
                    file: Arc::downgrade(file),
                    images,
                    kinds: HashMap::new(),
                },
            );
        }
        let face = self.faces.get_mut(&at).expect("kept above");
        let size = if face.images {
            strike.size.ceil().min(f32::from(u16::MAX)) as u16
        } else {
            0
        };
        if let Some(&k) = face.kinds.get(&(id, size)) {
            return k;
        }
        if face.kinds.len() >= KINDS {
            face.kinds.clear();
        }
        let gid = GlyphId::new(id);
        let kind = match FontRef::from_index(file, index) {
            Ok(f) if f.color_glyphs().get(gid).is_some() => Kind::Color {
                inked: crate::colr::uses_foreground(&f, gid, &[]),
            },
            _ if face.images => match crate::embedded::inked(file, index, id, strike.size) {
                Some(inked) => Kind::Color { inked },
                None => Kind::Outline,
            },
            _ => Kind::Outline,
        };
        face.kinds.insert((id, size), kind);
        kind
    }
}

/// Lays `text` out in `style` (its lines broken only at `\n`, aligned in
/// the widest by `style.align`) and puts each glyph into `atlas` as world
/// and overlay text draws it ([`og_draw::Text`]): an outline glyph's
/// distance field, a colour glyph painted at `style.size` device pixels an
/// em in `ink` (sRGB). `out` is replaced with the glyphs in em from the
/// first line's baseline origin, y up, the whole block moved left by
/// `shift` of its width (0 start, 0.5 centre, 1 end). False when a glyph
/// found no room in the atlas this frame (drawn next frame).
#[allow(clippy::too_many_arguments)]
pub fn text_glyphs(
    strikes: &mut Strikes,
    fonts: &mut Collection,
    atlas: &mut Atlas,
    layout: &mut Text,
    text: &str,
    style: &Style,
    shift: f32,
    ink: [f32; 3],
    out: &mut Vec<og_draw::TextGlyph>,
) -> bool {
    lay(
        strikes,
        fonts,
        atlas,
        layout,
        text,
        style,
        shift,
        ink,
        out,
        &mut Read::default(),
    )
}

/// What a glyph list read beside its glyphs: the atlas plots its glyphs
/// lie in, and whether a colour glyph's raster took the ink.
#[derive(Default)]
struct Read {
    plots: Vec<u32>,
    inked: bool,
}

/// [`text_glyphs`], noting what the list read in `read`.
#[allow(clippy::too_many_arguments)]
fn lay(
    strikes: &mut Strikes,
    fonts: &mut Collection,
    atlas: &mut Atlas,
    layout: &mut Text,
    text: &str,
    style: &Style,
    shift: f32,
    ink: [f32; 3],
    out: &mut Vec<og_draw::TextGlyph>,
    read: &mut Read,
) -> bool {
    out.clear();
    layout.shape(fonts, text, style);
    layout.break_at(fonts, text, style, None);
    let em = style.size.max(1e-3);
    let first = layout.first_baseline().unwrap_or(0.0);
    let dx = -shift * layout.width();
    let mut whole = true;
    let fonts = &*fonts;
    layout.runs(fonts, |run| {
        let strike = strikes.strike(atlas, &run, 1.0, false);
        for g in run.glyphs {
            // The pen in em, y up from the first baseline.
            let (x, y) = ((g.x + dx) / em, (first - g.y) / em);
            let colour = g.id != 0 && strikes.is_color(fonts, &strike, g.id);
            let found = if colour {
                read.inked |= strikes.follows_ink(fonts, &strike, g.id);
                strikes
                    .glyph(fonts, atlas, &strike, run.coords, g.id, 0, Form::Fill, ink)
                    .map(|(tier, s)| (tier, s, run.size))
            } else {
                strikes
                    .field(fonts, atlas, &strike, run.coords, g.id, Spread::Now)
                    .map(|s| (GlyphTier::Field, s, crate::sdf::EM_PX))
            };
            let Some((tier, s, px)) = found else {
                whole = false;
                continue;
            };
            if s.width == 0 || s.height == 0 {
                continue;
            }
            if s.plot != NO_PLOT && !read.plots.contains(&s.plot) {
                read.plots.push(s.plot);
            }
            // Its pixels' em at the size they were made: the field's own,
            // or the run's for a colour glyph (laid out at `em`).
            let k = px * em / run.size.max(1e-3);
            let (left, top) = (f32::from(s.left) / k, f32::from(s.top) / k);
            let (w, h) = (f32::from(s.width) / k, f32::from(s.height) / k);
            out.push(og_draw::TextGlyph {
                rect: [x + left, y + top - h, x + left + w, y + top],
                tier,
                page: s.page,
                uv: [s.x, s.y, s.x + s.width, s.y + s.height],
            });
        }
    });
    whole
}

/// World and overlay texts' glyph lists ([`text_glyphs`]), each kept while
/// what it was made from stays: the same family, text, size and
/// alignment, the same faces in the collection (its revision), the atlas
/// plots its glyphs lie in not emptied since, and the same ink when one
/// of its colour glyphs takes the ink. One serves one collection and one
/// atlas at a time. A list no call asked for in [`UNUSED_FRAMES`] frames
/// of the atlas is dropped.
#[derive(Default)]
pub struct TextCache {
    /// By the hash of what it is laid out from.
    lists: HashMap<u64, Listed>,
    /// The atlas frame the lists were last swept in.
    swept: (u64, u64),
    scratch: Read,
}

struct Listed {
    family: Box<str>,
    text: Box<str>,
    size: f32,
    shift: f32,
    /// The collection's revision and the atlas's id.
    made: (u64, u64),
    /// Its plots and each one's [`Atlas::emptied`] count when it was made.
    plots: Vec<(u32, u32)>,
    /// The ink, when a colour glyph's raster took it.
    ink: Option<[f32; 3]>,
    whole: bool,
    used: u64,
    glyphs: Vec<og_draw::TextGlyph>,
}

/// The most lists a [`TextCache`] keeps; past it, it starts again.
const LISTS: usize = 4096;

impl TextCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// `text` in `family` (a CSS family list) laid out at `size` px an em
    /// on one line a `\n` breaks, aligned by `shift` (under 0.25 start,
    /// under 0.75 centre, else end) and moved left by `shift` of its width,
    /// its glyphs as [`text_glyphs`] makes them: the list kept from an
    /// earlier call when nothing it was made from moved, its plots marked
    /// used this frame. False when a glyph found no room in the atlas this
    /// frame (made again next call).
    #[allow(clippy::too_many_arguments)]
    pub fn glyphs(
        &mut self,
        strikes: &mut Strikes,
        fonts: &mut Collection,
        atlas: &mut Atlas,
        layout: &mut Text,
        family: &str,
        text: &str,
        size: f32,
        shift: f32,
        ink: [f32; 3],
    ) -> (&[og_draw::TextGlyph], bool) {
        let frame = (atlas.id(), atlas.frame());
        if self.swept != frame {
            self.swept = frame;
            if self.lists.len() >= LISTS {
                self.lists.clear();
            }
            self.lists
                .retain(|_, l| l.made.1 == frame.0 && l.used + UNUSED_FRAMES > frame.1);
        }
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (family, text, size.to_bits(), shift.to_bits()).hash(&mut h);
            h.finish()
        };
        let made = (fonts.revision(), atlas.id());
        let kept = self.lists.get(&key).is_some_and(|l| {
            l.whole
                && l.made == made
                && *l.family == *family
                && *l.text == *text
                && l.size == size
                && l.shift == shift
                && l.ink.is_none_or(|i| i == ink)
                && l.plots.iter().all(|&(p, e)| atlas.emptied(p) == e)
        });
        if kept {
            let l = self.lists.get_mut(&key).expect("kept");
            l.used = frame.1;
            for &(p, _) in &l.plots {
                atlas.touch(p);
            }
            return (&l.glyphs, true);
        }
        let style = Style {
            family,
            size,
            wrap: false,
            align: if shift >= 0.75 {
                Alignment::End
            } else if shift >= 0.25 {
                Alignment::Center
            } else {
                Alignment::Start
            },
            ..Default::default()
        };
        let mut glyphs = self.lists.remove(&key).map_or_else(Vec::new, |l| l.glyphs);
        let read = &mut self.scratch;
        read.plots.clear();
        read.inked = false;
        let whole = lay(
            strikes,
            fonts,
            atlas,
            layout,
            text,
            &style,
            shift,
            ink,
            &mut glyphs,
            read,
        );
        let l = Listed {
            family: family.into(),
            text: text.into(),
            size,
            shift,
            made,
            plots: read.plots.iter().map(|&p| (p, atlas.emptied(p))).collect(),
            ink: read.inked.then_some(ink),
            whole,
            used: frame.1,
            glyphs,
        };
        let l = self.lists.entry(key).insert_entry(l).into_mut();
        (&l.glyphs, whole)
    }
}

/// The mask that covers what either of two masks does (`a`, placed `at`,
/// and `b`, placed `bt`), their coverage summed and clamped: a fill and the
/// stroke of its own outline. Left in `a`; `scratch` holds it meanwhile.
fn union(
    at: Placement,
    a: &mut Vec<u8>,
    bt: Placement,
    b: &[u8],
    scratch: &mut Vec<u8>,
) -> Placement {
    if bt.width == 0 || bt.height == 0 {
        return at;
    }
    if at.width == 0 || at.height == 0 {
        a.clear();
        a.extend_from_slice(b);
        return bt;
    }
    let left = at.left.min(bt.left);
    let top = at.top.max(bt.top);
    let right = (at.left + at.width as i32).max(bt.left + bt.width as i32);
    let bottom = (at.top - at.height as i32).min(bt.top - bt.height as i32);
    let (w, h) = ((right - left) as usize, (top - bottom) as usize);
    scratch.clear();
    scratch.resize(w * h, 0);
    for (p, mask) in [(at, &a[..]), (bt, b)] {
        let (dx, dy) = ((p.left - left) as usize, (top - p.top) as usize);
        for row in 0..p.height as usize {
            let src = &mask[row * p.width as usize..(row + 1) * p.width as usize];
            let dst = &mut scratch[(dy + row) * w + dx..(dy + row) * w + dx + src.len()];
            for (d, s) in dst.iter_mut().zip(src) {
                *d = d.saturating_add(*s);
            }
        }
    }
    std::mem::swap(a, scratch);
    Placement {
        left,
        top,
        width: w as u32,
        height: h as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hinter_lru_evicts_single_oldest_entry_without_cliff_clear() {
        let mut lru = HinterLru::default();
        for i in 0..HINTERS as u32 {
            let _ = lru.get_or_insert_with((0, 0, i, 0), || None);
        }
        assert_eq!(lru.entries.len(), HINTERS);
        // Touch entry 0 so entry 1 becomes the least-recently-used.
        let _ = lru.get_or_insert_with((0, 0, 0, 0), || panic!("should hit cache"));
        // Insert entry HINTERS: only entry 1 should be evicted.
        let _ = lru.get_or_insert_with((0, 0, HINTERS as u32, 0), || None);
        assert_eq!(lru.entries.len(), HINTERS);
        assert!(lru.entries.contains_key(&(0, 0, 0, 0)));
        assert!(!lru.entries.contains_key(&(0, 0, 1, 0)));
        assert!(lru.entries.contains_key(&(0, 0, HINTERS as u32, 0)));
    }

    #[test]
    fn pixel_grid_strike_rasters_solid_cells_and_runs_emit_glyph_bytes() {
        let mut fonts = Collection::new();
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../templates/fonts/latin/assets/fonts/latin/NotoSans-Latin.ttf"
        ))
        .expect("bundled NotoSans-Latin.ttf");
        fonts.add(Arc::new(bytes)).expect("register font");

        let mut layout = Text::new();
        let style = Style {
            family: "Noto Sans",
            size: 24.0,
            ..Default::default()
        };
        let sample = "Hello, world!";
        layout.shape(&mut fonts, sample, &style);
        layout.break_at(&mut fonts, sample, &style, Some(400.0));

        let mut atlas = Atlas::default();
        let mut strikes = Strikes::new();
        let mut total_glyphs = 0usize;
        let mut pixel_rasters = 0usize;

        layout.runs(&fonts, |run| {
            assert_eq!(
                run.glyphs.len(),
                run.glyph_bytes.len(),
                "glyph_bytes must align 1:1 with glyphs"
            );
            for &b in run.glyph_bytes {
                assert!((b as usize) < sample.len());
            }
            total_glyphs += run.glyphs.len();

            let strike = strikes.strike_pixel(&mut atlas, &run, 1.0, false, 12);
            assert_eq!(strike.pixel_grid(), 12);
            for g in run.glyphs {
                if let Some((tier, slot)) = strikes.glyph(
                    &fonts,
                    &mut atlas,
                    &strike,
                    run.coords,
                    g.id,
                    0,
                    Form::Fill,
                    [1.0; 3],
                ) {
                    assert_eq!(tier, GlyphTier::Coverage);
                    if slot.width > 0 && slot.height > 0 {
                        pixel_rasters += 1;
                    }
                }
            }
        });

        assert!(total_glyphs >= 10);
        assert!(pixel_rasters >= 8);
        // Every pixel in the coverage atlas must be strictly 0 or 255 (no grey AA edges).
        let (pages, _) = atlas.pages(GlyphTier::Coverage);
        assert!(!pages.is_empty());
        assert!(
            pages
                .iter()
                .all(|p| p.pixels.iter().all(|&v| v == 0 || v == 255)),
            "pixel_grid raster should emit crisp 0/255 integer cells only"
        );
        assert!(pages.iter().any(|p| p.pixels.contains(&255)));
    }
}
