//! The `shape` dimension: the radius table its value sets.

use serde_json::{Value, json};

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
    pub(super) fn parse(s: &str) -> Self {
        match s {
            "round" => Self::Round,
            "sharp" => Self::Sharp,
            "cut" => Self::Cut,
            "cut4" => Self::Cut4,
            "pixel" => Self::Pixel,
            "brush" => Self::Brush,
            _ => Self::Soft,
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
