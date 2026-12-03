//! The UI's paint arena: what og-ui's tree paints, as flat `Pod` quads
//! og-render's paint pass draws with one pipeline (`ui_paint.wgsl`). The
//! tree refills it in place, so a repaint allocates nothing once its
//! vectors have grown; the renderer uploads it only when its generation
//! moves. Quads name their transform ([`Paint::transforms`]) and their
//! opacity ([`Paint::alphas`]) by index, so a frame that only moves and
//! fades what it drew rewrites those two tables and keeps its quads
//! ([`Paint::same_quads_as`]).
//!
//! A quad is a box in CSS pixels with its clip and colour and what fills
//! it ([`PaintKind`]): a solid rounded box, a gradient, a border ring, an
//! outer or inset box shadow, a glyph's raster in the glyph atlas
//! ([`crate::glyphs::Atlas`]), or a built-in icon drawn as its stroked
//! segments from [`Paint::icons`], a table made once and shared. A
//! [`PaintGroup`] draws an element's subtree through a layer of its own
//! (a blur, a drop shadow) or over a filtered copy of what is under it (a
//! backdrop filter).

use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

/// What a [`PaintQuad`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PaintKind {
    /// A box rounded by `radius`, in `color`.
    Solid = 0,
    /// A box rounded by `radius`, filled by gradient `a` of
    /// [`Paint::gradients`], at `color`'s alpha.
    Gradient = 1,
    /// Built-in icon segments `a..a + b` of [`Paint::icons`] (24-unit icon
    /// space, 2 units wide, round), in `rect`, in `color`.
    Icon = 3,
    /// The ring between the box rounded by `radius` and it inset by `p`'s
    /// widths (top, right, bottom, left), in `color`: a border, or an
    /// outline drawn as the ring of a box grown around its owner. The sides
    /// in `b` (bits: 1 top, 2 right, 4 bottom, 8 left) are in `uv`'s colour
    /// instead, split at the corners as CSS joins them.
    Border = 4,
    /// The box's outer shadow, outside the box only: the box moved by `p`'s
    /// x and y, grown by its spread (w) and blurred by its blur (z, CSS's
    /// blur radius, a Gaussian of half its deviation), in `color`.
    Shadow = 5,
    /// An inset shadow, inside the box only: the box less its hole (the box
    /// moved by `p`'s x and y, shrunk by its spread, blurred by its blur).
    InsetShadow = 6,
    /// Region `uv` of texture `a` ([`crate::TextureHandle`]'s bits) over
    /// `rect`, its colour times `color` (white for a picture, the ink for
    /// a mask), nine-sliced: `p` the slice insets in texture pixels (top,
    /// right, bottom, left) drawn `radius` CSS px wide on screen, the
    /// edges and centre stretched or tiled ([`IMAGE_TILE`]), the centre
    /// drawn with [`IMAGE_FILL`] (flags in `b`; no insets and the fill:
    /// the plain image). With [`IMAGE_MASK`] the texture gives its alpha
    /// only: its shape in `color`, whatever the art's own colours.
    /// `wipe` cuts it radially ([`PaintQuad::wipe`]).
    Image = 7,
    /// A polyline (`<Line>`): points `a..a + b` of [`Paint::points`]
    /// (CSS px from `rect`'s top left), stroked `p`'s x wide in `color`,
    /// round joins and caps, closed when `p`'s y is 1.
    Line = 8,
    /// A glyph's raster in the glyph atlas ([`crate::glyphs::Atlas`]):
    /// region `uv` (x0 y0 x1 y1, atlas pixels) of page `b` of tier `a`
    /// ([`crate::glyphs::GlyphTier`]) over `rect`, which whoever painted
    /// it placed on whole device pixels at the raster's own size when the
    /// text is axis-aligned. Coverage draws in `color`, its alpha the
    /// coverage; a colour glyph in its own colours at `color`'s alpha; a
    /// distance field in `color`, grown by `p`'s x and blurred by
    /// its y (CSS px), its field `p`'s z atlas pixels across.
    Raster = 9,
    /// Group `a` of [`Paint::groups`] composited: its filtered layer (or a
    /// backdrop's filtered capture) over `rect`, read where each pixel
    /// lands on screen, at `color`'s alpha. A filter group's quad is in
    /// screen space (no transform), its rect the layer's; a backdrop's
    /// is its element's border box under its transform, rounded by
    /// `radius`, with `b` [`GROUP_SHAPED`].
    Group = 10,
    /// Screen-cover iris; `p.x` is the open circle radius in CSS pixels.
    Iris = 11,
    /// Screen-cover dissolve; `p.x` is its eased coverage, `p.y` the cell size.
    Dissolve = 12,
}

/// [`PaintKind::Group`]'s flags: cut to the quad's rounded box.
pub const GROUP_SHAPED: u32 = 1;

/// [`PaintKind::Border`]'s flag in `b`: read 4 independent side colours
/// (top, right, bottom, left) from [`Paint::stops`] starting at `a`.
pub const BORDER_FOUR_COLORS: u32 = 16;
/// [`PaintKind::Border`]'s flag in `b`: fill the border ring with gradient `a`
/// of [`Paint::gradients`] instead of `color`.
pub const BORDER_GRADIENT: u32 = 32;

/// How a box's corners are shaped when its corner radii are non-zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CornerShape {
    /// Circular arc (CSS `border-radius` default).
    #[default]
    Round = 0,
    /// Continuous superellipse (`n = 4`).
    Squircle = 1,
    /// 45° straight chamfer cut (`corner-bevel` / `corner-cut4` / `corner-cut`).
    Bevel = 2,
    /// Inward 90° rectangular notch cut out of the corner.
    Notch = 3,
    /// Inward quarter-circle concave scoop cut out of the corner.
    Scoop = 4,
    /// Pixel-art staircase corner (`corner-pixel`).
    PixelStepped = 5,
    /// Pointy-top hexagon (`clip-hex`; variant bit 0 selects flat-top `clip-hex-flat`).
    Hex = 6,
    /// Regular 45° chamfered octagon (`clip-octagon`).
    Octagon = 7,
    /// Axis-aligned diamond / rhombus (`clip-diamond`).
    Diamond = 8,
    /// Skewed parallelogram card (`clip-slant`; variant bit 0 slants left `clip-slant-left`).
    Slant = 9,
}

/// Packs a [`CornerShape`] and 4-bit corner mask (`0` = all 4 corners;
/// otherwise bit 0 TL, 1 TR, 2 BR, 3 BL — unmasked corners stay sharp;
/// for polygonal clip shapes `Hex`/`Slant`, bit 0 selects orientation variant) into one byte.
pub const fn corner_pack(shape: CornerShape, mask: u8) -> u8 {
    (shape as u8 & 0x0f) | ((mask & 0x0f) << 4)
}

/// Whether a packed corner byte selects a full-box polygonal clip shape
/// (`Hex`, `Octagon`, `Diamond`, `Slant`) that applies even with zero corner radii.
pub const fn is_clip_shape(corner: u8) -> bool {
    (corner & 0x0f) >= CornerShape::Hex as u8
}

/// Procedural GPU surface shading flags carried in [`PaintQuad::blend`]'s upper bits.
pub const SURFACE_RIM: u16 = 1 << 0;
pub const SURFACE_BEVEL: u16 = 1 << 1;
pub const SURFACE_LIP: u16 = 1 << 2;
pub const SURFACE_GRAIN: u16 = 1 << 3;
pub const SURFACE_BRUSHED: u16 = 1 << 4;
pub const SURFACE_WOOD: u16 = 1 << 5;
pub const SURFACE_SCANLINES: u16 = 1 << 6;
pub const SURFACE_HALFTONE: u16 = 1 << 7;
pub const SURFACE_PIXELATED: u16 = 1 << 8;
/// Four sharp L-shaped corner brackets on the box's own edge (`surface-brackets`),
/// following its corner shape, in an ink of the fill's opposite lightness.
pub const SURFACE_BRACKETS: u16 = 1 << 9;
/// A hairline inner rule a few pixels inside the edge with small diamond
/// studs at its midpoints (`surface-filigree`); studs drop on small boxes.
pub const SURFACE_FILIGREE: u16 = 1 << 10;
/// Faint evenly spaced ticks along the bottom edge, every fourth longer
/// (`surface-ticks`), kept clear of the corners.
pub const SURFACE_TICKS: u16 = 1 << 11;
/// The surface flags that draw marks (and lift the fill's alpha under them).
pub const SURFACE_MARKS: u16 = SURFACE_BRACKETS | SURFACE_FILIGREE | SURFACE_TICKS;

/// Bitmask for the [`PaintBlend`] value in [`PaintQuad::blend`].
pub const BLEND_MASK: u32 = 0x0f;

/// Packs blend mode (bits 0..=3), packed corner shape/mask (bits 4..=11), and
/// surface flags (bits 12..=23) into [`PaintQuad::blend`].
pub const fn pack_quad_flags(blend: u8, corner: u8, surface: u16) -> u32 {
    (blend as u32 & BLEND_MASK) | ((corner as u32) << 4) | (((surface as u32) & 0x0fff) << 12)
}

/// Extracts the [`PaintBlend`] mode from [`PaintQuad::blend`].
pub const fn unpack_blend(packed: u32) -> u8 {
    (packed & BLEND_MASK) as u8
}

/// Extracts the corner + surface flags (`PaintGpu::f[3]`) from [`PaintQuad::blend`].
pub const fn unpack_fx(packed: u32) -> u32 {
    packed >> 4
}

/// How a [`PaintQuad`] blends into what is behind it (in the pass's encoded
/// values): CSS's `mix-blend-mode` and `<Particles>`'s emitter `blend`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum PaintBlend {
    #[default]
    Normal = 0,
    /// Additive (`mix-blend-plus-lighter`, additive particles): `src * a + dst`.
    Add = 1,
    /// Screen (`mix-blend-screen`): `src * a + dst * (1 - src * a)`.
    Screen = 2,
    /// Multiply (`mix-blend-multiply`, multiply particles): `dst * mix(1, src, a)`.
    Multiply = 3,
    /// Overlay (`mix-blend-overlay`): programmable composite over captured backdrop.
    Overlay = 4,
    /// Soft light (`mix-blend-soft-light`): programmable composite over captured backdrop.
    SoftLight = 5,
    /// Color dodge (`mix-blend-color-dodge`): programmable composite over captured backdrop.
    ColorDodge = 6,
}

impl PaintBlend {
    /// Whether this blend mode requires reading destination pixels via a
    /// programmable blend pass (`Overlay`, `SoftLight`, `ColorDodge`).
    pub const fn is_programmable(mode: u8) -> bool {
        mode >= 4 && mode <= 6
    }
}

/// One quad of the arena (`struct PaintIn` in ui_paint.wgsl's terms
/// before the renderer resolves glyphs).
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct PaintQuad {
    /// x, y, width, height, CSS px.
    pub rect: [f32; 4],
    /// x0, y0, x1, y1, CSS px.
    pub clip: [f32; 4],
    /// Linear RGBA, straight alpha.
    pub color: [f32; 4],
    /// Corner radii, top left, top right, bottom right, bottom left.
    pub radius: [f32; 4],
    /// The kind's parameters: a glyph's thickening in x, a border's widths,
    /// a shadow's offset, blur and spread.
    pub p: [f32; 4],
    pub kind: u32,
    pub a: u32,
    pub b: u32,
    /// Its transform, of [`Paint::transforms`]; 0 none.
    pub xf: u32,
    /// An image's texture region (u0 v0 u1 v1), a border's secondary side
    /// colour, or a solid/gradient quad's surface-mark tint hint (linear RGBA).
    pub uv: [f32; 4],
    /// Radial wipe for solid, gradient, border, and image quads: the fraction
    /// hidden (0 none), the angle it starts at (radians, 0 up, clockwise), and
    /// 1 to sweep counter-clockwise; or a raster glyph's `bg-clip-text` index.
    pub wipe: [f32; 4],
    /// The mask over it (`mask-[<gradient>]` on it or an ancestor): gradient
    /// `mask - 1` of [`Paint::gradients`], whose alpha over its
    /// [`PaintGradient::area`] scales the quad's; 0 none.
    pub mask: u32,
    /// The colour matrix over it (`brightness-*`, `grayscale` and the other
    /// colour filters on it or an ancestor): `filter - 1` of
    /// [`Paint::filters`]; 0 none.
    pub filter: u32,
    /// The rounded clip over it (a rounded `overflow-hidden` box it is
    /// in, or a spotlight's hole): `round - 1` of [`Paint::rounds`],
    /// which every kind is cut by, antialiased; 0 none.
    pub round: u32,
    /// Its blend mode ([`PaintBlend`]): 0 normal, 1 add, 2 screen, 3 multiply.
    pub blend: u32,
    /// Its opacity, entry `alpha` of [`Paint::alphas`] (0: entry 0, which
    /// is 1): what `color`'s alpha is drawn times, and a border's side
    /// colour's in `uv` and a four-colour border's stops' with it.
    pub alpha: u32,
}

/// A rounded clip ([`PaintQuad::round`]): the box `rect` (x0, y0, x1, y1,
/// CSS px before transform `xf` of [`Paint::transforms`]) rounded by
/// `radius` (top left, top right, bottom right, bottom left). A quad
/// draws inside it, or with `invert` 1 only outside it (a spotlight's
/// shade around its hole).
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct PaintRound {
    pub rect: [f32; 4],
    pub radius: [f32; 4],
    pub xf: u32,
    pub invert: u32,
    /// The enclosing rounded clip, one-based in `Paint::rounds`; zero ends the chain.
    pub parent: u32,
    /// Packed [`CornerShape`] and corner mask ([`corner_pack`]); 0 = round all corners.
    pub corner: u32,
}

/// The signed distance at `p` (from the box's centre, y down) to a box
/// of half size `half` rounded by `radius` (top left, top right, bottom
/// right, bottom left): negative inside. The paint shader's
/// `sd_round_box`, so what tests a point against a [`PaintRound`] agrees
/// with what draws it.
pub fn round_box_distance(p: [f32; 2], half: [f32; 2], radius: [f32; 4]) -> f32 {
    let k = match (p[0] > 0.0, p[1] > 0.0) {
        (false, false) => radius[0],
        (true, false) => radius[1],
        (true, true) => radius[2],
        (false, true) => radius[3],
    };
    let r = k.clamp(0.0, half[0].min(half[1]).max(0.0));
    let q = [p[0].abs() - half[0] + r, p[1].abs() - half[1] + r];
    let (ox, oy) = (q[0].max(0.0), q[1].max(0.0));
    let outside = (ox * ox + oy * oy).sqrt();
    outside + q[0].max(q[1]).min(0.0) - r
}

/// Signed distance at `p` (from the box's centre, y down) to a shaped box of
/// half size `half`, radii `radius`, and packed [`CornerShape`] byte `corner`.
/// Matches `ui_paint.wgsl`'s `sd_shaped_box` so hit-testing agrees with drawing.
pub fn shaped_box_distance(p: [f32; 2], half: [f32; 2], radius: [f32; 4], corner: u8) -> f32 {
    let shape = corner & 0x0f;
    let variant = (corner >> 4) & 0x0f;
    let hypot2 = |x: f32, y: f32| (x * x + y * y).sqrt();
    let seg_dist = |pt: [f32; 2], a: [f32; 2], ab: [f32; 2]| -> f32 {
        let q = [pt[0] - a[0], pt[1] - a[1]];
        let denom = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6);
        let t = ((q[0] * ab[0] + q[1] * ab[1]) / denom).clamp(0.0, 1.0);
        hypot2(q[0] - t * ab[0], q[1] - t * ab[1])
    };
    match shape {
        6 => {
            // Hex: pointy-top (variant bit 0 == 0) or flat-top (variant bit 0 == 1).
            let (a, h) = if (variant & 1) == 0 {
                ([p[0].abs(), p[1].abs()], half)
            } else {
                ([p[1].abs(), p[0].abs()], [half[1], half[0]])
            };
            let d1 = seg_dist(a, [0.0, h[1]], [h[0], -0.5 * h[1]]);
            let d2 = hypot2(a[0] - h[0], (a[1] - 0.5 * h[1]).max(0.0));
            let dist = d1.min(d2);
            let inside = a[0] <= h[0] && (a[0] * 0.5 * h[1] + a[1] * h[0]) <= h[0] * h[1];
            if inside { -dist } else { dist }
        }
        7 => {
            // Octagon: 45° chamfered regular octagon (`cut = (2 - sqrt(2)) * min(hx, hy)`).
            let a = [p[0].abs(), p[1].abs()];
            let cut = 0.585_786_44 * half[0].min(half[1]).max(0.0);
            let start = [half[0] - cut, half[1]];
            let q = [a[0] - start[0], a[1] - start[1]];
            let d_cut = seg_dist(a, start, [cut, -cut]);
            let d_top = hypot2(q[0].max(0.0), a[1] - half[1]);
            let d_side = hypot2(a[0] - half[0], (a[1] - half[1] + cut).max(0.0));
            let dist = d_cut.min(d_top.min(d_side));
            let inside = (a[0] - half[0]).max(a[1] - half[1]) <= 0.0 && (q[0] + q[1]) <= 0.0;
            if inside { -dist } else { dist }
        }
        8 => {
            // Diamond: exact rhombus SDF.
            let a = [p[0].abs(), p[1].abs()];
            let dist = seg_dist(a, [0.0, half[1]], [half[0], -half[1]]);
            let inside = (a[0] * half[1] + a[1] * half[0]) <= half[0] * half[1];
            if inside { -dist } else { dist }
        }
        9 => {
            // Slant: skewed parallelogram card.
            let pt = if (variant & 1) == 0 { p } else { [-p[0], p[1]] };
            let s = (half[1] * 0.55).min(half[0] * 0.45).max(0.0);
            let u = 0.5 * s;
            let w = (half[0] - u).max(0.0);
            let h = half[1].max(0.0);
            let d_top = hypot2(pt[0] - pt[0].clamp(u - w, u + w), pt[1] + h);
            let d_bot = hypot2(pt[0] - pt[0].clamp(-u - w, -u + w), pt[1] - h);
            let d_r = seg_dist(pt, [half[0], -h], [-s, 2.0 * h]);
            let d_l = seg_dist([-pt[0], -pt[1]], [half[0], -h], [-s, 2.0 * h]);
            let dist = d_top.min(d_bot).min(d_r.min(d_l));
            let cx = -u * (pt[1] / h.max(1e-6));
            let inside = pt[1].abs() <= h && (pt[0] - cx).abs() <= w;
            if inside { -dist } else { dist }
        }
        _ => round_box_distance(p, half, radius),
    }
}

/// One step of what a [`PaintGroup`] does to what it holds, in CSS's
/// filter list order. Lengths are CSS px in the element's own space
/// ([`PaintGroup::xf`]); colours are linear, straight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaintEffect {
    /// `blur()`: a Gaussian of this standard deviation.
    Blur(f32),
    /// `drop-shadow()`: what it holds so far, its alpha blurred by
    /// `sigma`, moved by `offset`, flooded with `color`, under it.
    DropShadow {
        offset: [f32; 2],
        sigma: f32,
        color: [f32; 4],
    },
    /// A colour matrix, `k` of [`Paint::filters`] (a backdrop's colour
    /// functions).
    Matrix(u32),
}

/// An element drawn through an offscreen layer (CSS's `filter` with a
/// blur or a drop shadow) or over a filtered copy of what is under it
/// (`backdrop-filter`). Its composite is quad `quad` ([`PaintKind::Group`]);
/// a filter group holds quads `quad + 1 .. end` (its subtree, nested
/// groups inside), which draw into its layer and not where they are; a
/// backdrop holds none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintGroup {
    pub quad: u32,
    pub end: u32,
    /// Its effects: `effects[first .. first + count]`.
    pub first: u32,
    pub count: u32,
    /// The transform of the element's own space, of [`Paint::transforms`].
    pub xf: u32,
    pub backdrop: bool,
    /// A custom material over the filtered subtree, before its mask and opacity.
    pub material: Option<PaintMaterial>,
}

/// A resolved custom UI material and its per-subtree parameter values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintMaterial {
    pub shader: crate::ui::UiMaterialHandle,
    pub params: [[f32; 4]; crate::ui::UI_MATERIAL_PARAMS],
}

/// The most groups a paint draws through layers. What an author asked
/// for (a filter, a drop shadow, a material, a programmable blend, a
/// backdrop filter) takes them first; a subtree faded as one (opacity
/// under 1 over more than one child) takes what those leave. A group past
/// it draws without its layer, and the paint warns of it.
pub const GROUP_LAYERS: usize = 16;
/// The most screens of layer the asked-for groups cover together; past
/// it, the rest draw without their layers. A faded subtree's layer is
/// never more than the screen and is not counted.
pub const GROUP_SCREENS: f32 = 1.5;

/// A colour filter as one matrix (CSS Filter Effects' colour functions
/// composed, applied to the sRGB-encoded, unpremultiplied colour): rows r,
/// g, b, a of coefficients on (r, g, b, a), then the offsets added to each.
pub type ColorMatrix = [[f32; 4]; 5];

/// The matrix that leaves a colour as it is.
pub const COLOR_IDENTITY: ColorMatrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
    [0.0; 4],
];

/// `outer` applied after `inner`: one matrix for both.
pub fn color_then(inner: &ColorMatrix, outer: &ColorMatrix) -> ColorMatrix {
    let mut m = [[0.0; 4]; 5];
    for i in 0..4 {
        for j in 0..4 {
            m[i][j] = (0..4).map(|k| outer[i][k] * inner[k][j]).sum();
        }
        m[4][i] = (0..4).map(|k| outer[i][k] * inner[4][k]).sum::<f32>() + outer[4][i];
    }
    m
}

/// [`PaintKind::Image`]'s flags: draw the centre slice.
pub const IMAGE_FILL: u32 = 1;
/// Tile the edges and the centre (CSS's `round`) instead of stretching.
pub const IMAGE_TILE: u32 = 2;
/// Draw the texture's shape in the quad's colour: its alpha, not its colours.
pub const IMAGE_MASK: u32 = 4;
/// Sample with crisp nearest-neighbor texel snapping (`pixelated` / `image-pixelated`).
pub const IMAGE_PIXELATED: u32 = 8;

/// A gradient: `stops` of [`Paint::stops`] from `first`. A
/// [`GRADIENT_LINEAR`] one runs along the CSS angle `angle` (radians, 0 up,
/// clockwise); a [`GRADIENT_RADIAL`] one out from `center` (CSS px from the
/// box's centre) to the ellipse of `radii` (CSS px); a [`GRADIENT_CONIC`] one
/// around `center` from `angle`, its offsets turns.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct PaintGradient {
    pub angle: f32,
    pub first: u32,
    pub count: u32,
    pub shape: u32,
    pub center: [f32; 2],
    pub radii: [f32; 2],
    /// A mask's box, x y w h in CSS px before transforms, which `center`
    /// and the line's length are measured in ([`PaintQuad::mask`]); a
    /// background's is its own quad's, so it is unused there.
    pub area: [f32; 4],
    /// A mask's owning transform, independent of each descendant quad's transform.
    pub xf: u32,
}

/// [`PaintGradient::shape`]: along a line.
pub const GRADIENT_LINEAR: u32 = 0;
/// Out from a centre.
pub const GRADIENT_RADIAL: u32 = 1;
/// Around a centre.
pub const GRADIENT_CONIC: u32 = 2;
/// Or'd into [`PaintGradient::shape`]: the stops repeat between the first
/// and the last one's offsets (CSS's `repeating-*-gradient`).
pub const GRADIENT_REPEAT: u32 = 4;

/// A gradient's stop: its offset (0..1) and its colour, linear RGBA.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct PaintStop {
    pub color: [f32; 4],
    pub offset: f32,
    pub _pad: [f32; 3],
}

/// The identity of [`Paint::transforms`].
pub const IDENTITY: [f32; 8] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];

/// A built-in icon's stroke segment, `[ax, ay, bx, by]` in its 24-unit
/// space.
pub type IconSegment = [f32; 4];

/// The UI's paint: the quads in painter's order, their gradients and the
/// built-in icons' segments.
#[derive(Debug, Default, PartialEq)]
pub struct Paint {
    /// The CSS px size it was laid out in (the overlay's: fitted to the
    /// output's height).
    pub width: f32,
    pub height: f32,
    /// Unscaled UI time for materials; advancing it does not repaint the arena.
    pub time: f32,
    pub quads: Vec<PaintQuad>,
    pub gradients: Vec<PaintGradient>,
    pub stops: Vec<PaintStop>,
    /// The colour matrices [`PaintQuad::filter`] names.
    pub filters: Vec<ColorMatrix>,
    /// The rounded clips [`PaintQuad::round`] names.
    pub rounds: Vec<PaintRound>,
    /// The groups [`PaintKind::Group`] quads composite, each listed when
    /// what it holds ends (so a nested one before its parent), and their
    /// effects.
    pub groups: Vec<PaintGroup>,
    pub effects: Vec<PaintEffect>,
    /// Paint-time transforms, CSS's `matrix(a, b, c, d, e, f)` on CSS px
    /// as `[a, b, c, d, e, f, 0, 0]` (x' = a x + c y + e); entry 0 is the
    /// identity, which the shader skips.
    pub transforms: Vec<[f32; 8]>,
    /// The points of the [`PaintKind::Line`] quads.
    pub points: Vec<[f32; 2]>,
    /// Every built-in icon's segments: one table, shared by every paint.
    pub icons: Option<Arc<[IconSegment]>>,
    /// The opacities [`PaintQuad::alpha`] names; entry 0 is 1.
    pub alphas: Vec<f32>,
    /// Bumped each time anything above changes.
    pub generation: u64,
    /// The painter's count of its paints, this one's (0: not counted).
    pub serial: u64,
    /// The paint of the same painter this one differs from only in the
    /// values of `transforms` and `alphas` (same lengths, everything else
    /// equal): its `serial`. `None` for a paint made afresh. An uploader
    /// that holds that paint, or one sharing its quads, writes those
    /// tables and the quads whose opacity moved and nothing else.
    pub same_quads_as: Option<u64>,
}

impl Clone for Paint {
    fn clone(&self) -> Self {
        let mut p = Paint::default();
        p.clone_from(self);
        p
    }

    /// Copies `source` into its vectors, which allocates nothing once
    /// they have the room.
    fn clone_from(&mut self, source: &Self) {
        self.width = source.width;
        self.height = source.height;
        self.time = source.time;
        self.quads.clone_from(&source.quads);
        self.gradients.clone_from(&source.gradients);
        self.stops.clone_from(&source.stops);
        self.filters.clone_from(&source.filters);
        self.rounds.clone_from(&source.rounds);
        self.groups.clone_from(&source.groups);
        self.effects.clone_from(&source.effects);
        self.transforms.clone_from(&source.transforms);
        self.points.clone_from(&source.points);
        self.icons.clone_from(&source.icons);
        self.alphas.clone_from(&source.alphas);
        self.generation = source.generation;
        self.serial = source.serial;
        self.same_quads_as = source.same_quads_as;
    }
}

impl Paint {
    /// Empties it, keeping every vector's capacity and the icon table.
    pub fn clear(&mut self) {
        self.alphas.clear();
        self.alphas.push(1.0);
        self.quads.clear();
        self.gradients.clear();
        self.stops.clear();
        self.filters.clear();
        self.rounds.clear();
        self.groups.clear();
        self.effects.clear();
        self.points.clear();
        self.transforms.clear();
        self.transforms.push(IDENTITY);
    }

    /// Adds a linear gradient of `stops` (offset, linear RGBA) at `angle`;
    /// its index for [`PaintKind::Gradient`].
    pub fn gradient(
        &mut self,
        angle: f32,
        stops: impl IntoIterator<Item = (f32, [f32; 4])>,
    ) -> u32 {
        self.shaped_gradient(
            PaintGradient {
                angle,
                ..PaintGradient::zeroed()
            },
            stops,
        )
    }

    /// Adds gradient `g` (its shape, angle, centre and radii) of `stops`;
    /// its index for [`PaintKind::Gradient`].
    pub fn shaped_gradient(
        &mut self,
        g: PaintGradient,
        stops: impl IntoIterator<Item = (f32, [f32; 4])>,
    ) -> u32 {
        let first = self.stops.len() as u32;
        self.stops
            .extend(stops.into_iter().map(|(offset, color)| PaintStop {
                color,
                offset,
                _pad: [0.0; 3],
            }));
        self.gradients.push(PaintGradient {
            first,
            count: self.stops.len() as u32 - first,
            ..g
        });
        self.gradients.len() as u32 - 1
    }

    pub fn is_empty(&self) -> bool {
        self.quads.is_empty()
    }
}
