//! An element's computed look (its record) and the parts it is made of:
//! what its classes set, folded in order, and what its text inherits.

use rune_taffy::CompactStyle;
use taffy::LengthPercentageAuto;

/// A linear RGBA colour.
pub type Rgba = [f32; 4];

/// The margins `space-x-*` and `space-y-*` give each of an element's
/// children but the last, under a child's own margin on that side: the
/// length and whether it is the left (x) or the top (y) one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spacing {
    pub x: Option<(LengthPercentageAuto, bool)>,
    pub y: Option<(LengthPercentageAuto, bool)>,
}

/// An element's text properties. Text inherits: a field its own rules do
/// not set (a bit clear in `set`) is its parent's, applied when the
/// element's record is applied, never matched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text {
    pub weight: u16,
    pub tracking_px: f32,
    pub tracking_em: f32,
    /// A multiple of the font size, or with `line_px` CSS px.
    pub line: f32,
    pub line_px: bool,
    pub nowrap: bool,
    /// `text-align`: 0 start, 1 center, 2 right, 3 left, 4 justify.
    pub align: u8,
    /// `text-overflow`: 1 an ellipsis where a line is cut, 0 none.
    pub overflow: u8,
    /// `-og-scroll`'s cycle and pause, ms.
    pub scroll: [f32; 2],
    /// 0 none, 1 uppercase, 2 lowercase, 3 capitalize.
    pub transform: u8,
    /// Where a line may break inside a word (`hyphens-*`): CSS's
    /// `manual` (soft hyphens only) unless set. The line breaker reads it.
    pub hyphens: nsh_tailwind::Hyphens,
    /// The most lines it shows (`line-clamp-*`), the last ending in an
    /// ellipsis when more follow; 0 all. Its text children take it.
    pub clamp: u16,
    /// Its `font-family` list (CSS, interned by NSH); `None`: the theme's
    /// sans.
    pub family: Option<nsh_tailwind::style::FontFamily>,
    pub italic: bool,
    /// `font-variant-*`: NSH's `FontVariant` bits.
    pub variant: u8,
    /// `overflow-wrap`: 0 normal, 1 break-word, 2 anywhere.
    pub wrap: u8,
    /// `word-break`: 0 normal, 1 break-all, 2 keep-all.
    pub word_break: u8,
    /// `white-space`: 0 normal, 1 nowrap, 2 pre, 3 pre-wrap, 4 pre-line.
    pub whitespace: u8,
    /// `select-text`: it can be selected and copied, read only.
    pub select: bool,
    /// `writing-vertical-rl`: its lines are columns, right to left.
    pub vertical: bool,
    /// `text-fit`: minimum font size (CSS px) to shrink to fit the available
    /// width via binary search; `0.0` disables auto-shrinking.
    pub fit_min: f32,
    /// `text-trim`: optical vertical centering (CSS Inline 3 `text-box-trim: cap alphabetic`).
    pub trim: bool,
    /// Which fields its own rules set: bit k for [`Text::WEIGHT`] and on.
    pub set: u32,
    /// Its font size was set by its own rules.
    pub sized: bool,
}

impl Text {
    pub const WEIGHT: u32 = 1;
    pub const TRACKING: u32 = 2;
    pub const LINE: u32 = 4;
    pub const NOWRAP: u32 = 8;
    pub const ALIGN: u32 = 16;
    pub const OVERFLOW: u32 = 32;
    pub const TRANSFORM: u32 = 64;
    pub const HYPHENS: u32 = 128;
    pub const CLAMP: u32 = 256;
    pub const FAMILY: u32 = 512;
    pub const ITALIC: u32 = 1024;
    pub const VARIANT: u32 = 2048;
    pub const WRAP: u32 = 4096;
    pub const SELECT: u32 = 8192;
    pub const VERTICAL: u32 = 16384;
    pub const WORD_BREAK: u32 = 32768;
    pub const WHITESPACE: u32 = 65536;
    pub const FIT: u32 = 131072;
    pub const TRIM: u32 = 262144;

    /// Its letter spacing at `size`, CSS px.
    pub fn tracking(&self, size: f32) -> f32 {
        self.tracking_px + self.tracking_em * size
    }

    /// Its line height at `size`, CSS px; negative for CSS `normal`, the
    /// height the line's own fonts give it.
    pub fn line_height(&self, size: f32) -> f32 {
        if self.line_px {
            self.line
        } else {
            self.line * size
        }
    }

    /// This text over `parent`'s: the fields it does not set are the
    /// parent's.
    pub fn over(&self, parent: &Text) -> Text {
        let mut t = *parent;
        let own = |bit| self.set & bit != 0;
        if own(Text::WEIGHT) {
            t.weight = self.weight;
        }
        if own(Text::TRACKING) {
            (t.tracking_px, t.tracking_em) = (self.tracking_px, self.tracking_em);
        }
        if own(Text::LINE) {
            (t.line, t.line_px) = (self.line, self.line_px);
        }
        if own(Text::NOWRAP) {
            t.nowrap = self.nowrap;
        }
        if own(Text::ALIGN) {
            t.align = self.align;
        }
        if own(Text::OVERFLOW) {
            (t.overflow, t.scroll) = (self.overflow, self.scroll);
        }
        if own(Text::TRANSFORM) {
            t.transform = self.transform;
        }
        if own(Text::HYPHENS) {
            t.hyphens = self.hyphens;
        }
        if own(Text::CLAMP) {
            t.clamp = self.clamp;
        }
        if own(Text::FAMILY) {
            t.family = self.family;
        }
        if own(Text::ITALIC) {
            t.italic = self.italic;
        }
        if own(Text::VARIANT) {
            t.variant = self.variant;
        }
        if own(Text::WRAP) {
            t.wrap = self.wrap;
        }
        if own(Text::WORD_BREAK) {
            t.word_break = self.word_break;
        }
        if own(Text::WHITESPACE) {
            t.whitespace = self.whitespace;
        }
        if own(Text::SELECT) {
            t.select = self.select;
        }
        if own(Text::VERTICAL) {
            t.vertical = self.vertical;
        }
        if own(Text::FIT) {
            t.fit_min = self.fit_min;
        }
        if own(Text::TRIM) {
            t.trim = self.trim;
        }
        t.set = parent.set | self.set;
        t.sized = self.sized;
        t
    }
}

impl Default for Text {
    fn default() -> Self {
        Text {
            weight: 400,
            tracking_px: 0.0,
            tracking_em: 0.0,
            // CSS's initial `normal`.
            line: -1.0,
            line_px: false,
            nowrap: false,
            align: 0,
            overflow: 0,
            scroll: [0.0; 2],
            transform: 0,
            hyphens: nsh_tailwind::Hyphens::Manual,
            clamp: 0,
            family: None,
            italic: false,
            variant: 0,
            wrap: 0,
            word_break: 0,
            whitespace: 0,
            select: false,
            vertical: false,
            fit_min: 0.0,
            trim: false,
            set: 0,
            sized: false,
        }
    }
}

/// The most stops a background gradient keeps: a two-colour gradient mixed
/// in Oklab (NSH's subdivided stops) fits whole; more are sampled evenly,
/// the first and last kept.
pub const GRADIENT_STOPS: usize = 16;

/// A gradient's geometry (CSS Images 3 and 4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Along a line at its angle (`bg-linear-*`, `bg-gradient-to-*`).
    Linear,
    /// Out from its centre to an ending shape sized by `size`, a circle or
    /// an ellipse with the box's proportions (`bg-radial-*`).
    Radial {
        circle: bool,
        size: nsh_tailwind::effects::GradientSize,
    },
    /// Around its centre, starting at its angle, stops placed in turns
    /// (`bg-conic-*`).
    Conic,
}

/// A gradient background, over the fill colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub shape: Shape,
    /// Radians, CSS's: 0 up, clockwise: a linear gradient's direction, a
    /// conic one's start.
    pub angle: f32,
    /// `to <corner>`: x and y, -1 or 1, aimed at the box's corner at paint
    /// time; `[0, 0]`: `angle`.
    pub corner: [i8; 2],
    /// A radial or conic gradient's centre, fractions of the box from its
    /// top left.
    pub center: [f32; 2],
    pub count: u8,
    /// The stops repeat between the first's and the last's offsets (a
    /// `repeating-*-gradient`).
    pub repeating: bool,
    /// (offset 0..1, linear RGBA), `count` of them.
    pub stops: [(f32, Rgba); GRADIENT_STOPS],
    /// Bits of the stops that are `currentColor` (`from-current`; bit k
    /// stop k), each holding only its alpha until paint gives it the ink.
    pub current: u16,
}

impl Gradient {
    /// Its stops, those that are `currentColor` in `ink` at their alpha.
    pub fn stops_in(&self, ink: Rgba) -> impl Iterator<Item = (f32, Rgba)> + '_ {
        self.stops[..usize::from(self.count)]
            .iter()
            .enumerate()
            .map(move |(k, &(at, c))| match self.current & 1 << k {
                0 => (at, c),
                _ => (at, in_ink(c, ink)),
            })
    }
}

/// A `currentColor` held as its alpha (`c[3]`, `border-current/50`) in `ink`.
fn in_ink(c: Rgba, ink: Rgba) -> Rgba {
    [ink[0], ink[1], ink[2], ink[3] * c[3]]
}

/// The most box-shadow layers a record keeps.
pub const SHADOWS: usize = 4;

/// The most `blur-*` and `drop-shadow-*` steps a record keeps.
pub const EFFECTS: usize = 4;

/// A shadow layer (`box-shadow`, `ring-*`, `text-shadow`); a colour of 0
/// alpha draws nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub offset: [f32; 2],
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
    pub inset: bool,
}

impl Shadow {
    /// Whether a box's shadow shows at all: one neither moved, blurred
    /// nor spread (`ring-0`, `inset-ring-0`) lies on the box's own edge,
    /// which CSS paints nothing for. Painting it anyway leaves the edge's
    /// antialiasing as a faint rim on rounded corners.
    pub fn shows(&self) -> bool {
        self.offset != [0.0; 2] || self.blur > 0.0 || self.spread > 0.0
    }
}

/// An outline: outside the border, `offset` out, taking no space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub offset: f32,
    pub color: Rgba,
}

/// A paint-time transform around the box (layout never moves).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translate: [f32; 2],
    /// A translation by fractions of the box's own size (CSS's
    /// percentages, `-translate-x-1/2`), on top of `translate`.
    pub percent: [f32; 2],
    pub scale: [f32; 2],
    /// Radians, clockwise (Z axis).
    pub rotate: f32,
    /// 3D rotation around X and Y axes in radians (`rotate-x-*`, `rotate-y-*`).
    pub rotate_x: f32,
    pub rotate_y: f32,
    /// 3D depth translation in CSS px (`translate-z-*`).
    pub translate_z: f32,
    /// Own `perspective()` distance in CSS px; `0.0` none.
    pub perspective: f32,
    /// Skew angles (x, y) in radians (`skew-x-*`, `skew-y-*`).
    pub skew: [f32; 2],
    /// Fractions of the box.
    pub origin: [f32; 2],
}

impl Default for Transform {
    fn default() -> Self {
        Transform {
            translate: [0.0; 2],
            percent: [0.0; 2],
            scale: [1.0; 2],
            rotate: 0.0,
            rotate_x: 0.0,
            rotate_y: 0.0,
            translate_z: 0.0,
            perspective: 0.0,
            skew: [0.0; 2],
            origin: [0.5; 2],
        }
    }
}

impl Transform {
    pub fn is_identity(&self) -> bool {
        self.translate == [0.0; 2]
            && self.percent == [0.0; 2]
            && self.scale == [1.0; 2]
            && self.rotate == 0.0
            && self.rotate_x == 0.0
            && self.rotate_y == 0.0
            && self.translate_z == 0.0
            && self.skew == [0.0; 2]
    }
}

/// A text's outline (`-webkit-text-stroke`): drawn under its fill, so
/// `width / 2` shows outside each glyph (`paint-order: stroke fill`, the
/// only order). 0 width or alpha: none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextStroke {
    /// CSS px, the stroke's full width.
    pub width: f32,
    pub color: Rgba,
}

/// A text's decoration lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoration {
    /// Bits: [`Decoration::UNDERLINE`], `OVERLINE`, `LINE_THROUGH`.
    pub line: u8,
    /// 0 alpha: the text's ink.
    pub color: Rgba,
    /// 0: from the font size.
    pub thickness: f32,
    pub style: nsh_tailwind::style::DecorationStyle,
    /// CSS px below the baseline; None uses the font's underline metrics.
    pub offset: Option<f32>,
    /// CSS `text-decoration-skip-ink`: interrupts underlines around descenders
    /// on non-CJK runs (`decoration-skip-ink-auto` true, `-none` false).
    pub skip_ink: bool,
}

impl Default for Decoration {
    fn default() -> Self {
        Self {
            line: 0,
            color: [0.0; 4],
            thickness: 0.0,
            style: nsh_tailwind::style::DecorationStyle::default(),
            offset: None,
            skip_ink: true,
        }
    }
}

impl Decoration {
    pub const UNDERLINE: u8 = 1;
    pub const OVERLINE: u8 = 2;
    pub const LINE_THROUGH: u8 = 4;
}

/// What colours a box's image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tint {
    /// Its own colours.
    #[default]
    Own,
    /// Times the text colour (an icon mask).
    Ink,
    /// Times the box's fill (`bg-*`), which then is not drawn under it: a
    /// pack's plate art follows the theme.
    Fill,
}

/// A box's image (generated panel, button, frame and slot art): a texture
/// region, mapped per [`crate::pack::FrameMode`], painted under or over
/// children per [`crate::pack::FrameLayer`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    /// The texture's slot (`og_draw::TextureHandle::slot`); 0 none.
    pub texture: u32,
    /// Its region, u0 v0 u1 v1.
    pub uv: [f32; 4],
    /// Slice insets in texture pixels, top, right, bottom, left; 0 none.
    pub slice: [f32; 4],
    /// How wide each slice draws, CSS px; all 0: the slices' own sizes.
    pub width: [f32; 4],
    /// Draw the centre slice.
    pub fill: bool,
    /// Tile edges and centre in whole tiles instead of stretching.
    pub tile: bool,
    /// What colours it: its own, or a white mask tinted.
    pub tint: Tint,
    /// A radial wipe: the fraction shown, 0..1 (1 whole), from `wipe_start`
    /// (radians, 0 up, clockwise), counter-clockwise with `wipe_ccw`.
    pub wipe: f32,
    pub wipe_start: f32,
    pub wipe_ccw: bool,
    pub wipe_round: bool,
    /// Its texture's size in texels, as its source resolved; 0 unknown.
    pub size: [f32; 2],
    /// Mapping mode (`Nine`, `ThreeCenter`, or `Stretch`).
    pub mode: crate::pack::FrameMode,
    /// Paint order relative to children (`Under` or `Over`).
    pub layer: crate::pack::FrameLayer,
    /// Minimum safe content inset enforced on Taffy padding (`top, right, bottom, left`, CSS px).
    pub content_inset: [f32; 4],
    /// Visual background/clip inset inside carved outer corners (`top, right, bottom, left`, CSS px).
    pub fill_inset: [f32; 4],
    /// Center medallion width in texture pixels for [`crate::pack::FrameMode::ThreeCenter`].
    pub center_width: f32,
}

impl Default for Slice {
    fn default() -> Self {
        Slice {
            texture: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            slice: [0.0; 4],
            width: [0.0; 4],
            fill: true,
            tile: false,
            tint: Tint::Own,
            wipe: 1.0,
            wipe_start: 0.0,
            wipe_ccw: false,
            wipe_round: false,
            size: [0.0; 2],
            mode: crate::pack::FrameMode::Nine,
            layer: crate::pack::FrameLayer::Under,
            content_inset: [0.0; 4],
            fill_inset: [0.0; 4],
            center_width: 0.0,
        }
    }
}

/// A tiled or stretched raster material surface texture (`bg-tex-<name>[/<0..100>]`)
/// layered over base fills/gradients and under nine-slice frames and borders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BgTex {
    pub texture: u32,
    pub uv: [f32; 4],
    pub size: [f32; 2],
    pub opacity: f32,
    pub tile: bool,
    pub tint: Tint,
}

/// Where a 2D/1D stagger wave originates (`stagger-from-*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StaggerFrom {
    #[default]
    Start,
    End,
    Center,
    Edges,
    Random,
}

/// Cascade stagger timing (`stagger-<step>[/<cap>]`, `stagger-from-*`,
/// `stagger-grid-<cols>`, `stagger-ease-*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stagger {
    pub step: f32,
    pub cap: f32,
    pub from: StaggerFrom,
    /// Grid column count (`0` = 1D linear cascade).
    pub cols: u16,
    pub ease: og_core::ease::Ease,
}

impl Default for Stagger {
    fn default() -> Self {
        Self {
            step: 0.04,
            cap: 0.4,
            from: StaggerFrom::Start,
            cols: 0,
            ease: og_core::ease::Ease::Linear,
        }
    }
}

/// The most text-shadow layers a record keeps (nsh's).
pub const TEXT_SHADOWS: usize = nsh_tailwind::TEXT_SHADOW_LAYERS;

/// A text shadow's layers, first on top as CSS paints them, and each one's
/// ink: its own `color`, or the text's ink (or its contrast colour) at that
/// colour's alpha, resolved per text when drawn as CSS inherits
/// `currentColor`. Empty draws nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextShadows {
    pub layers: [Shadow; TEXT_SHADOWS],
    pub ink: [nsh_tailwind::ShadowInk; TEXT_SHADOWS],
    pub count: u8,
}

impl TextShadows {
    /// Its layers with their inks, first on top.
    pub fn each(&self) -> impl DoubleEndedIterator<Item = (&Shadow, nsh_tailwind::ShadowInk)> {
        let n = usize::from(self.count);
        self.layers[..n].iter().zip(self.ink[..n].iter().copied())
    }

    /// Layer `layer`'s colour over a text in `ink` (linear RGBA).
    pub fn color(layer: &Shadow, kind: nsh_tailwind::ShadowInk, ink: Rgba) -> Rgba {
        use nsh_tailwind::ShadowInk as K;
        let a = layer.color[3];
        match kind {
            K::Color => layer.color,
            K::Current => [ink[0], ink[1], ink[2], a * ink[3]],
            // A shadow under the ink: black, and white only under an ink
            // black would swallow (one that contrasts with black under
            // 2.5:1, WCAG 2). CSS Color 5's contrast-color() turns white
            // at 4.6:1 already, which lit red, blue and green text from
            // behind instead of shadowing it.
            K::ContrastCurrent => {
                let y = 0.2126 * ink[0] + 0.7152 * ink[1] + 0.0722 * ink[2];
                let white = (y + 0.05) / 0.05 < 2.5;
                let v = if white { 1.0 } else { 0.0 };
                [v, v, v, a]
            }
        }
    }
}

/// An element's paint: every field the paint pass reads, `Copy`, so motion
/// holds an animated copy of it per node and repaint reads either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub fill: Rgba,
    /// A gradient over `fill` (`background: linear-gradient(…), <colour>`).
    pub gradient: Option<Gradient>,
    pub ink: Rgba,
    /// Corner radii: top left, top right, bottom right, bottom left.
    pub radius: [f32; 4],
    /// Packed [`og_draw::paint::CornerShape`] + 4-bit corner mask (`corner-*`).
    pub corner_shape: u8,
    /// Procedural GPU surface shading flags (`og_draw::paint::SURFACE_*`).
    pub surface: u16,
    /// Border widths, top, right, bottom, left (also in the layout).
    pub border: [f32; 4],
    /// The border's colour, and `border_side`'s on the sides in
    /// `border_sides` (bits: 1 top, 2 right, 4 bottom, 8 left), as
    /// `border-t-*` over `border-*` writes them; motion animates the first.
    pub border_color: Rgba,
    pub border_side: Rgba,
    pub border_sides: u8,
    /// Full 4 independent side colours (top, right, bottom, left), with
    /// `border_current` marking sides that inherit `currentColor` and
    /// `border_distinct` set when sides differ.
    pub border_colors: [Rgba; 4],
    pub border_current: u8,
    pub border_distinct: bool,
    /// Box shadows, `shadow_count` of them, first on top.
    pub shadows: [Shadow; SHADOWS],
    pub shadow_count: u8,
    pub outline: Outline,
    pub transform: Transform,
    /// `backdrop-filter: blur()`, CSS px; 0 none.
    pub backdrop_blur: f32,
    pub text_shadows: TextShadows,
    pub decoration: Decoration,
    pub caret: Option<Rgba>,
    pub placeholder: Option<Rgba>,
    pub selection: Option<Rgba>,
    pub text_stroke: TextStroke,
    /// Secondary outer outline (`text-stroke-outer-*`) painted behind `text_stroke`.
    pub text_outer_stroke: TextStroke,
    pub opacity: f32,
    /// `mix-blend-*`: [`og_draw::paint::PaintBlend`] discriminant (`0..=16`).
    pub blend: u8,
    /// HDR emissive bloom gain (`glow-sm`/`glow`/`glow-lg`/`glow-xl`/`glow-[N]`); `0.0` none.
    pub glow: f32,
    pub image: Slice,
    /// Bits marking colours that read inherited `currentColor` (`Skin::CURRENT_*`).
    pub current: u16,
}

impl Skin {
    pub const CURRENT_FILL: u16 = 1 << 0;
    pub const CURRENT_BORDER: u16 = 1 << 1;
    pub const CURRENT_BORDER_SIDE: u16 = 1 << 2;
    pub const CURRENT_OUTLINE: u16 = 1 << 3;
    pub const CURRENT_SHADOW0: u16 = 1 << 4;
    pub const CURRENT_STROKE: u16 = 1 << 8;
    pub const CURRENT_DECORATION: u16 = 1 << 9;
    pub const CURRENT_CARET: u16 = 1 << 10;
    /// The first of [`EFFECTS`] bits, one per `drop-shadow-*` step.
    pub const CURRENT_EFFECT0: u16 = 1 << 11;
    /// Outer text stroke (`text-stroke-outer-current`).
    pub const CURRENT_OUTER_STROKE: u16 = 1 << 15;

    /// Resolves `c` against `ink` when `bit` is set in `self.current`,
    /// preserving any alpha multiplier stored in `c[3]`.
    pub fn resolve_current(&self, bit: u16, c: Rgba, ink: Rgba) -> Rgba {
        if self.current & bit != 0 {
            in_ink(c, ink)
        } else {
            c
        }
    }
}

impl Default for Skin {
    fn default() -> Self {
        Skin {
            fill: [0.0; 4],
            gradient: None,
            ink: [0.0, 0.0, 0.0, 1.0],
            radius: [0.0; 4],
            corner_shape: 0,
            surface: 0,
            border: [0.0; 4],
            border_color: [0.0; 4],
            border_side: [0.0; 4],
            border_sides: 0,
            border_colors: [[0.0; 4]; 4],
            border_current: 0,
            border_distinct: false,
            shadows: [Shadow::default(); SHADOWS],
            shadow_count: 0,
            outline: Outline::default(),
            transform: Transform::default(),
            backdrop_blur: 0.0,
            text_shadows: TextShadows::default(),
            decoration: Decoration::default(),
            caret: None,
            placeholder: None,
            selection: None,
            text_stroke: TextStroke::default(),
            text_outer_stroke: TextStroke::default(),
            opacity: 1.0,
            blend: 0,
            glow: 0.0,
            image: Slice::default(),
            current: 0,
        }
    }
}

/// An element's computed look: what its rules set, folded in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub layout: CompactStyle,
    pub skin: Skin,
    /// Group and query-container names after pack-slot expansion.
    pub groups: Vec<String>,
    pub containers: Vec<String>,
    pub font_size: f32,
    /// Own `em` size, relative to the parent's computed font size.
    pub font_size_em: Option<f32>,
    /// The sides of its `inset` (0), `padding` (1), and `margin` (2) that add
    /// the device safe area (`[0]`, `env(safe-area-inset-*)` / `*-safe-*`) or
    /// the HUD band inset (`[1]`, `env(hud-inset-*)` / `*-hud-*`), bits top,
    /// right, bottom, left: the runtime inputs a record leaves open.
    pub safe: [[u8; 3]; 2],
    pub text: Text,
    /// Its ink was set by its own rules; else it inherits its parent's.
    pub inked: bool,
    /// Its text shadow and its text outline were set by its own rules;
    /// else each inherits its parent's, as CSS's do.
    pub shadowed: bool,
    pub stroked: bool,
    pub stroked_color: bool,
    pub outer_stroked: bool,
    pub outer_stroked_color: bool,
    /// `position: fixed`: placed against the viewport.
    pub fixed: bool,
    /// In-flow geometry constrained by the nearest scroll viewport at paint.
    pub sticky: bool,
    /// Its `transition-*`, `duration-*`, `ease-*`, `delay-*` and
    /// `animate-*`.
    pub motion: crate::motion::Spec,
    /// A `<Line>`'s stroke (`stroke-*`): its colour, `None` for the ink
    /// (`currentColor`, the default), and its width in CSS px.
    pub stroke: Option<Rgba>,
    pub stroke_width: f32,
    /// Optional `<Line>` dash pattern (`stroke-dasharray`), CSS px.
    pub stroke_dasharray: Option<Box<[f32]>>,
    /// The pointer over it (`cursor-*`); `Auto` takes its parent's.
    pub cursor: nsh_tailwind::effects::Cursor,
    /// Its `z-*`: `None` for `z-auto` (the default), which stacks nothing;
    /// `Some(0)` stacks at 0. The tree's stacking contexts read it.
    pub z_index: Option<i32>,
    /// Its `mask-[<gradient>]` (CSS's `mask-image`): the gradient's alpha
    /// over its border box scales everything it and its subtree draw.
    pub mask: Option<Gradient>,
    /// Pack texture alpha mask (`mask-nine-<name>`): `(texture_slot, uv)` clips
    /// the element's offscreen group by that texture's alpha channel.
    pub texture_mask: Option<(u32, [f32; 4])>,
    /// Pack-selected subtree shader and effect; explicit props win.
    pub material: Option<og_draw::paint::PaintMaterial>,
    pub effect: Option<u64>,
    /// Its `orbit-[<from>,<step>]`: its shown children sit on a circle
    /// round its centre, child `i` at `from + i * step` degrees (0 to the
    /// right, 90 up), its edge its `gap-*` clear of this box's inscribed
    /// circle ([`crate::arena::Arena::set_orbit`]).
    pub orbit: Option<[f32; 2]>,
    /// Cascade stagger timing (`stagger-*`) for children entering together.
    pub stagger: Option<Stagger>,
    /// `flip-correct`: counter-scale this element against a parent's active
    /// non-uniform GPU FLIP scale so text and icons never squash during morphs.
    pub flip_correct: bool,
    /// Interactive pointer 3D tilt max degrees (`tilt`, `tilt-sm|md|lg`, `tilt-[deg]`).
    pub tilt: f32,
    /// Interactive pointer magnetic pull max CSS px (`magnet`, `magnet-sm|md|lg`, `magnet-[px]`).
    pub magnet: f32,
    /// Its `transition-count`: a number in its text rolls to a new one on
    /// its transition's curve.
    pub count: bool,
    /// Its `glide-<name>`: put on screen while another element of that
    /// name nearby shows or just left, it slides from where that one was
    /// on its `transition-layout` (a selection's indicator).
    pub glide: Option<Box<str>>,
    /// What of the page its classes read (NSH's `tailwind::deps` bits: a
    /// breakpoint, the pointer, the window's exact size …): a resolver
    /// that differs from the last in nothing these name resolves it as
    /// that one did.
    pub deps: u16,
    /// `invisible` (CSS's `visibility: hidden`): it and its subtree are
    /// laid out but neither drawn nor touched.
    pub hidden: bool,
    /// `pointer-events-none` (false) or `pointer-events-auto` (true): whether
    /// a press, a hover or the cursor reaches it and the subtree that sets
    /// none; `None` follows its parent, as CSS's inherits.
    pub touch: Option<bool>,
    /// Its `fill-*`, the paint of the icons in it: `Some(None)` the ink
    /// (`fill-current`), `Some(Some(transparent))` none (`fill-none`);
    /// `None` follows its parent, as CSS's `fill` inherits.
    pub fill: Option<Option<Rgba>>,
    /// Its `space-x-*` and `space-y-*`, for its children.
    pub space: Spacing,
    /// Its `object-*` (CSS's `object-fit` and `object-position`): how its
    /// image's source fits its box; `None` stretches it (`fill`).
    pub object: Option<(
        nsh_tailwind::ResizeMode,
        nsh_tailwind::style::ObjectPosition,
    )>,
    /// Its colour filters (`brightness-*`, `contrast-*`, `grayscale`,
    /// `hue-rotate-*`, `invert`, `saturate-*`, `sepia`, `opacity-*` in
    /// `filter`), composed in order into one matrix over everything it
    /// and its subtree draw; `None` none.
    pub filter: Option<og_draw::paint::ColorMatrix>,
    /// Its `blur-*` and `drop-shadow-*` (`filter`'s functions that read
    /// the pixels around one), `effect_count` of them in order: it and its
    /// subtree draw through a layer these filter.
    pub effects: [og_draw::paint::PaintEffect; EFFECTS],
    pub effect_count: u8,
    /// Its `backdrop-*` colour functions (`backdrop-brightness-*`,
    /// `backdrop-saturate-*` and the rest), composed into one matrix over
    /// the blurred backdrop ([`Skin::backdrop_blur`]); `None` none.
    pub backdrop_filter: Option<og_draw::paint::ColorMatrix>,
    /// Additional box shadows beyond the 4 motion-animated slots in [`Skin::shadows`],
    /// paired with whether each reads `currentColor`.
    pub extra_shadows: Vec<(Shadow, bool)>,
    /// Additional stacked background gradients below [`Skin::gradient`] (CSS order:
    /// index 0 right beneath `skin.gradient`, last entry lowest).
    pub extra_gradients: Vec<Gradient>,
    /// Optional gradient border (`border-gradient-[...]`).
    pub border_gradient: Option<Gradient>,
    /// `bg-clip-text`: clip background gradient to text glyphs instead of the box.
    pub bg_clip_text: bool,
    /// `mask-scroll-y` (1), `mask-scroll-x` (2), or both (3): soft edge-fade mask.
    pub mask_scroll: u8,
    /// `rotate-edge`: rotate this element smoothly toward the enclosing
    /// edge-clamped anchor's continuous offscreen bearing angle.
    pub edge_rotate: bool,
    /// CSS `perspective` property (`perspective-*`) in CSS px; `0.0` none.
    pub perspective: f32,
    /// `backface-hidden`: skip painting this element and its subtree when 3D
    /// transform flips its front face away from the viewer.
    pub backface_hidden: bool,
    /// Optional layered raster surface texture (`bg-tex-<name>[/<alpha>]`).
    pub bg_tex: Option<BgTex>,
}

impl Record {
    /// Its `blur-*` and `drop-shadow-*`, in order.
    pub fn effects(&self) -> &[og_draw::paint::PaintEffect] {
        &self.effects[..usize::from(self.effect_count)]
    }

    /// Whether any edge reads safe-area or HUD insets.
    pub fn has_safe(&self) -> bool {
        self.safe != [[0; 3]; 2]
    }

    /// Its layout with device safe-area `safe` and HUD-band `hud` insets
    /// (top, right, bottom, left) added where its rules read them.
    pub fn layout_in(&self, safe: [f32; 4], hud: [f32; 4]) -> CompactStyle {
        if !self.has_safe() && !self.sticky {
            return self.layout.clone();
        }
        let mut s = taffy::Style::from(&self.layout);
        let add = |group: usize, k: usize| {
            let mut total = 0.0;
            if self.safe[0][group] & (1 << k) != 0 {
                total += safe[k];
            }
            if self.safe[1][group] & (1 << k) != 0 {
                total += hud[k];
            }
            total
        };
        let grow = |v: &mut LengthPercentageAuto, by: f32| {
            let raw = v.into_raw();
            if by != 0.0 && raw.has_calc() {
                *v = LengthPercentageAuto::calc(rune_taffy::calc::plus(raw.calc_value(), by));
            } else if by != 0.0 && raw.tag() == taffy::CompactLength::PERCENT_TAG {
                *v = LengthPercentageAuto::calc(rune_taffy::calc::handle(
                    rune_taffy::calc::Expr::Sum {
                        px: by,
                        pct: raw.value(),
                    },
                ));
            } else if by != 0.0 && !v.is_auto() {
                *v = LengthPercentageAuto::length(raw.value() + by);
            }
        };
        let [t, r, b, l] = [0, 1, 2, 3].map(|k| add(0, k));
        grow(&mut s.inset.top, t);
        grow(&mut s.inset.right, r);
        grow(&mut s.inset.bottom, b);
        grow(&mut s.inset.left, l);
        let pad = |v: &mut taffy::LengthPercentage, by: f32| {
            let raw = v.into_raw();
            if by != 0.0 && raw.has_calc() {
                *v = taffy::LengthPercentage::calc(rune_taffy::calc::plus(raw.calc_value(), by));
            } else if by != 0.0 && raw.tag() == taffy::CompactLength::PERCENT_TAG {
                *v = taffy::LengthPercentage::calc(rune_taffy::calc::handle(
                    rune_taffy::calc::Expr::Sum {
                        px: by,
                        pct: raw.value(),
                    },
                ));
            } else if by != 0.0 {
                *v = taffy::LengthPercentage::length(raw.value() + by);
            }
        };
        let [t, r, b, l] = [0, 1, 2, 3].map(|k| add(1, k));
        pad(&mut s.padding.top, t);
        pad(&mut s.padding.right, r);
        pad(&mut s.padding.bottom, b);
        pad(&mut s.padding.left, l);
        let [t, r, b, l] = [0, 1, 2, 3].map(|k| add(2, k));
        grow(&mut s.margin.top, t);
        grow(&mut s.margin.right, r);
        grow(&mut s.margin.bottom, b);
        grow(&mut s.margin.left, l);
        if self.sticky {
            s.inset = taffy::Rect::auto();
        }
        CompactStyle::from(&s)
    }
}

impl Default for Record {
    fn default() -> Self {
        // Every box is its anchored descendants' containing block, as in
        // og-ui: `position` other than absolute and fixed is relative.
        let mut base = taffy::Style::from(&CompactStyle::default());
        base.position = taffy::Position::Relative;
        Record {
            layout: CompactStyle::from(&base),
            skin: Skin::default(),
            groups: Vec::new(),
            containers: Vec::new(),
            font_size: 16.0,
            font_size_em: None,
            safe: [[0; 3]; 2],
            text: Text::default(),
            inked: false,
            shadowed: false,
            stroked: false,
            stroked_color: false,
            outer_stroked: false,
            outer_stroked_color: false,
            fixed: false,
            sticky: false,
            motion: crate::motion::Spec::default(),
            stroke: None,
            stroke_width: 1.0,
            stroke_dasharray: None,
            cursor: nsh_tailwind::effects::Cursor::Auto,
            z_index: None,
            mask: None,
            texture_mask: None,
            material: None,
            effect: None,
            orbit: None,
            hidden: false,
            touch: None,
            fill: None,
            space: Spacing::default(),
            object: None,
            filter: None,
            effects: [og_draw::paint::PaintEffect::Blur(0.0); EFFECTS],
            effect_count: 0,
            backdrop_filter: None,
            extra_shadows: Vec::new(),
            extra_gradients: Vec::new(),
            border_gradient: None,
            bg_clip_text: false,
            mask_scroll: 0,
            edge_rotate: false,
            perspective: 0.0,
            backface_hidden: false,
            bg_tex: None,
            stagger: None,
            flip_correct: false,
            tilt: 0.0,
            magnet: 0.0,
            count: false,
            glide: None,
            deps: 0,
        }
    }
}
