//! Text leaves laid out with og-text, one Parley layout a leaf
//! ([`og_text::layout::Text`]): shaped when the leaf's text, its [`Run`] or
//! the faces change, broken at each width layout asks, and read again by
//! paint, the caret, the decoration lines and the probe. A measured text
//! and a drawn one are the same object, so a text never breaks inside the
//! box it sized.
//!
//! Paint turns a leaf's glyph runs into quads of the glyph atlas
//! ([`og_draw::glyphs::Atlas`]) through og-text's strikes: coverage at the
//! drawn size on whole device pixels, a colour glyph in its own colours,
//! or a distance field for a text under a transform that is not a
//! translation. A leaf keeps its quads while what they were made from
//! stays and none of the atlas plots they read was emptied since, so a
//! steady frame copies them and looks nothing up.

use crate::arena::{Avail, Id, Run};
use og_draw::glyphs::{Atlas, GlyphSlot, GlyphTier, NO_PLOT};
use og_draw::paint::{PaintKind, PaintQuad};
use og_i18n::Direction;
use og_text::fonts::Collection;
use og_text::layout::{
    Alignment, Decorations, FontFeature, Inline, LineHeight, OverflowWrap, Span, Style, Text,
    feature,
};
use og_text::strike::{Form, Spread, Strikes};

/// Above this many device pixels an em a glyph draws from its distance
/// field: one raster would take a plot of its own.
const FIELD_OVER: f32 = 128.0;

/// How a leaf's glyphs draw, beside its layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Device pixels a CSS px.
    pub scale: f32,
    /// Under a transform that is not a translation: distance fields.
    pub field: bool,
    /// The text shadow layers' distinct blur radii, CSS px, the first
    /// `shadow_count` of them (the rest 0): a raster each.
    pub shadows: [f32; crate::record::TEXT_SHADOWS],
    pub shadow_count: u8,
    /// The outline's width (`-webkit-text-stroke`), CSS px; 0 none.
    pub stroke: f32,
    /// Secondary outer outline (`text-stroke-outer-*`) painted behind `stroke`, CSS px; 0 none.
    pub outer_stroke: f32,
    /// Integer pixel-art font grid (`0` = smooth AA, `> 0` = pixel-cell grid per em).
    pub pixel_grid: u8,
    /// The text colour a colour glyph's foreground takes, sRGB.
    pub ink: [f32; 3],
}

impl Look {
    /// The shadow rasters' blur radii, CSS px.
    pub fn blurs(&self) -> &[f32] {
        &self.shadows[..usize::from(self.shadow_count)]
    }
}

/// What a leaf's quads were made from.
#[derive(Clone, Copy, PartialEq)]
struct Painted {
    width: u64,
    look: Look,
    /// The atlas.
    atlas: u64,
}

/// A paragraph's styled runs and inline boxes, over its leaf's own
/// [`Run`]: what a `<Text>` holding more than one run lays out as one
/// text (`crate::tree`'s paragraphs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
    pub spans: Vec<RichSpan>,
    pub boxes: Vec<RichBox>,
}

/// Bytes `start..end` of a paragraph's text, run as `run` (its size,
/// spacing, weight, slant and family), its glyphs drawn in `ink`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichSpan {
    pub start: u32,
    pub end: u32,
    pub run: Run,
    pub ink: u16,
}

/// A box `w` by `h` CSS px laid out before byte `at`, as a character.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichBox {
    pub at: u32,
    pub w: f32,
    pub h: f32,
    pub id: u32,
}

/// Whether `text` contains CJK ideographs, kana, Hangul, or CJK punctuation
/// whose glyphs fill the full em box and require zero negative tracking and
/// breathable CJK line heights (matching `crates/og-ui/tokens/type.css`).
fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x3000..=0x30FF // CJK symbols/punctuation, Hiragana, Katakana
                | 0x3400..=0x4DBF // CJK Extension A
                | 0x4E00..=0x9FFF // CJK Unified Ideographs
                | 0xAC00..=0xD7AF // Hangul Syllables
                | 0xF900..=0xFAFF // CJK Compatibility Ideographs
                | 0xFF00..=0xFFEF // Halfwidth and Fullwidth Forms
                | 0x20000..=0x2EBEF // CJK Extensions B–F
        )
    })
}

/// Adjusts explicit line height and letter spacing for CJK text: clamps
/// negative Latin display tightening (`-0.02em` / `-0.035em`) to `0.0` and
/// enforces CJK line-height floors (`1.15×` single-line, `1.25×` wrapping
/// display, `1.40×` wrapping body) so ideographs never touch or clip.
fn cjk_metrics(
    size: f32,
    line: f32,
    tracking: f32,
    nowrap: bool,
    is_cjk: bool,
) -> (LineHeight, f32) {
    if !is_cjk {
        let lh = if line < 0.0 {
            LineHeight::NORMAL
        } else {
            LineHeight::Absolute(line)
        };
        return (lh, tracking);
    }
    let tracking = tracking.max(0.0);
    let lh = if line < 0.0 {
        LineHeight::NORMAL
    } else {
        let floor = if nowrap {
            size * 1.15
        } else if size >= 28.0 {
            size * 1.25
        } else {
            size * 1.40
        };
        LineHeight::Absolute(line.max(floor))
    };
    (lh, tracking)
}

/// Calls `f` with `rich`'s spans and boxes as og-text takes them, mapping
/// raw byte offsets into `shaped_text` byte offsets when `map` is non-empty,
/// and scaling span metrics by `scale` (`1.0` at base size, `< 1.0` under `text-fit`).
fn with_rich<R>(
    drawn: &str,
    rich: &Rich,
    map: &[(u32, u32)],
    scale: f32,
    f: impl FnOnce(&[Span<'_>], &[Inline]) -> R,
) -> R {
    if rich.spans.is_empty() && rich.boxes.is_empty() {
        return f(&[], &[]);
    }
    let map_off = |raw: u32| map_raw_to_shaped(map, raw as usize);
    let names: Vec<Option<std::sync::Arc<str>>> = rich
        .spans
        .iter()
        .map(|s| s.run.family.map(|f| f.name()))
        .collect();
    let spans: Vec<Span<'_>> = rich
        .spans
        .iter()
        .zip(&names)
        .map(|(s, name)| {
            let start = map_off(s.start);
            let end = map_off(s.end);
            let slice = drawn.get(start..end).unwrap_or("");
            let size = s.run.size * scale;
            let line = if s.run.line >= 0.0 {
                s.run.line * scale
            } else {
                s.run.line
            };
            let tracking = s.run.tracking * scale;
            let (line_height, letter_spacing) =
                cjk_metrics(size, line, tracking, s.run.nowrap, has_cjk(slice));
            Span {
                start,
                end,
                family: name.as_deref().unwrap_or(SANS),
                size,
                weight: f32::from(s.run.weight),
                italic: s.run.italic,
                letter_spacing,
                line_height,
                ink: s.ink,
            }
        })
        .collect();
    let boxes: Vec<Inline> = rich
        .boxes
        .iter()
        .map(|b| Inline {
            at: map_off(b.at),
            width: b.w,
            height: b.h,
            id: u64::from(b.id),
        })
        .collect();
    f(&spans, &boxes)
}

fn map_raw_to_shaped(map: &[(u32, u32)], raw: usize) -> usize {
    if map.is_empty() {
        return raw;
    }
    let key = raw as u32;
    match map.binary_search_by_key(&key, |&(r, _)| r) {
        Ok(i) => map[i].1 as usize,
        Err(0) => 0,
        Err(i) => map[i - 1].1 as usize,
    }
}

fn map_shaped_to_raw(map: &[(u32, u32)], shaped: usize) -> usize {
    if map.is_empty() {
        return shaped;
    }
    let key = shaped as u32;
    match map.binary_search_by_key(&key, |&(_, s)| s) {
        Ok(i) => map[i].0 as usize,
        Err(0) => 0,
        Err(i) => map[i - 1].0 as usize,
    }
}

/// One text leaf: its layout and its quads.
#[derive(Default)]
pub struct Leaf {
    /// What the layout was shaped from (raw text before `text-transform`).
    pub text: String,
    /// Transformed text actually shaped when `run.transform != 0` (empty when identity).
    shaped_text: String,
    /// Char-boundary `(raw_byte, shaped_byte)` pairs populated only when
    /// `apply_transform` changed UTF-8 byte lengths (e.g. `ß` -> `SS`, `ﬁ` -> `FI`).
    raw_to_shaped: Vec<(u32, u32)>,
    run: Option<Run>,
    /// Effective font size after `text-fit` auto-shrink (`0.0` = use `run.size`).
    fitted_size: f32,
    /// Ratio `fitted_size / run.size` currently shaped in `layout` (`1.0` = unshrunk).
    fitted_scale: f32,
    /// The collection's and the writing's revisions it was shaped at.
    shaped: (u64, u64),
    layout: Text,
    /// The width the lines are broken at ([`Avail::key`]) and whether
    /// with the ellipsis; `None` after a shape.
    broken: Option<(u64, bool)>,
    painted: Option<Painted>,
    /// Its styled runs and inline boxes, when it is a paragraph's.
    rich: Rich,
    /// Its glyph quads from the leaf's top left (clip and colour set as
    /// they are copied): the fill, the outline under it and the shadow
    /// under both.
    pub fill: Vec<PaintQuad>,
    /// Each fill quad's ink ([`RichSpan::ink`]; 0 the leaf's own).
    pub fill_ink: Vec<u16>,
    /// Each fill quad's Unicode scalar character index in the laid-out text.
    pub fill_char: Vec<u32>,
    /// The stretches of each line in one ink (og-text's `Text::inks`): a
    /// span's decoration lines lie along them.
    pub inks: Vec<(u16, [f32; 3])>,
    /// Its inline boxes as painted: id and rectangle from its top left.
    pub boxes: Vec<(u32, [f32; 4])>,
    /// Inline box id -> Unicode scalar character index in the laid-out text.
    pub box_chars: Vec<(u32, u32)>,
    /// Total Unicode scalar characters in the laid-out text.
    pub total_chars: u32,
    pub stroke: Vec<PaintQuad>,
    /// `(char_index, span_ink)` parallel to `stroke`.
    pub stroke_meta: Vec<(u32, u16)>,
    /// Secondary outer outline quads painted behind `stroke`.
    pub outer_stroke: Vec<PaintQuad>,
    /// `(char_index, span_ink)` parallel to `outer_stroke`.
    pub outer_stroke_meta: Vec<(u32, u16)>,
    /// One list per blur of [`Look::blurs`], in its order.
    pub shadow: Vec<Vec<PaintQuad>>,
    /// `(char_index, span_ink)` parallel to each `shadow[j]`.
    pub shadow_meta: Vec<Vec<(u32, u16)>>,
    /// The atlas plots the quads read, and how many times each had been
    /// emptied when they were made ([`Atlas::emptied`]).
    plots: Vec<u32>,
    emptied: Vec<u32>,
    /// A glyph found no room in the atlas this frame: painted again next.
    pub incomplete: bool,
    /// Whether a colour glyph whose raster takes the ink is among them
    /// (its quads follow the ink).
    inked: bool,
    /// Each line's start x, baseline and width, for its decoration.
    pub lines: Vec<[f32; 3]>,
    /// The lines' texts as laid out, each ended by `\n`: what the probe's
    /// dump checks for a word broken where UAX #14 has no break.
    pub line_text: String,
    decorations: Option<Decorations>,
}

/// Applies CSS `text-transform` (`1` uppercase, `2` lowercase, `3` capitalize)
/// into `out`; returns `true` if `out` was populated (non-identity).
pub(crate) fn apply_transform(text: &str, mode: u8, out: &mut String) -> bool {
    let mut unused = Vec::new();
    apply_transform_mapped(text, mode, out, &mut unused)
}

/// Applies CSS `text-transform` into `out` and records `(raw_byte, shaped_byte)`
/// pairs in `map` whenever any character changes UTF-8 byte length.
fn apply_transform_mapped(
    text: &str,
    mode: u8,
    out: &mut String,
    map: &mut Vec<(u32, u32)>,
) -> bool {
    out.clear();
    map.clear();
    let mut diverged = false;
    match mode {
        1 => {
            out.reserve(text.len());
            for (raw_idx, c) in text.char_indices() {
                let shaped_idx = out.len();
                if raw_idx != shaped_idx {
                    diverged = true;
                }
                map.push((raw_idx as u32, shaped_idx as u32));
                for u in c.to_uppercase() {
                    out.push(u);
                }
            }
        }
        2 => {
            out.reserve(text.len());
            for (raw_idx, c) in text.char_indices() {
                let shaped_idx = out.len();
                if raw_idx != shaped_idx {
                    diverged = true;
                }
                map.push((raw_idx as u32, shaped_idx as u32));
                for l in c.to_lowercase() {
                    out.push(l);
                }
            }
        }
        3 => {
            out.reserve(text.len());
            let mut start = true;
            for (raw_idx, c) in text.char_indices() {
                let shaped_idx = out.len();
                if raw_idx != shaped_idx {
                    diverged = true;
                }
                map.push((raw_idx as u32, shaped_idx as u32));
                if c.is_alphanumeric() {
                    if start {
                        for u in c.to_uppercase() {
                            out.push(u);
                        }
                        start = false;
                    } else {
                        out.push(c);
                    }
                } else {
                    out.push(c);
                    start = true;
                }
            }
        }
        _ => return false,
    }
    if text.len() != out.len() {
        diverged = true;
    }
    if diverged {
        map.push((text.len() as u32, out.len() as u32));
    } else {
        map.clear();
    }
    true
}

impl Leaf {
    /// The text passed to Parley (transformed when `text-transform` is active).
    fn drawn_str(&self) -> &str {
        if self.shaped_text.is_empty() {
            &self.text
        } else {
            &self.shaped_text
        }
    }

    /// The font size it was laid out at, CSS px.
    pub fn size(&self) -> f32 {
        if self.fitted_size > 0.0 {
            self.fitted_size
        } else {
            self.run.map_or(0.0, |r| r.size)
        }
    }

    pub fn broken_words(&self) -> Vec<String> {
        broken_words(self.drawn_str(), &self.line_text, |at| {
            self.layout.is_discretionary_break(at)
        })
    }

    pub fn selection(&self, range: std::ops::Range<usize>, f: impl FnMut([f32; 4])) {
        let start = map_raw_to_shaped(&self.raw_to_shaped, range.start);
        let end = map_raw_to_shaped(&self.raw_to_shaped, range.end);
        self.layout.selection(start..end, f);
    }

    /// The caret offset (a byte of its raw text) nearest (x, y) from
    /// its left and top, the word there, and the offset `lines` lines from
    /// `at` (og-text's [`Text::hit`], [`Text::word_at`], [`Text::line_step`]).
    pub fn hit(&self, x: f32, y: f32) -> usize {
        map_shaped_to_raw(&self.raw_to_shaped, self.layout.hit(x, y))
    }
    /// Its widest line, CSS px.
    pub fn width(&self) -> f32 {
        self.layout.width()
    }
    /// Its laid-out height, CSS px.
    pub fn height(&self) -> f32 {
        self.layout.height()
    }
    pub fn word_at(&self, x: f32, y: f32) -> std::ops::Range<usize> {
        let r = self.layout.word_at(x, y);
        map_shaped_to_raw(&self.raw_to_shaped, r.start)
            ..map_shaped_to_raw(&self.raw_to_shaped, r.end)
    }
    /// The text it laid out: its text, or that cut to an ellipsis.
    pub fn laid(&self) -> &str {
        self.layout.laid(self.drawn_str())
    }
    /// Whether the last line break truncated this leaf with an ellipsis.
    pub fn is_truncated(&self) -> bool {
        self.layout.is_truncated()
    }
    pub fn line_step(&self, at: usize, lines: isize) -> usize {
        let shaped_at = map_raw_to_shaped(&self.raw_to_shaped, at);
        map_shaped_to_raw(&self.raw_to_shaped, self.layout.line_step(shaped_at, lines))
    }
}

/// Cached empty-line height entry (for measuring `""` under `line-height: normal`
/// without mutating a leaf's text and thrashing reshapes).
type EmptyLineKey = (
    u64,
    u64,
    u32,
    Option<nsh_tailwind::style::FontFamily>,
    u16,
    bool,
);

/// Maximum UTF-8 byte length eligible for the cross-leaf [`ShortShapeCache`].
const SHORT_SHAPE_MAX_BYTES: usize = 32;
/// Bounded 512-slot LRU capacity for [`ShortShapeCache`].
const SHORT_SHAPE_CAP: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct ShortShapeKey {
    font_rev: u64,
    writing_rev: u64,
    size_bits: u32,
    tracking_bits: u32,
    line_bits: u32,
    weight: u16,
    clamp: u16,
    family: Option<nsh_tailwind::style::FontFamily>,
    flags: u32,
    text_len: u8,
    text: [u8; SHORT_SHAPE_MAX_BYTES],
}

impl ShortShapeKey {
    fn new(font_rev: u64, writing_rev: u64, run: &Run, text: &str) -> Self {
        let flags = u32::from(run.nowrap)
            | (u32::from(run.italic) << 1)
            | (u32::from(run.ellipsis) << 2)
            | (u32::from(run.field) << 3)
            | (u32::from(run.variant) << 4)
            | (u32::from(run.wrap) << 12)
            | (u32::from(run.align) << 16)
            | (u32::from(run.hyphens as u8) << 20);
        let bytes = text.as_bytes();
        let len = bytes.len().min(SHORT_SHAPE_MAX_BYTES);
        let mut buf = [0u8; SHORT_SHAPE_MAX_BYTES];
        buf[..len].copy_from_slice(&bytes[..len]);
        Self {
            font_rev,
            writing_rev,
            size_bits: run.size.to_bits(),
            tracking_bits: run.tracking.to_bits(),
            line_bits: run.line.to_bits(),
            weight: run.weight,
            clamp: run.clamp,
            family: run.family,
            flags,
            text_len: len as u8,
            text: buf,
        }
    }

    fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = rustc_hash::FxHasher::default();
        self.hash(&mut h);
        h.finish().max(1)
    }
}

/// 512-entry 2-hit-admitted LRU shaping cache shared across short single-run text leaves
/// (repeated health readouts, currency counters, button labels, keycap prompts).
/// One-shot unique numbers never allocate or thrash the cache.
struct ShortShapeCache {
    entries: rustc_hash::FxHashMap<ShortShapeKey, (Text, u64)>,
    seen: [u64; 256],
    clock: u64,
    hits: u64,
    misses: u64,
}

impl Default for ShortShapeCache {
    fn default() -> Self {
        Self {
            entries: rustc_hash::FxHashMap::default(),
            seen: [0u64; 256],
            clock: 0,
            hits: 0,
            misses: 0,
        }
    }
}

impl ShortShapeCache {
    fn get(&mut self, key: &ShortShapeKey) -> Option<&Text> {
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        if let Some(slot) = self.entries.get_mut(key) {
            slot.1 = tick;
            self.hits = self.hits.wrapping_add(1);
            return Some(&slot.0);
        }
        self.misses = self.misses.wrapping_add(1);
        None
    }

    /// Admits `key` into the cache only on its second sighting (zero heap allocations
    /// for one-shot strings like monotonically increasing damage numbers).
    fn insert_if_repeated(&mut self, key: ShortShapeKey, layout: &Text) {
        let fp = key.fingerprint();
        let slot = &mut self.seen[(fp as usize) & 255];
        if *slot != fp {
            *slot = fp;
            return;
        }
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        if self.entries.len() >= SHORT_SHAPE_CAP
            && !self.entries.contains_key(&key)
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, t))| *t)
                .map(|(&k, _)| k)
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(key, (layout.clone(), tick));
    }
}

/// Every text leaf's layout, by arena node.
pub struct Texts {
    leaves: Vec<Option<Box<Leaf>>>,
    /// Freed nodes' leaves, which new leaves take with their buffers' room
    /// (a HUD's spawning numbers shape and paint into kept vectors). Boxed
    /// as `leaves` holds them, so a leaf moves between the two unallocated.
    #[allow(clippy::vec_box)]
    spare: Vec<Box<Leaf>>,
    strikes: Strikes,
    /// Every field a text wants is made as it paints, none left for the
    /// frames after ([`crate::tree::Tree::settle`]).
    pub(crate) whole: bool,
    /// The paragraph direction and the locale (BCP 47) texts are laid out
    /// in, and a count of their changes.
    direction: Direction,
    locale: String,
    writing: u64,
    features: Vec<FontFeature>,
    /// Scratch layout + cache for measuring empty text height without mutating leaves.
    empty_scratch: Text,
    empty_cache: Option<(EmptyLineKey, f32)>,
    /// 512-entry LRU cache sharing shaped `Text` across identical short leaves.
    short_shapes: ShortShapeCache,
    /// Reused scratch map from UTF-8 byte offset -> Unicode scalar char index (non-ASCII only).
    byte_to_char: Vec<(u32, u32)>,
}

impl Default for Texts {
    fn default() -> Self {
        Texts {
            leaves: Vec::new(),
            spare: Vec::new(),
            // The tree's frames end at the atlas (`Atlas::advance`), and a
            // leaf missing a field paints again the next one.
            strikes: Strikes::new(),
            whole: false,
            direction: Direction::Ltr,
            locale: String::new(),
            writing: 0,
            features: Vec::new(),
            empty_scratch: Text::default(),
            empty_cache: None,
            short_shapes: ShortShapeCache::default(),
            byte_to_char: Vec::new(),
        }
    }
}

/// `run`'s CSS style over `family` (its list) and `features`.
fn style<'a>(
    run: &Run,
    family: &'a str,
    features: &'a [FontFeature],
    direction: Direction,
    locale: &'a str,
    ellipsis: bool,
    is_cjk: bool,
) -> Style<'a> {
    let (line_height, letter_spacing) =
        cjk_metrics(run.size, run.line, run.tracking, run.nowrap, is_cjk);
    Style {
        family,
        size: run.size,
        weight: f32::from(run.weight),
        italic: run.italic,
        letter_spacing,
        line_height,
        features,
        locale: (!locale.is_empty()).then_some(locale),
        direction,
        white_space: match run.whitespace {
            1 => og_text::layout::WhiteSpaceCollapse::Collapse,
            2 | 3 => og_text::layout::WhiteSpaceCollapse::Preserve,
            4 | 0 => og_text::layout::WhiteSpaceCollapse::PreserveBreaks,
            _ => og_text::layout::WhiteSpaceCollapse::PreserveBreaks,
        },
        wrap: !run.nowrap,
        hyphens: run.hyphens,
        overflow_wrap: match (run.wrap, run.word_break) {
            (2, _) | (0, 1) => OverflowWrap::Anywhere,
            (1, _) => OverflowWrap::BreakWord,
            _ => OverflowWrap::Normal,
        },
        keep_all: run.word_break == 2,
        align: match run.align {
            1 => Alignment::Center,
            2 => Alignment::Right,
            3 => Alignment::Left,
            4 => Alignment::Justify,
            5 => Alignment::End,
            _ => Alignment::Start,
        },
        ellipsis,
        max_lines: run.clamp,
        trim: if run.trim {
            og_text::layout::Trim {
                start: Some(og_text::layout::Over::Cap),
                end: Some(og_text::layout::Under::Alphabetic),
            }
        } else {
            og_text::layout::Trim::default()
        },
        vertical: run.vertical,
        ..Default::default()
    }
}

/// NSH's `font-variant` bits as OpenType features.
fn features_of(variant: u8, out: &mut Vec<FontFeature>) {
    use nsh_tailwind::style::FontVariant as V;
    out.clear();
    for (bit, tag) in [
        (V::SMALL_CAPS, b"smcp"),
        (V::OLDSTYLE_NUMS, b"onum"),
        (V::LINING_NUMS, b"lnum"),
        (V::TABULAR_NUMS, b"tnum"),
        (V::PROPORTIONAL_NUMS, b"pnum"),
    ] {
        if variant & bit != 0 {
            out.push(feature(tag, 1));
        }
    }
}

/// Forwards per-span `font-variant-*` (numeric features), `overflow-wrap`,
/// and `hyphens` into the paragraph's effective `Run` when spans declare them
/// over a default root `Run`.
fn effective_rich_run(root: &Run, rich: &Rich) -> Run {
    if rich.spans.is_empty() {
        return *root;
    }
    let mut out = *root;
    use nsh_tailwind::style::FontVariant as V;
    let numeric_mask = V::TABULAR_NUMS | V::LINING_NUMS | V::OLDSTYLE_NUMS | V::PROPORTIONAL_NUMS;
    let all_small_caps = rich
        .spans
        .iter()
        .all(|s| s.run.variant & V::SMALL_CAPS != 0);
    if all_small_caps {
        out.variant |= V::SMALL_CAPS;
    }
    for s in &rich.spans {
        out.variant |= s.run.variant & numeric_mask;
        out.wrap = out.wrap.max(s.run.wrap);
        if s.run.hyphens == og_text::layout::Hyphens::Auto
            && out.hyphens == og_text::layout::Hyphens::Manual
        {
            out.hyphens = og_text::layout::Hyphens::Auto;
        }
    }
    out
}

/// The theme's sans, what a text with no `font-family` runs in.
const SANS: &str = "sans-serif";

impl Texts {
    /// The paragraph direction and locale every text is laid out in from
    /// now on: whether they changed (every leaf then measures again).
    pub fn set_writing(&mut self, direction: Direction, locale: &str) -> bool {
        if self.direction == direction && self.locale == locale {
            return false;
        }
        self.direction = direction;
        self.locale.clear();
        self.locale.push_str(locale);
        self.writing += 1;
        true
    }

    /// A leaf's layout as paint left it.
    pub fn leaf(&self, id: Id) -> Option<&Leaf> {
        self.leaves.get(id as usize)?.as_deref()
    }

    /// Leaf `id`'s node is freed: its leaf goes to the spare ones, shaped
    /// and painted again by the next leaf that takes it.
    pub fn release(&mut self, id: Id) {
        if let Some(mut leaf) = self.leaves.get_mut(id as usize).and_then(Option::take) {
            leaf.run = None;
            leaf.fitted_size = 0.0;
            leaf.fitted_scale = 1.0;
            leaf.painted = None;
            leaf.rich = Rich::default();
            self.spare.push(leaf);
        }
    }

    /// The currently configured `[w, h]` of inline box `box_id` on leaf `id`, if present.
    pub fn rich_box_size(&self, id: Id, box_id: u32) -> Option<[f32; 2]> {
        let leaf = self.leaf(id)?;
        leaf.rich
            .boxes
            .iter()
            .find(|b| b.id == box_id)
            .map(|b| [b.w, b.h])
    }

    /// Sets leaf `id`'s styled runs and inline boxes (none: one style):
    /// whether they changed, when it is shaped again.
    pub fn set_rich(&mut self, id: Id, rich: &Rich) -> bool {
        if self.leaves.len() <= id as usize {
            self.leaves.resize_with(id as usize + 1, || None);
        }
        let spare = &mut self.spare;
        let leaf = self.leaves[id as usize].get_or_insert_with(|| spare.pop().unwrap_or_default());
        if leaf.rich == *rich {
            return false;
        }
        leaf.rich.clone_from(rich);
        leaf.run = None;
        true
    }

    /// Leaf `id` shaped from `text` and `run`, and its style's parts.
    fn shaped(&mut self, fonts: &mut Collection, id: Id, text: &str, run: &Run) -> &mut Leaf {
        if self.leaves.len() <= id as usize {
            self.leaves.resize_with(id as usize + 1, || None);
        }
        let spare = &mut self.spare;
        let leaf = self.leaves[id as usize].get_or_insert_with(|| spare.pop().unwrap_or_default());
        let at = (fonts.revision(), self.writing);
        if leaf.run != Some(*run) || leaf.shaped != at || *leaf.text != *text {
            leaf.text.clear();
            leaf.text.push_str(text);
            // Rich paragraphs already transform each span with its own
            // `text-transform` in `para::gather`; single-run leaves apply
            // `run.transform` here with UTF-8 byte-offset mapping.
            if leaf.rich.spans.is_empty() {
                apply_transform_mapped(
                    text,
                    run.transform,
                    &mut leaf.shaped_text,
                    &mut leaf.raw_to_shaped,
                );
            } else {
                leaf.shaped_text.clear();
                leaf.raw_to_shaped.clear();
            }
            leaf.run = Some(*run);
            leaf.fitted_size = run.size;
            leaf.fitted_scale = 1.0;
            leaf.shaped = at;
            let short_eligible = text.len() <= SHORT_SHAPE_MAX_BYTES
                && leaf.rich.spans.is_empty()
                && leaf.rich.boxes.is_empty()
                && !run.vertical
                && run.fit_min == 0.0
                && run.transform == 0;
            let short_key = short_eligible.then(|| ShortShapeKey::new(at.0, at.1, run, text));
            let cache_hit = if let Some(ref key) = short_key
                && let Some(cached) = self.short_shapes.get(key)
            {
                leaf.layout.clone_from(cached);
                true
            } else {
                false
            };
            if !cache_hit {
                let eff_run = effective_rich_run(run, &leaf.rich);
                let family = eff_run.family.map(|f| f.name());
                features_of(eff_run.variant, &mut self.features);
                let drawn: &str = if leaf.shaped_text.is_empty() {
                    &leaf.text
                } else {
                    &leaf.shaped_text
                };
                let s = style(
                    &eff_run,
                    family.as_deref().unwrap_or(SANS),
                    &self.features,
                    self.direction,
                    &self.locale,
                    false,
                    has_cjk(drawn),
                );
                let layout = &mut leaf.layout;
                let map = &leaf.raw_to_shaped;
                with_rich(drawn, &leaf.rich, map, 1.0, |spans, boxes| {
                    layout.shape(fonts, drawn, &Style { spans, boxes, ..s })
                });
                if let Some(key) = short_key {
                    self.short_shapes.insert_if_repeated(key, &leaf.layout);
                }
            }
            leaf.broken = None;
            leaf.painted = None;
            leaf.decorations = None;
        }
        leaf
    }

    /// Breaks leaf `id`'s lines at `avail` (with the ellipsis or not)
    /// unless they are. When `run.fit_min > 0.0`, binary-searches down to
    /// `run.fit_min` so overflowing badges, buttons, and titles shrink to fit.
    fn broken(
        &mut self,
        fonts: &mut Collection,
        id: Id,
        text: &str,
        run: &Run,
        avail: Avail,
        ellipsis: bool,
    ) -> &mut Leaf {
        self.shaped(fonts, id, text, run);
        let (direction, writing) = (self.direction, &self.locale);
        let leaf = self.leaves[id as usize].as_deref_mut().expect("shaped");
        let key = (avail.key(), ellipsis);
        if leaf.broken != Some(key) {
            let eff_run = effective_rich_run(run, &leaf.rich);
            let family = eff_run.family.map(|f| f.name());
            let fam_str = family.as_deref().unwrap_or(SANS);
            features_of(eff_run.variant, &mut self.features);
            let drawn: &str = if leaf.shaped_text.is_empty() {
                &leaf.text
            } else {
                &leaf.shaped_text
            };
            let is_cjk = has_cjk(drawn);
            let map = &leaf.raw_to_shaped;
            let rich = &leaf.rich;
            let layout = &mut leaf.layout;
            let features = &self.features;
            let scaled_run = |ratio: f32| Run {
                size: eff_run.size * ratio,
                tracking: eff_run.tracking * ratio,
                line: if eff_run.line >= 0.0 {
                    eff_run.line * ratio
                } else {
                    eff_run.line
                },
                ..eff_run
            };
            let can_fit = run.fit_min > 0.0
                && run.fit_min + 0.05 < run.size
                && !run.vertical
                && !drawn.is_empty();
            let fit_bounds = match avail {
                Avail::Width(w) if w > 0.0 => Some((w, 0.0)),
                Avail::Box(w, h) if w > 0.0 => Some((w, h.max(0.0))),
                _ => None,
            };
            let same_fit_box = leaf.broken.is_some_and(|(prev, _)| {
                prev == avail.key()
                    || matches!(fit_bounds, Some((w, h)) if (prev as u32) == w.to_bits() && (h <= 0.0 || layout.height() <= h + taffy::LAYOUT_SLACK))
            });
            if same_fit_box
                && can_fit
                && let Some((w, _)) = fit_bounds
            {
                // Width (and height ceiling, if any) unchanged (e.g. `measure` -> `paint`
                // flipping `ellipsis`): reuse the existing fitted shaping and only re-break lines.
                let ratio = leaf.fitted_scale.clamp(0.05, 1.0);
                let sr = scaled_run(ratio);
                let s = style(&sr, fam_str, features, direction, writing, ellipsis, is_cjk);
                let target_w = w + taffy::LAYOUT_SLACK;
                with_rich(drawn, rich, map, ratio, |spans, boxes| {
                    layout.break_at(fonts, drawn, &Style { spans, boxes, ..s }, Some(target_w));
                });
            } else if can_fit && let Some((w, max_h)) = fit_bounds {
                // Restore unshrunk shaping before probing base size at a new width/height.
                if (leaf.fitted_scale - 1.0).abs() > 1e-4 {
                    let s0 = style(
                        &eff_run, fam_str, features, direction, writing, false, is_cjk,
                    );
                    with_rich(drawn, rich, map, 1.0, |spans, boxes| {
                        layout.shape(fonts, drawn, &Style { spans, boxes, ..s0 })
                    });
                    leaf.fitted_scale = 1.0;
                    leaf.fitted_size = run.size;
                    leaf.decorations = None;
                }
                let target_w = w + taffy::LAYOUT_SLACK;
                let target_h = if max_h > 0.0 {
                    max_h + taffy::LAYOUT_SLACK
                } else {
                    0.0
                };
                let mut shaped_ratio = 1.0f32;
                let mut probe = |layout: &mut Text, ratio: f32| -> (bool, f32, f32, u16) {
                    let sr = scaled_run(ratio);
                    let probe_run = Run { clamp: 0, ..sr };
                    let s = style(
                        &probe_run, fam_str, features, direction, writing, false, is_cjk,
                    );
                    let need_shape = (ratio - shaped_ratio).abs() > 1e-4;
                    with_rich(drawn, rich, map, ratio, |spans, boxes| {
                        let st = Style { spans, boxes, ..s };
                        if need_shape {
                            layout.shape(fonts, drawn, &st);
                        }
                        layout.break_at(fonts, drawn, &st, Some(target_w));
                    });
                    if need_shape {
                        shaped_ratio = ratio;
                    }
                    let lw = layout.width();
                    let lh = layout.height();
                    let mut lines = 0u16;
                    if eff_run.clamp > 0 {
                        layout.lines(|_, _| lines = lines.saturating_add(1));
                    }
                    let fits = lw <= target_w
                        && (target_h <= 0.0 || lh <= target_h)
                        && (eff_run.clamp == 0 || lines <= eff_run.clamp);
                    (fits, lw, lh, lines)
                };
                let (fits0, w0, h0, lines0) = probe(layout, 1.0);
                if fits0 {
                    // Base size already fits; apply caller's clamp/ellipsis settings cleanly.
                    if ellipsis || eff_run.clamp > 0 {
                        let s = style(
                            &eff_run, fam_str, features, direction, writing, ellipsis, is_cjk,
                        );
                        with_rich(drawn, rich, map, 1.0, |spans, boxes| {
                            layout.break_at(
                                fonts,
                                drawn,
                                &Style { spans, boxes, ..s },
                                Some(target_w),
                            )
                        });
                    }
                } else {
                    let mut lo = run.fit_min.max(1.0);
                    let mut hi = run.size;
                    let w_ratio = if w0 > target_w { target_w / w0 } else { 1.0 };
                    let h_ratio = if target_h > 0.0 && h0 > target_h {
                        (target_h / h0).sqrt()
                    } else {
                        1.0
                    };
                    let l_ratio = if eff_run.clamp > 0 && lines0 > eff_run.clamp {
                        (f32::from(eff_run.clamp) / f32::from(lines0)).sqrt()
                    } else {
                        1.0
                    };
                    let est = (run.size * w_ratio.min(h_ratio).min(l_ratio)).clamp(lo, hi);
                    let mut done = false;
                    let width_tight =
                        |lw: f32| eff_run.clamp == 0 && target_h <= 0.0 && lw >= target_w * 0.97;
                    if est <= lo + 0.25 {
                        let (fits, lw, _, _) = probe(layout, lo / run.size);
                        if !fits || width_tight(lw) {
                            done = true;
                        } else {
                            let up = (lo * 1.15).min(hi);
                            if up < hi - 0.25 {
                                let (uf, _, _, _) = probe(layout, up / run.size);
                                if uf {
                                    lo = up;
                                } else {
                                    hi = up;
                                }
                            }
                        }
                    } else if est < hi - 0.25 {
                        let (fits, lw, _, _) = probe(layout, est / run.size);
                        if fits {
                            lo = est;
                            if width_tight(lw) {
                                done = true;
                            } else {
                                let up = (est * 1.12).min(hi);
                                if up < hi - 0.25 {
                                    let (uf, _, _, _) = probe(layout, up / run.size);
                                    if uf {
                                        lo = up;
                                    } else {
                                        hi = up;
                                    }
                                }
                            }
                        } else {
                            hi = est;
                            if eff_run.clamp == 0 && target_h <= 0.0 && lw > target_w {
                                let est2 = (est * (target_w / lw) * 0.99).clamp(lo, hi);
                                if est2 > lo + 0.1 && est2 < hi - 0.25 {
                                    let (f2, lw2, _, _) = probe(layout, est2 / run.size);
                                    if f2 {
                                        lo = est2;
                                        if lw2 >= target_w * 0.97 {
                                            done = true;
                                        }
                                    } else {
                                        hi = est2;
                                    }
                                }
                            } else {
                                let dn = (est * 0.88).max(lo);
                                if dn > lo + 0.25 {
                                    let (df, _, _, _) = probe(layout, dn / run.size);
                                    if df {
                                        lo = dn;
                                    } else {
                                        hi = dn;
                                    }
                                }
                            }
                        }
                    }
                    if !done {
                        for _ in 0..4 {
                            if hi - lo <= 0.35 {
                                break;
                            }
                            let mid = 0.5 * (lo + hi);
                            let (fits, mw, _, _) = probe(layout, mid / run.size);
                            if fits {
                                lo = mid;
                                if width_tight(mw) {
                                    break;
                                }
                            } else {
                                hi = mid;
                            }
                        }
                    }
                    let ratio = (lo / run.size).clamp(0.05, 1.0);
                    let need_shape = (shaped_ratio - ratio).abs() > 1e-4;
                    if need_shape || ellipsis || eff_run.clamp > 0 {
                        let sr = scaled_run(ratio);
                        let s = style(&sr, fam_str, features, direction, writing, ellipsis, is_cjk);
                        with_rich(drawn, rich, map, ratio, |spans, boxes| {
                            let st = Style { spans, boxes, ..s };
                            if need_shape {
                                layout.shape(fonts, drawn, &st);
                            }
                            layout.break_at(fonts, drawn, &st, Some(target_w));
                        });
                    }
                    leaf.fitted_scale = ratio;
                    leaf.fitted_size = lo;
                    leaf.decorations = None;
                }
            } else {
                // Restore unshrunk shaping if a prior break had shrunk this leaf.
                if (leaf.fitted_scale - 1.0).abs() > 1e-4 {
                    let s0 = style(
                        &eff_run, fam_str, features, direction, writing, false, is_cjk,
                    );
                    with_rich(drawn, rich, map, 1.0, |spans, boxes| {
                        layout.shape(fonts, drawn, &Style { spans, boxes, ..s0 })
                    });
                    leaf.fitted_scale = 1.0;
                    leaf.fitted_size = run.size;
                    leaf.decorations = None;
                }
                let s = style(
                    &eff_run, fam_str, features, direction, writing, ellipsis, is_cjk,
                );
                let width = match avail {
                    Avail::Max => None,
                    Avail::Min => Some(layout.content_widths().0),
                    // A box is its text's measured width through layout's sums,
                    // which may lose a little: the text given that width back
                    // keeps its lines, as a flex line keeps its items.
                    Avail::Width(w) | Avail::Box(w, _) => Some(w + taffy::LAYOUT_SLACK),
                };
                with_rich(drawn, rich, map, 1.0, |spans, boxes| {
                    layout.break_at(fonts, drawn, &Style { spans, boxes, ..s }, width)
                });
            }
            leaf.broken = Some(key);
            leaf.painted = None;
        }
        leaf
    }

    /// The size of leaf `id`'s `text` run as `run`, at the width it may
    /// take (CSS Sizing 3 §4): its widest line and its line boxes. A
    /// text's `text-overflow` never sizes it.
    pub fn measure(
        &mut self,
        fonts: &mut Collection,
        id: Id,
        text: &str,
        run: &Run,
        avail: Avail,
    ) -> (f32, f32, f32) {
        // An empty text keeps a line, so an empty `Input` keeps its height:
        // its line height, or under `normal` what a space's line takes —
        // measured via `empty_scratch` without mutating `leaves[id]`.
        let boxed = self.leaf(id).is_some_and(|l| !l.rich.boxes.is_empty());
        if text.is_empty() && !boxed {
            if run.line >= 0.0 {
                return (0.0, run.line, f32::NAN);
            }
            let key: EmptyLineKey = (
                fonts.revision(),
                self.writing,
                run.size.to_bits(),
                run.family,
                run.weight,
                run.italic,
            );
            if let Some((cached, h)) = self.empty_cache
                && cached == key
            {
                return (0.0, h, f32::NAN);
            }
            let family = run.family.map(|f| f.name());
            let s = style(
                run,
                family.as_deref().unwrap_or(SANS),
                &[],
                self.direction,
                &self.locale,
                false,
                false,
            );
            self.empty_scratch.shape(fonts, " ", &s);
            self.empty_scratch.break_at(fonts, " ", &s, None);
            let h = self.empty_scratch.height();
            self.empty_cache = Some((key, h));
            return (0.0, h, f32::NAN);
        }
        // Under `text-fit`, measure Taffy's intrinsic `Avail::Min` probe on the
        // scratch layout at `fit_min` without clobbering the leaf's fitted scale
        // or invalidating its cached width layout.
        if !run.vertical
            && run.fit_min > 0.0
            && run.fit_min + 0.05 < run.size
            && matches!(avail, Avail::Min)
        {
            self.shaped(fonts, id, text, run);
            let leaf = self.leaves[id as usize].as_deref().expect("shaped");
            let drawn = leaf.drawn_str();
            if !drawn.is_empty() {
                let eff_run = effective_rich_run(run, &leaf.rich);
                let ratio = (run.fit_min / run.size).clamp(0.05, 1.0);
                let sr = Run {
                    size: eff_run.size * ratio,
                    tracking: eff_run.tracking * ratio,
                    line: if eff_run.line >= 0.0 {
                        eff_run.line * ratio
                    } else {
                        eff_run.line
                    },
                    ..eff_run
                };
                let family = eff_run.family.map(|f| f.name());
                let fam_str = family.as_deref().unwrap_or(SANS);
                features_of(eff_run.variant, &mut self.features);
                let s = style(
                    &sr,
                    fam_str,
                    &self.features,
                    self.direction,
                    &self.locale,
                    false,
                    has_cjk(drawn),
                );
                let scratch = &mut self.empty_scratch;
                with_rich(
                    drawn,
                    &leaf.rich,
                    &leaf.raw_to_shaped,
                    ratio,
                    |spans, boxes| {
                        let st = Style { spans, boxes, ..s };
                        scratch.shape(fonts, drawn, &st);
                        let min_w = scratch.content_widths().0;
                        scratch.break_at(fonts, drawn, &st, Some(min_w));
                    },
                );
                let width = scratch.content_widths().0.max(scratch.width());
                return (
                    width,
                    scratch.height(),
                    scratch.first_baseline().unwrap_or(f32::NAN),
                );
            }
        }
        let leaf = self.broken(fonts, id, text, run, avail, false);
        let width = match avail {
            Avail::Min if !run.vertical => leaf.layout.content_widths().0.max(leaf.layout.width()),
            _ => leaf.layout.width(),
        };
        (
            width,
            leaf.layout.height(),
            leaf.layout.first_baseline().unwrap_or(f32::NAN),
        )
    }

    /// Where the caret before byte `at` of leaf `id`'s raw text stands, as
    /// paint laid it out: x from the leaf's left, its top and its height.
    pub fn caret(&self, id: Id, at: usize) -> Option<[f32; 3]> {
        let leaf = self.leaf(id)?;
        let drawn = if leaf.shaped_text.is_empty() {
            &leaf.text
        } else {
            &leaf.shaped_text
        };
        let laid = leaf.layout.laid(drawn);
        let mut at = map_raw_to_shaped(&leaf.raw_to_shaped, at).min(laid.len());
        while !laid.is_char_boundary(at) {
            at -= 1;
        }
        Some(leaf.layout.caret(at))
    }

    /// Leaf `id`'s decoration lines, from its primary font.
    pub fn decorations(&mut self, fonts: &mut Collection, id: Id) -> Decorations {
        let (direction, locale) = (self.direction, &self.locale);
        let Some(leaf) = self
            .leaves
            .get_mut(id as usize)
            .and_then(Option::as_deref_mut)
        else {
            return Decorations::default();
        };
        let Some(mut run) = leaf.run else {
            return Decorations::default();
        };
        if leaf.fitted_size > 0.0 {
            run.size = leaf.fitted_size;
        }
        *leaf.decorations.get_or_insert_with(|| {
            let family = run.family.map(|f| f.name());
            let s = style(
                &run,
                family.as_deref().unwrap_or(SANS),
                &[],
                direction,
                locale,
                false,
                false,
            );
            og_text::layout::decorations(fonts, &s)
        })
    }

    /// Leaf `id`'s skip-ink underline x-intervals on the line at baseline `base`
    /// (CSS px from leaf left), skipping CJK runs per CSS Text Decoration 4 §2.10.4.
    pub fn underline_gaps(
        &mut self,
        fonts: &Collection,
        id: Id,
        base: f32,
        top: f32,
        bottom: f32,
        gap: f32,
    ) -> Vec<(f32, f32)> {
        let Some(leaf) = self
            .leaves
            .get_mut(id as usize)
            .and_then(Option::as_deref_mut)
        else {
            return Vec::new();
        };
        let Leaf {
            layout,
            text,
            shaped_text,
            ..
        } = leaf;
        let drawn = if shaped_text.is_empty() {
            text.as_str()
        } else {
            shaped_text.as_str()
        };
        let cjk_laid = {
            let laid = layout.laid(drawn);
            has_cjk(laid).then(|| laid.to_owned())
        };
        let mut out: Vec<(f32, f32)> = Vec::new();
        layout.runs(fonts, |run| {
            if (run.baseline - base).abs() > 4.0 {
                return;
            }
            if let Some(laid) = &cjk_laid
                && !run.glyph_bytes.is_empty()
            {
                let min_b = run.glyph_bytes.iter().copied().min().unwrap_or(0) as usize;
                let max_b = run.glyph_bytes.iter().copied().max().unwrap_or(0) as usize;
                let end_b = laid
                    .get(max_b..)
                    .and_then(|s| s.chars().next())
                    .map_or(max_b, |c| (max_b + c.len_utf8()).min(laid.len()));
                if let Some(slice) = laid.get(min_b..end_b)
                    && has_cjk(slice)
                {
                    return;
                }
            }
            out.extend(og_text::ink::ink_gaps(fonts, &run, top, bottom, gap));
        });
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f32, f32)> = Vec::with_capacity(out.len());
        for (l, r) in out {
            match merged.last_mut() {
                Some(last) if l <= last.1 => last.1 = last.1.max(r),
                _ => merged.push((l, r)),
            }
        }
        merged
    }

    /// Leaf `id` laid out in a box `width` wide and its glyphs made into
    /// quads as `look` draws them, unless it holds them already. Marks the
    /// atlas plots its quads read used this frame. A character no face
    /// draws joins `missing` once.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        fonts: &mut Collection,
        atlas: &mut Atlas,
        id: Id,
        text: &str,
        run: &Run,
        avail: Avail,
        look: &Look,
        missing: &mut Vec<char>,
    ) -> &Leaf {
        self.broken(fonts, id, text, run, avail, run.ellipsis);
        let leaf = self.leaves[id as usize].as_deref_mut().expect("broken");
        let mut painted = Painted {
            width: avail.key(),
            look: *look,
            atlas: atlas.id(),
        };
        // Only a colour glyph that takes the ink has quads that follow it.
        if !leaf.inked
            && let Some(p) = &leaf.painted
        {
            painted.look.ink = p.look.ink;
        }
        if leaf.painted == Some(painted)
            && !leaf.incomplete
            && leaf
                .plots
                .iter()
                .zip(&leaf.emptied)
                .all(|(&p, &e)| atlas.emptied(p) == e)
        {
            for &plot in &leaf.plots {
                atlas.touch(plot);
            }
            return leaf;
        }
        painted.look.ink = look.ink;
        // Whether coverage stood in for this text's fields the last frame.
        let stood_in = leaf.incomplete && leaf.painted.is_some_and(|p| p.look.field);
        leaf.fill.clear();
        leaf.fill_ink.clear();
        leaf.fill_char.clear();
        leaf.inks.clear();
        leaf.boxes.clear();
        leaf.box_chars.clear();
        leaf.stroke.clear();
        leaf.stroke_meta.clear();
        leaf.outer_stroke.clear();
        leaf.outer_stroke_meta.clear();
        leaf.shadow.iter_mut().for_each(Vec::clear);
        leaf.shadow.resize_with(look.blurs().len(), Vec::new);
        leaf.shadow_meta.iter_mut().for_each(Vec::clear);
        leaf.shadow_meta.resize_with(look.blurs().len(), Vec::new);
        leaf.plots.clear();
        leaf.emptied.clear();
        leaf.lines.clear();
        leaf.line_text.clear();
        leaf.incomplete = false;
        leaf.inked = false;
        leaf.layout.inks(|ink, at| leaf.inks.push((ink, at)));
        leaf.layout.boxes(|id, at| leaf.boxes.push((id as u32, at)));
        let Leaf {
            layout,
            text: shaped,
            shaped_text,
            raw_to_shaped,
            rich,
            fill,
            fill_ink,
            fill_char,
            box_chars,
            total_chars,
            stroke,
            stroke_meta,
            outer_stroke,
            outer_stroke_meta,
            shadow,
            shadow_meta,
            plots,
            emptied,
            incomplete,
            inked,
            lines,
            line_text,
            ..
        } = leaf;
        let drawn = if shaped_text.is_empty() {
            shaped.as_str()
        } else {
            shaped_text.as_str()
        };
        let laid = layout.laid(drawn);
        // Map UTF-8 byte offsets in `laid` -> Unicode scalar character indices
        // (zero-alloc ASCII fast path; reused scratch buffer for UTF-8).
        let is_ascii = laid.is_ascii();
        let byte_to_char = &mut self.byte_to_char;
        byte_to_char.clear();
        let char_count = if is_ascii {
            laid.len() as u32
        } else {
            let mut n = 0u32;
            for (b, _) in laid.char_indices() {
                byte_to_char.push((b as u32, n));
                n += 1;
            }
            n
        };
        *total_chars = char_count;
        let char_of_byte = |byte: u32| -> u32 {
            if is_ascii {
                return byte.min(char_count);
            }
            match byte_to_char.binary_search_by_key(&byte, |&(b, _)| b) {
                Ok(i) => byte_to_char[i].1,
                Err(0) => 0,
                Err(i) => byte_to_char[i - 1].1,
            }
        };
        for b in &rich.boxes {
            let shaped_at = map_raw_to_shaped(raw_to_shaped, b.at as usize) as u32;
            let ci = if (shaped_at as usize) >= laid.len() {
                char_count
            } else {
                char_of_byte(shaped_at)
            };
            box_chars.push((b.id, ci));
        }
        layout.lines(|at, range| {
            lines.push(at);
            line_text.push_str(laid[range].trim_end_matches(['\n', '\r']));
            line_text.push('\n');
        });
        layout.missing(laid, |c| {
            if !missing.contains(&c) {
                missing.push(c);
            }
        });
        let scale = look.scale;
        let (strikes, whole) = (&mut self.strikes, self.whole);
        let fonts = &*fonts;
        layout.runs(fonts, |run| {
            let strike = strikes.strike_pixel(atlas, &run, scale, !look.field, look.pixel_grid);
            let field = (look.field || strike.size() > FIELD_OVER) && look.pixel_grid == 0;
            // A field not made yet draws its coverage for now, under the
            // transform as it is, unless that is a plot's worth: the text at
            // rest's own rasters, so the frame a text begins to scale makes
            // nothing the text at rest would not.
            let rest = (look.field && strike.size() <= FIELD_OVER)
                .then(|| strikes.strike_pixel(atlas, &run, scale, true, look.pixel_grid));
            let spread = match (rest, stood_in) {
                _ if whole => Spread::Now,
                (Some(_), true) => Spread::StoodIn,
                (Some(_), false) => Spread::Made,
                (None, _) => Spread::Missing,
            };
            // Field pixels to CSS px, and what a field's edge moves out by
            // for a bold the face lacks.
            let em = run.size / og_text::sdf::EM_PX;
            let bold = 0.5 * strike.embolden() / scale;
            let mut last_char = 0u32;
            for (gi, g) in run.glyphs.iter().enumerate() {
                let char_idx = if let Some(&byte) = run.glyph_bytes.get(gi) {
                    let ci = char_of_byte(byte);
                    last_char = ci;
                    ci
                } else {
                    last_char
                };
                // The pen on the device grid: snapped to integer pixel-font cells when
                // `pixel_grid > 0`, whole pixels at scale 1, or quarter-pixel bins above.
                let gx = if look.pixel_grid > 0 {
                    let sz = run.size.max(1.0);
                    og_text::glyphs::snap_to_grid(g.x / sz, u32::from(look.pixel_grid)) * sz
                } else {
                    g.x
                };
                let x = gx * scale;
                let (pen, bin) = if look.pixel_grid > 0 || (scale - 1.0).abs() < 1e-3 {
                    (x.round(), 0u8)
                } else {
                    let q = (x * 4.0 + 0.5).floor();
                    let pen = (q / 4.0).floor();
                    (pen, (q - pen * 4.0) as u8)
                };
                let base = (g.y * scale).round();
                let stroke_form = (look.stroke > 0.0).then_some(Form::Stroke(look.stroke * scale));
                let outer_stroke_form = (look.outer_stroke > 0.0)
                    .then_some(Form::Stroke((look.stroke + look.outer_stroke) * scale));
                let shadow_forms = look
                    .blurs()
                    .iter()
                    .enumerate()
                    .map(|(j, &r)| (Some(Form::Shadow(r.max(0.0) * scale)), 3 + j));
                let forms = [
                    (Some(Form::Fill), 0usize),
                    (stroke_form, 1),
                    (outer_stroke_form, 2),
                ]
                .into_iter()
                .chain(shadow_forms);
                for (form, list) in forms {
                    let Some(form) = form else { continue };
                    let use_color = field
                        && matches!(form, Form::Fill)
                        && strikes.is_color(fonts, &strike, g.id);
                    // Keep Coverage rasterization for synthetic italic glyphs up to FIELD_OVER
                    // because MTSDF fields omit shear and would snap italic text upright.
                    let use_field =
                        field && !use_color && !(run.skew.is_some() && strike.size() <= FIELD_OVER);
                    let raster = if use_field {
                        None
                    } else {
                        strikes.glyph(fonts, atlas, &strike, run.coords, g.id, bin, form, look.ink)
                    };
                    let field_slot = match raster {
                        Some(_) => None,
                        None => strikes.field(fonts, atlas, &strike, run.coords, g.id, spread),
                    };
                    let raster = match (raster, field_slot, &rest) {
                        (None, None, Some(rest)) => {
                            *incomplete = true;
                            strikes.glyph(fonts, atlas, rest, run.coords, g.id, bin, form, look.ink)
                        }
                        (r, ..) => r,
                    };
                    let slot: GlyphSlot;
                    let (rect, tier, p) = match raster {
                        Some((tier, s)) => {
                            slot = s;
                            *inked |= tier == GlyphTier::Color
                                && strikes.follows_ink(fonts, &strike, g.id);
                            let rect = [
                                (pen + f32::from(s.left)) / scale,
                                (base - f32::from(s.top)) / scale,
                                f32::from(s.width) / scale,
                                f32::from(s.height) / scale,
                            ];
                            (rect, tier, [0.0; 4])
                        }
                        // A text under a transform, a glyph too large for
                        // a plot: its distance field, grown and blurred in
                        // the shader.
                        None => match field_slot {
                            Some(s) => {
                                slot = s;
                                let rect = [
                                    gx + f32::from(s.left) * em,
                                    g.y - f32::from(s.top) * em,
                                    f32::from(s.width) * em,
                                    f32::from(s.height) * em,
                                ];
                                let (grow, blur) = match form {
                                    Form::Fill => (bold, 0.0),
                                    Form::Stroke(w) => (bold + 0.5 * (w / scale), 0.0),
                                    Form::Shadow(r) => (bold, r / scale),
                                };
                                // Expand MSDF/SDF draw quad in `ui_paint.wgsl` by
                                // `grow + 3σ` (`σ = 0.5 * blur`) + 1 device px AA
                                // so large strokes and neon glows never clip.
                                let pad = if grow > 0.0 || blur > 0.0 {
                                    grow + 1.5 * blur + 1.0 / scale
                                } else {
                                    0.0
                                };
                                let p = [grow, blur, og_text::sdf::RANGE, pad];
                                (rect, GlyphTier::Field, p)
                            }
                            None => {
                                *incomplete = true;
                                continue;
                            }
                        },
                    };
                    if slot.plot == NO_PLOT {
                        continue;
                    }
                    if !plots.contains(&slot.plot) {
                        plots.push(slot.plot);
                        emptied.push(atlas.emptied(slot.plot));
                    }
                    let (x0, y0) = (f32::from(slot.x), f32::from(slot.y));
                    let quad = PaintQuad {
                        rect,
                        clip: [0.0; 4],
                        color: [0.0; 4],
                        radius: [0.0; 4],
                        p,
                        kind: PaintKind::Raster as u32,
                        a: tier as u32,
                        b: u32::from(slot.page),
                        xf: 0,
                        uv: [
                            x0,
                            y0,
                            x0 + f32::from(slot.width),
                            y0 + f32::from(slot.height),
                        ],
                        wipe: [0.0; 4],
                        mask: 0,
                        filter: 0,
                        round: 0,
                        blend: 0,
                        alpha: 0,
                    };
                    match list {
                        0 => {
                            fill.push(quad);
                            fill_ink.push(run.ink);
                            fill_char.push(char_idx);
                        }
                        1 => {
                            stroke.push(quad);
                            stroke_meta.push((char_idx, run.ink));
                        }
                        2 => {
                            outer_stroke.push(quad);
                            outer_stroke_meta.push((char_idx, run.ink));
                        }
                        j => {
                            shadow[j - 3].push(quad);
                            shadow_meta[j - 3].push((char_idx, run.ink));
                        }
                    }
                }
            }
        });
        leaf.painted = Some(painted);
        leaf
    }

    /// The atlas plots leaf `id`'s quads read.
    pub fn plots(&self, id: Id) -> &[u32] {
        self.leaf(id).map_or(&[], |l| &l.plots)
    }
}

/// Where `lines` (each ended by `\n`, as `text` was laid out) start a
/// line inside a word: at a place UAX #14 gives no break opportunity and
/// no `\n` of `text` ends the line before. Each as `…end|start…` of the
/// two lines, a few characters of each.
pub fn broken_words(text: &str, lines: &str, discretionary: impl Fn(usize) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut parts = lines.split_terminator('\n');
    let Some(mut before) = parts.next() else {
        return out;
    };
    let mut breaks = None;
    let mut at = text.find(before).map_or(0, |i| i + before.len());
    for line in parts {
        let Some(start) = text[at..].find(line).map(|i| at + i) else {
            break;
        };
        if !line.is_empty() && !text[..start].ends_with('\n') {
            let opportunities: &Vec<usize> = breaks.get_or_insert_with(|| {
                og_i18n::segmenter::line(Default::default())
                    .segment_str(text)
                    .collect()
            });
            if !opportunities.contains(&start) && !discretionary(start) {
                let tail: String = {
                    let c: Vec<char> = before.chars().rev().take(12).collect();
                    c.into_iter().rev().collect()
                };
                let head: String = line.chars().take(12).collect();
                out.push(format!("{tail}|{head}"));
            }
        }
        at = start + line.len();
        before = line;
    }
    out
}
