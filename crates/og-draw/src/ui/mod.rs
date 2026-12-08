//! The UI's draw vocabulary beside the paint arena ([`crate::paint`]): the
//! blend modes, built-in and custom materials and filters a paint group
//! draws through, and vector paths.

pub mod filter;
pub mod path;

pub use filter::{
    UiFilter, UiFilterComposite, UiFilterInput, UiFilterOp, UiFilterPrimitive, UiLight, UiTransfer,
};
pub use path::{UiFillRule, UiPath, flatten_cubic, parse_svg_path, polylines};

/// How a texture's stored texels turn to stand upright: EXIF orientation
/// 1 to 8 (EXIF 2.32 tag 0x0112; TIFF 6 §Orientation) as the turn a
/// displayed point takes back to the stored one. Bit 0 flips x, bit 1
/// flips y, bit 2 swaps the axes first (a quarter turn or a transpose,
/// which swaps the natural width and height); 0 is upright. A scene keeps
/// each texture's (og-render's `RenderScene::set_texture_orientation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct UiOrientation(u8);

impl UiOrientation {
    pub const UPRIGHT: UiOrientation = UiOrientation(0);

    /// From an EXIF orientation value; anything but 2 to 8 is upright.
    pub fn from_exif(value: u32) -> UiOrientation {
        UiOrientation(match value {
            2 => 0b001,
            3 => 0b011,
            4 => 0b010,
            5 => 0b100,
            6 => 0b110,
            7 => 0b111,
            8 => 0b101,
            _ => 0,
        })
    }

    /// Its three bits.
    pub fn bits(self) -> u8 {
        self.0
    }

    /// Whether the axes swap: a quarter turn or a transpose.
    pub fn transposed(self) -> bool {
        self.0 & 4 != 0
    }

    /// A stored size, as it stands upright.
    pub fn size(self, stored: [f32; 2]) -> [f32; 2] {
        if self.transposed() {
            [stored[1], stored[0]]
        } else {
            stored
        }
    }

    /// The stored fraction of the image under displayed fraction `f`.
    pub fn stored(self, f: [f32; 2]) -> [f32; 2] {
        let mut t = if self.transposed() { [f[1], f[0]] } else { f };
        if self.0 & 1 != 0 {
            t[0] = 1.0 - t[0];
        }
        if self.0 & 2 != 0 {
            t[1] = 1.0 - t[1];
        }
        t
    }
}

/// How a paint group's or a filter's colour combines with what is under
/// it (CSS `mix-blend-mode`, Compositing and Blending 1 §5.3): its
/// discriminant is the code `ui_blend_modes.wgsl` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UiBlend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Add,
    Overlay,
    SoftLight,
    ColorDodge,
    Darken,
    Lighten,
    ColorBurn,
    HardLight,
    Difference,
    Exclusion,
    /// The non-separable modes (Compositing and Blending 1 §10.2): the
    /// source's hue, saturation, both, or luminosity over the backdrop's.
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// The built-in materials a paint group draws through
/// ([`crate::paint::PaintMaterial`], `ui_builtin.wgsl`); its `params` in the
/// order each lists, the time the UI clock's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UiBuiltin {
    /// The layer as drawn.
    #[default]
    None,
    /// [threshold 0–1, edge width, noise scale (CSS px), _], [edge colour].
    Dissolve,
    /// [position 0–1 across the diagonal, width, angle (rad), intensity],
    /// [colour]; a negative position sweeps by the clock (speed −position).
    Shine,
    /// [scanline spacing (CSS px), flicker 0–1, chromatic split (CSS px),
    /// scanline strength], [tint].
    Hologram,
    /// [strength 0–1, slice height (CSS px), split (CSS px), rate (Hz)].
    Glitch,
    /// [amplitude (CSS px), wavelength (CSS px), speed (CSS px/s), _],
    /// [centre x, y as fractions].
    Ripple,
    /// [cell size (CSS px)].
    Pixelate,
    /// [hue (rad), saturation, brightness, grayscale 0–1].
    ColorAdjust,
    /// [width (CSS px), _, _, _], [colour]: an outline of the layer's alpha.
    Outline,
    /// [radius (CSS px)]: a layer blur.
    Blur,
    /// [r row], [g row], [b row], [opacity, _, _, _]: a colour matrix as
    /// CSS's filter functions compose (Filter Effects 1 §13) over straight
    /// sRGB-encoded colour, alpha times the opacity.
    ColorMatrix,
    /// [offset x, offset y (CSS px), blur (CSS, the Gaussian's standard
    /// deviation half of it), _], [colour]: a shadow of the layer's alpha
    /// under it (CSS's `drop-shadow()`).
    DropShadow,
}

/// The most parameter vectors a material reads.
pub const UI_MATERIAL_PARAMS: usize = 4;

/// A scene's custom UI material (og-render's `RenderScene::add_ui_material`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UiMaterialHandle(pub u32);

impl UiMaterialHandle {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
