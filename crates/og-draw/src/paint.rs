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

/// What a [`PaintQuad`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PaintKind {
    /// A box rounded by `radius`, in `color`.
    Solid = 0,
    /// A box rounded by `radius`, filled by gradient `a` of
    /// [`Paint::gradients`], at `color`'s alpha.
    Gradient = 1,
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
    /// Slug GPU quadratic Bézier vector path (`<Path>`): `p` holds
    /// `[first_curve_row, header_row, bands_count, band_height]` into
    /// [`Paint::path_data`]; `a` packs [`PATH_EVEN_ODD`], [`PATH_FILL`],
    /// [`PATH_STROKE`], [`PATH_GRADIENT`]; `b` is gradient index when
    /// `PATH_GRADIENT` is set; `color` is fill color, `uv` is stroke color,
    /// `radius[0]` is stroke width in CSS px.
    Path = 13,
}

/// [`PaintKind::Path`]'s flags in `a`.
pub const PATH_EVEN_ODD: u32 = 1;
pub const PATH_FILL: u32 = 2;
pub const PATH_STROKE: u32 = 4;
pub const PATH_GRADIENT: u32 = 8;

/// [`PaintRound::invert`] value marking a per-pixel scene-depth occluder record
/// (`rect = [inv_z_x, inv_z_y, inv_z_0, bias]`, `radius = [occluded_alpha, soft, 0, 0]`).
pub const ROUND_DEPTH: u32 = 2;

/// [`PaintKind::Group`]'s flags: cut to the quad's rounded box.
pub const GROUP_SHAPED: u32 = 1;

/// [`PaintKind::Border`]'s flag in `b`: read 4 independent side colours
/// (top, right, bottom, left) from [`Paint::stops`] starting at `a`.
pub const BORDER_FOUR_COLORS: u32 = 16;
/// [`PaintKind::Border`]'s flag in `b`: fill the border ring with gradient `a`
/// of [`Paint::gradients`] instead of `color`.
pub const BORDER_GRADIENT: u32 = 32;
/// [`PaintKind::Border`]'s flag in `b`: draw a circular radial-wipe arc with
/// analytic semicircular endcaps (`wipeRound`).
pub const BORDER_WIPE_ROUND: u32 = 64;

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
pub const BLEND_MASK: u32 = 0x1f;

/// Maximum HDR emissive UI glow multiplier encoded in [`PaintQuad::blend`] bits 25..=31.
pub const GLOW_MAX: f32 = 4.0;

/// Encodes an emissive glow gain (`0.0..=GLOW_MAX`) into 7 bits (`0..=127`).
pub fn pack_glow(glow: f32) -> u8 {
    if !glow.is_finite() || glow <= 0.0 {
        return 0;
    }
    ((glow.clamp(0.0, GLOW_MAX) / GLOW_MAX) * 127.0).round() as u8
}

/// Packs blend mode (bits 0..=4), packed corner shape/mask (bits 5..=12),
/// surface flags (bits 13..=24), and 7-bit emissive glow (bits 25..=31).
pub const fn pack_quad_flags_glow(blend: u8, corner: u8, surface: u16, glow: u8) -> u32 {
    (blend as u32 & BLEND_MASK)
        | ((corner as u32) << 5)
        | (((surface as u32) & 0x0fff) << 13)
        | (((glow as u32) & 0x7f) << 25)
}

/// Packs blend mode (bits 0..=4), packed corner shape/mask (bits 5..=12), and
/// surface flags (bits 13..=24) into [`PaintQuad::blend`].
pub const fn pack_quad_flags(blend: u8, corner: u8, surface: u16) -> u32 {
    pack_quad_flags_glow(blend, corner, surface, 0)
}

/// Extracts the [`PaintBlend`] mode from [`PaintQuad::blend`].
pub const fn unpack_blend(packed: u32) -> u8 {
    (packed & BLEND_MASK) as u8
}

/// Extracts the corner + surface + glow flags (`PaintGpu::f[3]`) from [`PaintQuad::blend`].
pub const fn unpack_fx(packed: u32) -> u32 {
    packed >> 5
}

/// Extracts the 7-bit emissive glow code (`0..=127`) from [`PaintQuad::blend`].
pub const fn unpack_glow(packed: u32) -> u8 {
    ((packed >> 25) & 0x7f) as u8
}

/// How a [`PaintQuad`] blends into what is behind it (in the pass's encoded
/// values): CSS's `mix-blend-mode` and `<Effect>`'s emitter `blend`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum PaintBlend {
    #[default]
    Normal = 0,
    /// Additive (`mix-blend-plus-lighter`, additive particles): `src * a + dst`.
    Add = 1,
    /// Screen (`mix-blend-screen`): `src * a + dst * (1 - src * a)`.
    Screen = 2,
    /// Multiply (`mix-blend-multiply`, multiply particles): exact W3C multiply for UI groups.
    Multiply = 3,
    /// Overlay (`mix-blend-overlay`): programmable composite over captured backdrop.
    Overlay = 4,
    /// Soft light (`mix-blend-soft-light`): programmable composite over captured backdrop.
    SoftLight = 5,
    /// Color dodge (`mix-blend-color-dodge`): programmable composite over captured backdrop.
    ColorDodge = 6,
    /// Darken (`mix-blend-darken`): programmable composite over captured backdrop.
    Darken = 7,
    /// Lighten (`mix-blend-lighten`): programmable composite over captured backdrop.
    Lighten = 8,
    /// Color burn (`mix-blend-color-burn`): programmable composite over captured backdrop.
    ColorBurn = 9,
    /// Hard light (`mix-blend-hard-light`): programmable composite over captured backdrop.
    HardLight = 10,
    /// Difference (`mix-blend-difference`): programmable composite over captured backdrop.
    Difference = 11,
    /// Exclusion (`mix-blend-exclusion`): programmable composite over captured backdrop.
    Exclusion = 12,
    /// Hue (`mix-blend-hue`): non-separable programmable composite over captured backdrop.
    Hue = 13,
    /// Saturation (`mix-blend-saturation`): non-separable programmable composite over captured backdrop.
    Saturation = 14,
    /// Color (`mix-blend-color`): non-separable programmable composite over captured backdrop.
    Color = 15,
    /// Luminosity (`mix-blend-luminosity`): non-separable programmable composite over captured backdrop.
    Luminosity = 16,
}

impl PaintBlend {
    /// Whether this blend mode requires reading destination pixels via a
    /// programmable blend pass (`Overlay` through `Luminosity`).
    pub const fn is_programmable(mode: u8) -> bool {
        mode >= 4 && mode <= 16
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
    /// Clips the group's output by the alpha channel of `texture` (region `uv`
    /// stretched over element-space `rect`), via `UiFilterOp::Image` + `Composite::In`.
    TextureMask {
        texture: crate::TextureHandle,
        uv: [f32; 4],
        rect: [f32; 4],
    },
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

/// A resolved UI material (custom WGSL shader or built-in [`crate::ui::UiBuiltin`])
/// and its per-subtree parameter values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintMaterial {
    pub builtin: crate::ui::UiBuiltin,
    pub shader: crate::ui::UiMaterialHandle,
    pub params: [[f32; 4]; crate::ui::UI_MATERIAL_PARAMS],
}

impl PaintMaterial {
    /// A custom WGSL UI material bound to `shader`.
    pub const fn custom(
        shader: crate::ui::UiMaterialHandle,
        params: [[f32; 4]; crate::ui::UI_MATERIAL_PARAMS],
    ) -> Self {
        Self {
            builtin: crate::ui::UiBuiltin::None,
            shader,
            params,
        }
    }

    /// A built-in GPU UI material (`ui_builtin.wgsl`).
    pub const fn builtin(
        builtin: crate::ui::UiBuiltin,
        params: [[f32; 4]; crate::ui::UI_MATERIAL_PARAMS],
    ) -> Self {
        Self {
            builtin,
            shader: crate::ui::UiMaterialHandle(0),
            params,
        }
    }
}

/// The most groups a paint draws through layers. What an author asked
/// for (a filter, a drop shadow, a material, a programmable blend, a
/// backdrop filter) takes them first; a subtree faded as one (opacity
/// under 1 over more than one child) takes what those leave. A group past
/// it draws without its layer, and the paint warns of it.
pub const GROUP_LAYERS: usize = 32;
/// The most screens of layer the asked-for groups cover together; past
/// it, the rest draw without their layers. A faded subtree's layer is
/// never more than the screen and is not counted.
pub const GROUP_SCREENS: f32 = 4.0;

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

/// The identity of [`Paint::transforms`] (`[a, b, c, d, e, f, g, h]`,
/// representing the 3×3 planar homography `[[a, c, e], [b, d, f], [g, h, 1]]`).
pub const IDENTITY: [f32; 8] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];

/// Whether paint transform `m` has non-zero projective terms (`g` or `h`).
#[inline]
pub fn is_projective(m: &[f32; 8]) -> bool {
    m[6].abs() > 1e-7 || m[7].abs() > 1e-7
}

/// Maps point `(x, y)` through planar homography `m = [a, b, c, d, e, f, g, h]`.
/// Returns `None` when the point lies on or behind the eye plane (`w <= 1e-4`).
#[inline]
pub fn transform_point(m: &[f32; 8], x: f32, y: f32) -> Option<[f32; 2]> {
    let w = m[6] * x + m[7] * y + 1.0;
    if w <= 1e-4 {
        return None;
    }
    Some([
        (m[0] * x + m[2] * y + m[4]) / w,
        (m[1] * x + m[3] * y + m[5]) / w,
    ])
}

/// Projects axis-aligned rectangle `area = [x0, y0, x1, y1]` through planar
/// homography `m`, clipping edges against `w = 1e-4` when a corner falls
/// behind the viewer. Returns `None` only when all four corners are behind.
pub fn transform_bounds(m: &[f32; 8], area: [f32; 4]) -> Option<[f32; 4]> {
    let [x0, y0, x1, y1] = area;
    let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut any = false;
    let mut include = |sx: f32, sy: f32| {
        any = true;
        out[0] = out[0].min(sx);
        out[1] = out[1].min(sy);
        out[2] = out[2].max(sx);
        out[3] = out[3].max(sy);
    };
    if !is_projective(m) {
        for [cx, cy] in corners {
            include(m[0] * cx + m[2] * cy + m[4], m[1] * cx + m[3] * cy + m[5]);
        }
        return Some(out);
    }
    const W_MIN: f32 = 1e-4;
    let ws = corners.map(|[cx, cy]| m[6] * cx + m[7] * cy + 1.0);
    for i in 0..4 {
        let [ax, ay] = corners[i];
        let wa = ws[i];
        if wa > W_MIN {
            include(
                (m[0] * ax + m[2] * ay + m[4]) / wa,
                (m[1] * ax + m[3] * ay + m[5]) / wa,
            );
        }
        let j = (i + 1) & 3;
        let wb = ws[j];
        if (wa > W_MIN) != (wb > W_MIN) {
            let [bx, by] = corners[j];
            let t = ((W_MIN - wa) / (wb - wa)).clamp(0.0, 1.0);
            let cx = ax + (bx - ax) * t;
            let cy = ay + (by - ay) * t;
            include(
                (m[0] * cx + m[2] * cy + m[4]) / W_MIN,
                (m[1] * cx + m[3] * cy + m[5]) / W_MIN,
            );
        }
    }
    any.then_some(out)
}

/// Composes two planar homographies `p * c` (each normalized with `m[2,2] = 1`).
pub fn transform_mul(p: &[f32; 8], c: &[f32; 8]) -> [f32; 8] {
    let [p0, p1, p2, p3, p4, p5, p6, p7] = *p;
    let [c0, c1, c2, c3, c4, c5, c6, c7] = *c;
    let r00 = p0 * c0 + p2 * c1 + p4 * c6;
    let r10 = p1 * c0 + p3 * c1 + p5 * c6;
    let r01 = p0 * c2 + p2 * c3 + p4 * c7;
    let r11 = p1 * c2 + p3 * c3 + p5 * c7;
    let r02 = p0 * c4 + p2 * c5 + p4;
    let r12 = p1 * c4 + p3 * c5 + p5;
    let r20 = p6 * c0 + p7 * c1 + c6;
    let r21 = p6 * c2 + p7 * c3 + c7;
    let r22 = p6 * c4 + p7 * c5 + 1.0;
    if r22.abs() > 1e-8 && (r22 - 1.0).abs() > 1e-7 {
        let inv = 1.0 / r22;
        [
            r00 * inv,
            r10 * inv,
            r01 * inv,
            r11 * inv,
            r02 * inv,
            r12 * inv,
            r20 * inv,
            r21 * inv,
        ]
    } else {
        [r00, r10, r01, r11, r02, r12, r20, r21]
    }
}

/// Exact 3×3 inverse of planar homography `m = [a, b, c, d, e, f, g, h]`,
/// normalized so its bottom-right entry is `1`. Also returns the determinant
/// of the normalized inverse (`det(H^-1)`), used for projective Jacobian AA.
pub fn transform_inverse(m: &[f32; 8]) -> Option<([f32; 8], f32)> {
    let [a, b, c, d, e, f, g, h] = *m;
    let c00 = d - f * h;
    let c01 = -(b - f * g);
    let c02 = b * h - d * g;
    let det = a * c00 + c * c01 + e * c02;
    let c22 = a * d - c * b;
    if det.abs() < 1e-10 || c22.abs() < 1e-10 {
        return None;
    }
    let c10 = -(c - e * h);
    let c11 = a - e * g;
    let c12 = -(a * h - c * g);
    let c20 = c * f - e * d;
    let c21 = -(a * f - e * b);
    let inv_c22 = 1.0 / c22;
    let inv = [
        c00 * inv_c22,
        c01 * inv_c22,
        c10 * inv_c22,
        c11 * inv_c22,
        c20 * inv_c22,
        c21 * inv_c22,
        c02 * inv_c22,
        c12 * inv_c22,
    ];
    let det_inv = (det * det) / (c22 * c22 * c22);
    Some((inv, det_inv))
}

/// The UI's paint: the quads in painter's order and their gradients.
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
    /// Banded Slug quadratic Bézier records (`og_draw::ui::path::write`) for
    /// [`PaintKind::Path`] quads, uploaded after `rounds` in the gradients table.
    pub path_data: Vec<[f32; 4]>,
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
        self.path_data.clone_from(&source.path_data);
        self.alphas.clone_from(&source.alphas);
        self.generation = source.generation;
        self.serial = source.serial;
        self.same_quads_as = source.same_quads_as;
    }
}

impl Paint {
    /// What it draws from its quad `first` on, which stands outside every
    /// group: a paint of its own, for a screen that hides all before it.
    pub fn from_quad(&self, first: usize) -> Paint {
        let mut p = self.clone();
        if first == 0 {
            return p;
        }
        p.quads.drain(..first);
        // Each is listed as what it holds ends, so those before come first.
        let before = p.groups.partition_point(|g| (g.quad as usize) < first);
        p.groups.drain(..before);
        for g in &mut p.groups {
            (g.quad, g.end) = (g.quad - first as u32, g.end - first as u32);
        }
        for q in &mut p.quads {
            if q.kind == PaintKind::Group as u32 {
                q.a -= before as u32;
            }
        }
        // Another paint than the whole, to what keeps one by these.
        p.generation = !self.generation;
        (p.serial, p.same_quads_as) = (0, None);
        p
    }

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
        self.path_data.clear();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_quad_flags_round_trips_all_17_blend_modes() {
        for blend in 0u8..=16 {
            for corner in [0u8, 0x05, 0x59, 0xff] {
                for surface in [0u16, SURFACE_RIM, SURFACE_PIXELATED, 0x0fff] {
                    let packed = pack_quad_flags(blend, corner, surface);
                    assert_eq!(unpack_blend(packed), blend);
                    let fx = unpack_fx(packed);
                    assert_eq!((fx & 0xff) as u8, corner);
                    assert_eq!(((fx >> 8) & 0x0fff) as u16, surface);
                }
            }
        }
        assert!(!PaintBlend::is_programmable(0));
        assert!(!PaintBlend::is_programmable(3));
        for mode in 4u8..=16 {
            assert!(PaintBlend::is_programmable(mode));
        }
        assert!(!PaintBlend::is_programmable(17));
    }

    #[test]
    fn projective_homography_mul_inverse_and_bounds_round_trip() {
        // 2D affine round-trip
        let aff = [1.5, 0.25, -0.4, 0.8, 30.0, -12.0, 0.0, 0.0];
        let (inv_a, det_a) = transform_inverse(&aff).expect("affine invertible");
        assert!((det_a - 1.0 / (1.5 * 0.8 - 0.25 * -0.4)).abs() < 1e-5);
        let prod_a = transform_mul(&aff, &inv_a);
        for (a, b) in prod_a.iter().zip(IDENTITY.iter()) {
            assert!((a - b).abs() < 1e-4, "affine H*H^-1 mismatch: {prod_a:?}");
        }

        // 3D projective homography (simulating rotateY + perspective)
        let proj = [0.92, 0.04, -0.08, 0.96, 120.0, 45.0, -0.0006, 0.0003];
        assert!(is_projective(&proj));
        let (inv_p, _) = transform_inverse(&proj).expect("projective invertible");
        let prod_p = transform_mul(&proj, &inv_p);
        for (a, b) in prod_p.iter().zip(IDENTITY.iter()) {
            assert!(
                (a - b).abs() < 1e-4,
                "projective H*H^-1 mismatch: {prod_p:?}"
            );
        }
        for [x, y] in [[10.0, 20.0], [200.0, 150.0], [-40.0, 80.0]] {
            let [sx, sy] = transform_point(&proj, x, y).unwrap();
            let [ux, uy] = transform_point(&inv_p, sx, sy).unwrap();
            assert!((ux - x).abs() < 1e-3 && (uy - y).abs() < 1e-3);
        }

        // Edge clipping when two corners cross behind the viewer (w <= 1e-4).
        let steep = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -0.02, 0.0];
        let b = transform_bounds(&steep, [0.0, 0.0, 100.0, 50.0]).expect("partially in front");
        assert!(b[0].is_finite() && b[2] > 0.0);
        // Entirely behind viewer returns None.
        assert!(transform_bounds(&steep, [60.0, 0.0, 100.0, 50.0]).is_none());
    }

    #[test]
    fn pack_glow_and_flags_round_trip() {
        assert_eq!(pack_glow(0.0), 0);
        assert_eq!(pack_glow(-1.0), 0);
        assert_eq!(pack_glow(GLOW_MAX), 127);
        assert_eq!(pack_glow(10.0), 127);
        for blend in [0u8, 4, 16] {
            for corner in [0u8, 0x59, 0xff] {
                for surface in [0u16, SURFACE_RIM, 0x0fff] {
                    for glow in [0.0f32, 0.35, 1.4, 4.0] {
                        let g = pack_glow(glow);
                        let packed = pack_quad_flags_glow(blend, corner, surface, g);
                        assert_eq!(unpack_blend(packed), blend);
                        let fx = unpack_fx(packed);
                        assert_eq!((fx & 0xff) as u8, corner);
                        assert_eq!(((fx >> 8) & 0x0fff) as u16, surface);
                        assert_eq!(unpack_glow(packed), g);
                    }
                }
            }
        }
    }
}
