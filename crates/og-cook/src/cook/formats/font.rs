//! TrueType/OpenType → subset font blobs. Keep layout closure and variable
//! axes: the runtime still shapes and rasters the face at the drawn size.

use super::{
    ActionKey, CookError, Cx, Exec, FontSettings, Job, KindDef, Out, PlanState, Planned, Source,
    font_settings, stamp,
};
use crate::format::{self, *};
use og_blob::BlobWriter;
use std::collections::BTreeSet;

/// Read evaluated data, including imported subtitles and Yarn messages, not
/// the spelling of their author expressions. Locale chains can share a face.
pub(crate) fn game_text(
    sources: &[Source],
    languages: &[String],
    code: &super::CodeGraph,
) -> BTreeSet<char> {
    let mut text: BTreeSet<char> = code.text.iter().flat_map(|s| s.chars()).collect();
    let mut add = |s: &str| text.extend(s.chars());
    for source in sources {
        if let Some(t) = &source.strings
            && languages
                .iter()
                .any(|l| og_i18n::locale::language(l) == og_i18n::locale::language(&t.locale))
        {
            for (s, _) in t.entries.values() {
                add(s);
            }
        }
        if let Some(t) = &source.table {
            for s in t.strings.values() {
                add(s);
            }
        }
        if let Some(story) = &source.story {
            use og_story::asset::Asset;
            let keys = match story {
                Asset::Dialogue(d) => {
                    for s in d.strings.values() {
                        add(s);
                    }
                    d.keys()
                }
                Asset::Quest(q) => q.keys(),
            };
            for (s, _, _) in keys {
                add(&s);
            }
        }
        if let Some(t) = &source.timeline {
            for track in &t.timeline.tracks {
                use og_timeline::Track;
                match track {
                    Track::Caption(c) => {
                        for k in c
                            .keys
                            .iter()
                            .chain(c.locales.iter().flat_map(|(_, keys)| keys))
                        {
                            add(&k.text);
                            add(&k.speaker);
                        }
                    }
                    Track::Hotspot(keys) => {
                        for k in keys {
                            add(&k.label);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    text
}

/// Leave room for computed text without making an English game's punctuation
/// alone select a Chinese face. UI text-transform can change either case.
pub(crate) fn repertoire(text: &BTreeSet<char>) -> BTreeSet<char> {
    let mut chars = text.clone();
    chars.extend(text.iter().flat_map(|c| c.to_uppercase()));
    chars.extend(text.iter().flat_map(|c| c.to_lowercase()));
    chars.extend(' '..='~');
    chars.extend('\u{a0}'..='\u{ff}');
    chars.extend('\u{2000}'..='\u{206f}');
    chars.extend('\u{3000}'..='\u{303f}');
    chars.extend('\u{ff01}'..='\u{ff60}');
    chars.extend("零一二三四五六七八九十百千万亿年月日时分秒￥−�".chars());
    chars
}

/// A font's cook notes.
pub struct FontNotes {
    pub note: String,
}

/// Cooks a font: its metrics, its file, and a pixel font's grid.
pub fn cook(
    bytes: &[u8],
    text: &str,
    s: &FontSettings,
    stamp: u64,
) -> Result<(Vec<u8>, FontNotes), CookError> {
    use read_fonts::{FontRef, collections::IntSet};
    let source = FontRef::new(bytes).map_err(|e| CookError(format!("font: {e}")))?;
    let plan = skera::Plan::new(
        &IntSet::empty(),
        &text.chars().map(u32::from).collect(),
        &source,
        skera::SubsetFlags::SUBSET_FLAGS_NOTDEF_OUTLINE,
        &IntSet::empty(),
        &IntSet::all(),
        &IntSet::all(),
        &IntSet::all(),
        &IntSet::all(),
    );
    let subset =
        skera::subset_font(&source, &plan).map_err(|e| CookError(format!("font subset: {e}")))?;
    use read_fonts::TableProvider;
    use skrifa::MetadataProvider;
    let face = skrifa::FontRef::from_index(&subset, 0)
        .map_err(|e| CookError(format!("font: {e}")))?;
    let m = face.metrics(
        skrifa::instance::Size::unscaled(),
        skrifa::instance::LocationRef::default(),
    );
    let upem = f32::from(m.units_per_em).max(1.0);
    let num_glyphs = face.maxp().map_or(0, |t| t.num_glyphs());
    let meta = FontMeta {
        units_per_em: u32::from(m.units_per_em),
        em_px: 0.0,
        px_range: 0.0,
        ascender: m.ascent / upem,
        descender: m.descent / upem,
        line_gap: m.leading / upem,
        glyph_count: 0,
        page_count: 0,
        page_width: 0,
        page_height: 0,
        uncooked_codepoints: 0,
    };
    let mut w = BlobWriter::new(format::Font::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<FontMeta>())
        .table("glyphs", &Vec::<GlyphRow>::new(), row_hash::<GlyphRow>())
        .table("kerning", &Vec::<KernRow>::new(), row_hash::<KernRow>());
    let mut note = format!(
        "{} glyphs, {} bytes ({} before subsetting)",
        num_glyphs,
        subset.len(),
        bytes.len()
    );
    if s.pixel > 0 {
        // The grid, as text: the raster snaps the face to its multiples.
        w.raw("pixel", s.pixel.to_string().into_bytes(), 1);
        note.push_str(&format!("; pixel font on a {} px grid", s.pixel));
        let ascii: Vec<u32> = (0x20..0x7f).collect();
        let (off, all) = off_grid(&face, &ascii, s.pixel);
        if off * 10 > all {
            note.push_str(&format!(
                "; warning: {off} of {all} outline points are off the {} px grid \
                 (a face drawn on another pitch): its pixels are taken at the cells' centres",
                s.pixel
            ));
        }
    }
    w.raw("file", subset, 16);
    Ok((w.finish(), FontNotes { note }))
}

/// The share of a face's outline points, over its ASCII glyphs, that
/// lie off a `grid`-cell em, and how many points there are: a pixel font
/// drawn on its grid has none off it.
fn off_grid(face: &skrifa::FontRef<'_>, wanted: &[u32], grid: u32) -> (usize, usize) {
    use skrifa::MetadataProvider;
    struct Points(Vec<(f32, f32)>);
    impl skrifa::outline::OutlinePen for Points {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn close(&mut self) {}
    }
    let upem = face
        .metrics(
            skrifa::instance::Size::unscaled(),
            skrifa::instance::LocationRef::default(),
        )
        .units_per_em;
    let cell = f32::from(upem) / grid as f32;
    let charmap = face.charmap();
    let outlines = face.outline_glyphs();
    let mut pts = Points(Vec::new());
    for &cp in wanted.iter().filter(|&&cp| cp < 0x80) {
        if let Some(g) = charmap.map(cp)
            && let Some(outline) = outlines.get(g)
        {
            let settings = skrifa::outline::DrawSettings::unhinted(
                skrifa::instance::Size::unscaled(),
                skrifa::instance::LocationRef::default(),
            );
            let _ = outline.draw(settings, &mut pts);
        }
    }
    let off = |v: f32| ((v / cell) - (v / cell).round()).abs() > 0.02;
    let n = pts.0.iter().filter(|&&(x, y)| off(x) || off(y)).count();
    (n, pts.0.len())
}

pub(crate) static FONT: KindDef = KindDef {
    name: "font",
    extensions: &["ttf", "otf"],
    by_content: true,
    streams: false,
    plan: plan_font,
};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&FONT];

fn plan_font<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Cx { options, .. } = *cx;
    let PlanState { early_errors, .. } = state;
    match font_settings(s, &options.font) {
        Ok(f) => {
            // The file and its metrics, no atlas.
            let st = stamp(
                &[Area::Font],
                &[
                    b"font",
                    f.describe().as_bytes(),
                    &hash,
                    cx.font_text.as_bytes(),
                ],
            );
            outs.push((
                s.rel.clone(),
                format::Font::NAME,
                st,
                Box::new(FontJob(s, f, cx.font_text)),
            ));
        }
        Err(e) => early_errors.push((s.rel.clone(), "font", e)),
    }
}

/// A font's one output: its file and metrics.
struct FontJob<'a>(&'a Source, FontSettings, &'a str);

impl Job for FontJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let FontJob(s, f, text) = self;
        cook(&s.bytes, text, f, p.stamp).map(|(b, n)| (b, vec![n.note]))
    }

    /// Settings and repertoire are already in the output stamp.
    fn action(&self) -> ActionKey {
        ActionKey::content(self.0.bytes.as_slice(), false)
    }
}
