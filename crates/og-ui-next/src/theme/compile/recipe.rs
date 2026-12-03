//! The typed values of the surface dimensions (`material`, `shape`, `frame`,
//! `selection`, `heading`, `pattern`) and the ornament marks, gathered into
//! one [`SurfaceRecipe`].

use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MaterialKind {
    Glass,
    Plastic,
    Flat,
    Wood,
    Pixel,
    Metal,
    Stone,
    Paper,
    Cloth,
    Ink,
    Matte,
}

impl MaterialKind {
    pub(super) fn parse(s: Option<&str>) -> Self {
        match s {
            Some("plastic") => Self::Plastic,
            Some("flat") => Self::Flat,
            Some("wood") => Self::Wood,
            Some("pixel") => Self::Pixel,
            Some("metal") => Self::Metal,
            Some("stone") => Self::Stone,
            Some("paper") => Self::Paper,
            Some("cloth") => Self::Cloth,
            Some("ink") => Self::Ink,
            Some("matte") => Self::Matte,
            _ => Self::Glass,
        }
    }

    /// The neutral chroma this material allows by default, so its surfaces
    /// carry its tint (warm wood, violet dusk, lavender, parchment).
    pub(super) fn neutral_chroma(self) -> f32 {
        match self {
            Self::Wood => 0.088,
            Self::Pixel | Self::Paper => 0.084,
            Self::Glass | Self::Plastic => 0.068,
            Self::Flat | Self::Cloth => 0.058,
            Self::Stone | Self::Metal | Self::Ink | Self::Matte => 0.045,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShapeKind {
    Round,
    Soft,
    Sharp,
    Cut,
    Cut4,
    Pixel,
    Brush,
}

impl ShapeKind {
    pub(super) fn parse(s: Option<&str>) -> Self {
        match s {
            Some("round") => Self::Round,
            Some("sharp") => Self::Sharp,
            Some("cut") => Self::Cut,
            Some("cut4") => Self::Cut4,
            Some("pixel") => Self::Pixel,
            Some("brush") => Self::Brush,
            _ => Self::Soft,
        }
    }

    /// The GPU corner-shape utility for buttons, cards, plates and controls.
    pub(super) fn corner_class(self, material: MaterialKind) -> &'static str {
        match self {
            Self::Cut => "corner-cut",
            Self::Cut4 => "corner-cut4",
            Self::Pixel => "corner-pixel pixelated",
            Self::Round => "corner-squircle",
            Self::Soft if material == MaterialKind::Wood => "corner-round",
            Self::Soft | Self::Sharp | Self::Brush => "corner-round",
        }
    }

    /// The GPU corner-shape utility for panels and dialogs.
    pub(super) fn panel_corner_class(self, material: MaterialKind) -> &'static str {
        match (self, material) {
            (Self::Cut, _) => "corner-cut",
            (Self::Cut4, _) => "corner-cut4",
            (Self::Pixel, _) => "corner-pixel pixelated",
            (Self::Round, _) => "corner-squircle",
            (_, MaterialKind::Wood) => "corner-scoop",
            _ => "corner-round",
        }
    }

    /// Non-zero geometric radii that feed `@paint`'s SDF corner shapes.
    pub(super) fn radius_table(self) -> Value {
        match self {
            // Cut: a 2-corner (top-left, bottom-right) chamfer; real radii draw the 45° bevels.
            Self::Cut => json!({
                "control": 6, "field": 8, "block": 8, "button": 10,
                "card": 12, "panel": 16, "sheet": 20, "capsule": 9999
            }),
            // Cut4: a 4-corner 45° chamfer on panels, dialogs and buttons.
            Self::Cut4 => json!({
                "control": 5, "field": 6, "block": 8, "button": 8,
                "card": 10, "panel": 14, "sheet": 16, "capsule": 9999
            }),
            // Pixel: staircase corners; the capsule stays stepped too.
            Self::Pixel => json!({
                "control": 4, "field": 4, "block": 6, "button": 6,
                "card": 6, "panel": 8, "sheet": 8, "capsule": 4
            }),
            // Round: squircle radii.
            Self::Round => json!({
                "control": 10, "field": 12, "block": 14, "button": 14,
                "card": 18, "panel": 22, "sheet": 28, "capsule": 9999
            }),
            Self::Soft => json!({
                "control": 5, "field": 7, "block": 8, "button": 8,
                "card": 10, "panel": 14, "sheet": 18, "capsule": 9999
            }),
            Self::Sharp => json!({
                "control": 1, "field": 2, "block": 2, "button": 2,
                "card": 2, "panel": 3, "sheet": 4, "capsule": 2
            }),
            Self::Brush => json!({
                "control": 4, "field": 5, "block": 6, "button": 6,
                "card": 8, "panel": 10, "sheet": 14, "capsule": 9999
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameKind {
    Glass,
    Lipped,
    Line,
    Flat,
    /// Smoked hairline glass with a lit leading edge (tactical HUDs).
    Edge,
    /// Gold-gradient hairlines with filigree and a slanted gold selection
    /// (the anime dark-gold look).
    Gilt,
}

impl FrameKind {
    pub(super) fn parse(s: Option<&str>) -> Self {
        match s {
            Some("lipped") => Self::Lipped,
            Some("line") => Self::Line,
            Some("flat") => Self::Flat,
            Some("edge") => Self::Edge,
            Some("gilt") => Self::Gilt,
            _ => Self::Glass,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectionKind {
    Default,
    Ribbon,
    Sticker,
    Cursor,
    Underline,
    /// A lit bar down the current entry's start edge over a fading wash.
    Bar,
}

impl SelectionKind {
    pub(super) fn parse(s: Option<&str>) -> Self {
        match s {
            Some("ribbon") => Self::Ribbon,
            Some("sticker") => Self::Sticker,
            Some("cursor") => Self::Cursor,
            Some("underline") => Self::Underline,
            Some("bar") => Self::Bar,
            _ => Self::Default,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadingKind {
    Default,
    Slant,
    Drop,
    Engraved,
    Glow,
    Outline,
}

impl HeadingKind {
    pub(super) fn parse(s: Option<&str>) -> Self {
        match s {
            Some("slant") => Self::Slant,
            Some("drop") => Self::Drop,
            Some("engraved") => Self::Engraved,
            Some("glow") => Self::Glow,
            Some("outline") => Self::Outline,
            _ => Self::Default,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PatternKind {
    None,
    SpeedLines,
    Stripes,
    Sunburst,
    Grain,
    Grid,
    Scanlines,
}

impl PatternKind {
    pub(super) fn parse(s: Option<&str>) -> Self {
        match s {
            Some("speed-lines") => Self::SpeedLines,
            Some("stripes") => Self::Stripes,
            Some("sunburst") => Self::Sunburst,
            Some("grain") => Self::Grain,
            Some("grid") => Self::Grid,
            Some("scanlines") => Self::Scanlines,
            _ => Self::None,
        }
    }
}

/// The GPU marks (`surface-brackets`, `surface-filigree`, `surface-ticks`) a
/// recipe's ornament picks draw on a surface. Filigree/runes are restricted to
/// top-level `panel` frames so small nested cards never get spammed with dots.
pub(super) fn ornament_marks(recipe: &Map<String, Value>, slot: &str) -> &'static str {
    match recipe
        .get("ornament")
        .and_then(|o| o.get(slot))
        .and_then(Value::as_str)
    {
        Some("brackets" | "notch") => "surface-brackets",
        Some("filigree" | "runes") if slot == "panel" => "surface-filigree",
        Some("bar" | "tab" | "studs") if slot != "slot" => "surface-ticks",
        _ => "",
    }
}

/// One value per surface dimension, with the recipe facts (ornament marks,
/// tone, effects, motion) the slots read.
pub(super) struct SurfaceRecipe {
    /// Marks on panels and dialogs, on plates (HUD readouts, cards), and on slots.
    pub(super) panel_marks: &'static str,
    pub(super) plate_marks: &'static str,
    pub(super) slot_marks: &'static str,
    pub(super) material: MaterialKind,
    pub(super) shape: ShapeKind,
    pub(super) frame: FrameKind,
    pub(super) selection: SelectionKind,
    pub(super) heading: HeadingKind,
    pub(super) pattern: PatternKind,
    pub(super) dark: bool,
    pub(super) has_glow: bool,
    pub(super) is_pixel: bool,
    pub(super) is_stepped: bool,
    pub(super) heavy_display: bool,
    pub(super) switch_motion: String,
}
