//! Typed Surface Recipe Compiler: compiles a resolved theme recipe's
//! dimensions (`color`, `material`, `shape`, `frame`, `selection`, `heading`,
//! `pattern`, `effects`, `type`, `motion`, `sound`, `icons`, `density`,
//! `layout`) into a complete, coherent, dual-scheme (Light & Dark) native Pack
//! Layer driven by GPU SDF corner shapes and surface shaders — with zero
//! 55-hole string macros, zero polarity lock-in, and zero unused procedural PNGs.

use super::color::*;
use super::*;
use crate::pack::Scheme;

/// The dimensions that carry slot classes or inline layout defaults.
pub const SLOT_DIMENSIONS: [&str; 5] = ["frame", "selection", "pattern", "heading", "layout"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MaterialKind {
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
    fn parse(s: Option<&str>) -> Self {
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

    /// Default ambient neutral chroma allowance for this material so themed
    /// surfaces carry authentic warmth, dusk-violet, lavender or parchment tint.
    fn neutral_chroma(self) -> f32 {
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
enum ShapeKind {
    Round,
    Soft,
    Sharp,
    Cut,
    Cut4,
    Pixel,
    Brush,
}

impl ShapeKind {
    fn parse(s: Option<&str>) -> Self {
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

    /// GPU corner-shape utility for panels/buttons/cards/controls.
    fn corner_class(self, material: MaterialKind) -> &'static str {
        match self {
            Self::Cut => "corner-cut",
            Self::Cut4 => "corner-cut4",
            Self::Pixel => "corner-pixel pixelated",
            Self::Round => "corner-squircle",
            Self::Soft if material == MaterialKind::Wood => "corner-round",
            Self::Soft | Self::Sharp | Self::Brush => "corner-round",
        }
    }

    /// GPU corner-shape utility for major framed panels & dialogs.
    fn panel_corner_class(self, material: MaterialKind) -> &'static str {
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
    fn radius_table(self) -> Value {
        match self {
            // Cut (2-corner TL+BR chamfer) needs real radii for visible 45° bevels!
            Self::Cut => json!({
                "control": 6, "field": 8, "block": 8, "button": 10,
                "card": 12, "panel": 16, "sheet": 20, "capsule": 9999
            }),
            // Cut4 (4-corner 45° chamfer across panels, dialogs, AND buttons)
            Self::Cut4 => json!({
                "control": 5, "field": 6, "block": 8, "button": 8,
                "card": 10, "panel": 14, "sheet": 16, "capsule": 9999
            }),
            // Pixel staircase corners (never capsule round!)
            Self::Pixel => json!({
                "control": 4, "field": 4, "block": 6, "button": 6,
                "card": 6, "panel": 8, "sheet": 8, "capsule": 4
            }),
            // Juicy squircle / toy plastic radii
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
enum FrameKind {
    Glass,
    Lipped,
    Line,
    Flat,
    /// Smoked hairline glass with a lit leading edge (tactical HUDs).
    Edge,
}

impl FrameKind {
    fn parse(s: Option<&str>) -> Self {
        match s {
            Some("lipped") => Self::Lipped,
            Some("line") => Self::Line,
            Some("flat") => Self::Flat,
            Some("edge") => Self::Edge,
            _ => Self::Glass,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectionKind {
    Default,
    Ribbon,
    Sticker,
    Cursor,
    Underline,
    /// A lit bar down the current entry's start edge over a fading wash.
    Bar,
}

impl SelectionKind {
    fn parse(s: Option<&str>) -> Self {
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
enum HeadingKind {
    Default,
    Slant,
    Drop,
    Engraved,
    Glow,
    Outline,
}

impl HeadingKind {
    fn parse(s: Option<&str>) -> Self {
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
enum PatternKind {
    None,
    SpeedLines,
    Stripes,
    Sunburst,
    Grain,
    Grid,
    Scanlines,
}

impl PatternKind {
    fn parse(s: Option<&str>) -> Self {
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

/// The GPU marks (`surface-brackets`, `surface-filigree`) a recipe's
/// ornament picks draw on a surface: `brackets` and the filigree family
/// (`filigree`, `runes`) map to marks; the others draw none.
fn ornament_marks(recipe: &Map<String, Value>, slot: &str) -> &'static str {
    match recipe
        .get("ornament")
        .and_then(|o| o.get(slot))
        .and_then(Value::as_str)
    {
        Some("brackets") => "surface-brackets",
        Some("filigree" | "runes") => "surface-filigree",
        _ => "",
    }
}

struct SurfaceRecipe {
    /// Marks on panels and dialogs, on plates (HUD readouts, cards), and on slots.
    panel_marks: &'static str,
    plate_marks: &'static str,
    slot_marks: &'static str,
    material: MaterialKind,
    shape: ShapeKind,
    frame: FrameKind,
    selection: SelectionKind,
    heading: HeadingKind,
    pattern: PatternKind,
    has_glow: bool,
    is_pixel: bool,
    is_stepped: bool,
    switch_motion: String,
}

impl SurfaceRecipe {
    /// Compile the typed surface dimensions into complete, coherent Pack Slots
    /// covering every UI control, screen chrome, HintBar, InputGlyph, Tile,
    /// Card, Radial, Dialog, Sheet, Tooltip, and Menu — in BOTH Light and Dark.
    fn compile_variants(&self, out: &mut Map<String, Value>) {
        let mut set = |slot: &str, classes: String| {
            out.insert(
                slot.to_owned(),
                Value::String(
                    classes
                        .split_ascii_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
            );
        };

        let c = self.shape.corner_class(self.material);
        let cp = self.shape.panel_corner_class(self.material);
        let (pm, lm, sm) = (self.panel_marks, self.plate_marks, self.slot_marks);
        let is_anime = self.shape == ShapeKind::Cut
            && self.material == MaterialKind::Glass
            && self.frame == FrameKind::Glass;
        let step_t = if self.is_stepped {
            "transition duration-0"
        } else {
            "transition duration-instant"
        };
        let pop_motion = if self.is_stepped {
            "transition duration-0"
        } else {
            "transition duration-instant ease-out starting:opacity-0 starting:scale-95 starting:-translate-y-1 exit:opacity-0 exit:duration-90"
        };
        let tip_motion = if self.is_stepped {
            "transition duration-0"
        } else {
            "transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90"
        };
        let btn_radius = match (self.frame, self.material, self.shape) {
            (FrameKind::Lipped, MaterialKind::Plastic, _) => "rounded-capsule",
            _ => "rounded-button",
        };
        let chip_radius = match self.shape {
            ShapeKind::Pixel | ShapeKind::Cut4 | ShapeKind::Cut | ShapeKind::Sharp => {
                "rounded-control"
            }
            _ => "rounded-capsule",
        };
        let label_type = match (self.frame, self.material) {
            (FrameKind::Line, _) => "font-bold uppercase tracking-label",
            (FrameKind::Edge, _) => "font-display font-semibold uppercase tracking-label",
            (FrameKind::Lipped, MaterialKind::Plastic) => "font-display font-bold",
            (FrameKind::Lipped, MaterialKind::Flat) => "font-display font-bold",
            (_, MaterialKind::Wood) => "font-display font-bold",
            (_, MaterialKind::Pixel) => "font-display",
            _ if is_anime => "font-display font-semibold tracking-wide",
            _ => "font-semibold",
        };

        // 0. Focus ring tailored to each theme's tactile & visual character
        set(
            "Focus.ring",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => {
                    "outline-regular outline-focus outline-offset-2 shadow-glow-sm shadow-focus/65 transition duration-instant".into()
                }
                (_, MaterialKind::Wood) => {
                    "outline-regular outline-gold outline-offset-2 transition duration-instant".into()
                }
                (_, MaterialKind::Pixel) => "outline-regular outline-focus outline-offset-1".into(),
                (FrameKind::Edge, _) => {
                    "outline-regular outline-focus outline-offset-2 shadow-glow-sm shadow-focus/40 transition duration-instant".into()
                }
                _ if is_anime => {
                    "outline-regular outline-focus outline-offset-2 shadow-glow-sm shadow-focus/45 transition duration-instant".into()
                }
                _ => "outline-thick outline-focus outline-offset-2 transition duration-instant".into(),
            },
        );

        // Surface fill + border + GPU material shading per material/frame combo.
        let (panel_surface, plate_surface, well_surface, tile_surface) = match (
            self.frame,
            self.material,
        ) {
            // Cyberpunk Luminous Lines (Neon): dark/ice translucent glass + crisp scanlines + cyan-to-magenta gradient rim
            (FrameKind::Line, _) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-scanlines text-fg shadow-panel border-regular border-gradient-[linear-gradient(135deg,var(--color-accent),var(--color-focus)/85)]"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim text-fg shadow-plate inset-ring-hairline inset-ring-accent/75"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-accent/55"
                ),
                format!(
                    "{c} rounded-card bg-tile text-fg shadow-sunk inset-ring-hairline inset-ring-accent/55 {step_t} hover:inset-ring-accent hover:shadow-glow-sm active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent selected:shadow-glow"
                ),
            ),
            // Tactical Telemetry Glass: smoked low-tint glass, hairline steel edge, GPU corner brackets.
            (FrameKind::Edge, _) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-grain {pm} text-fg shadow-panel inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin backdrop-saturate-150 surface-rim {lm} text-fg shadow-plate inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted"
                ),
                format!(
                    "{c} rounded-card bg-tile {sm} text-fg shadow-sunk inset-ring-hairline inset-ring-border {step_t} hover:inset-ring-accent hover:brightness-110 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent-hi selected:shadow-glow-sm selected:shadow-accent-hi/40"
                ),
            ),
            // Glossy Toy Plastic (Candy): squircle + corner-hugging 3D bottom lip + top specular rim
            (FrameKind::Lipped, MaterialKind::Plastic) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-surface-raised to-surface surface-lip surface-rim text-fg shadow-panel inset-ring-regular inset-ring-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim text-fg shadow-plate inset-ring-regular inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-tile surface-bevel text-fg shadow-sunk inset-ring-regular inset-ring-border {step_t} hover:inset-ring-accent hover:scale-105 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent selected:shadow-slot-selected"
                ),
            ),
            // Chunky Comic (Cartoon): bold ink-black comic outlines (`border-border-strong`), subtle halftone shading, tactile comic lip
            (FrameKind::Lipped, _) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-surface-raised to-surface surface-lip surface-halftone text-fg border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-panel"
                ),
                format!(
                    "{c} rounded-card bg-surface-raised surface-lip text-fg border-regular border-border-strong inset-ring-hairline inset-ring-lit shadow-plate"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg border-regular border-border-strong shadow-sunk"
                ),
                format!(
                    "{c} rounded-card bg-tile surface-bevel text-fg inset-ring-regular inset-ring-border-strong shadow-sunk {step_t} hover:inset-ring-accent hover:scale-105 active:bg-tile-pressed selected:inset-ring-thick selected:inset-ring-accent"
                ),
            ),
            // High Fantasy Carved Walnut & Burnished Gold (scheme-adaptive metallic gold gradient bezel!)
            (_, MaterialKind::Wood) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel surface-rim {pm} text-fg border-regular border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold),var(--color-gold)/65)] shadow-panel inset-ring-hairline inset-ring-gold/30"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-surface-raised to-layer-2 surface-wood surface-bevel text-fg border-hairline border-gold/55 shadow-plate"
                ),
                format!(
                    "{c} rounded-card bg-well surface-wood text-fg shadow-sunk inset-ring-hairline inset-ring-gold/40"
                ),
                // Single crisp inset-ring so Tile.rarity.* NEVER collides with an outer border!
                format!(
                    "{c} rounded-card bg-tile surface-bevel text-fg shadow-sunk inset-ring-hairline inset-ring-gold/45 {step_t} hover:inset-ring-gold hover:brightness-110 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-gold selected:shadow-glow-sm"
                ),
            ),
            // Retro Pixel RPG: staircase pixel corners + nearest-neighbor + hard pixel shadow
            (_, MaterialKind::Pixel) => (
                format!(
                    "{cp} rounded-panel bg-surface surface-bevel text-fg border-thick border-border-strong shadow-panel inset-ring-hairline inset-ring-lit"
                ),
                format!(
                    "{c} rounded-card bg-surface-raised surface-bevel text-fg border-regular border-border-strong shadow-plate"
                ),
                format!(
                    "{c} rounded-card bg-well surface-bevel text-fg border-regular border-border shadow-sunk"
                ),
                format!(
                    "{c} rounded-card bg-tile surface-bevel text-fg shadow-sunk inset-ring-regular inset-ring-border-strong {step_t} hover:inset-ring-accent active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-gold"
                ),
            ),
            // Anime Dark-Gold Sanctum Glass (Honkai: Star Rail / Hades II / Wuthering Waves): indigo-ink
            // velvet glass, champagne-bronze flowing gradient hairline and GPU filigree.
            _ if is_anime => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim {pm} text-fg shadow-panel border-hairline border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold)/70,var(--color-gold)/20,var(--color-gold)/75)]"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim {lm} text-fg shadow-plate inset-ring-hairline inset-ring-gold/35"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-gold/20"
                ),
                format!(
                    "{c} rounded-card bg-tile {sm} text-fg shadow-sunk inset-ring-hairline inset-ring-gold/30 {step_t} hover:inset-ring-gold hover:shadow-glow-sm hover:shadow-gold/30 hover:brightness-105 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-gold selected:shadow-glow-sm selected:shadow-gold/40"
                ),
            ),
            // Modern Frosted Glass (Default)
            _ => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-grain {pm} text-fg shadow-panel inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim {lm} text-fg shadow-plate inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted"
                ),
                format!(
                    "{c} rounded-card bg-tile text-fg shadow-sunk inset-ring-hairline inset-ring-border {step_t} hover:inset-ring-rim-strong hover:brightness-105 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent selected:shadow-slot-selected"
                ),
            ),
        };

        // 1. Panels, Plates, Wells, Avatars, Empty States
        set("Panel.frame", format!("p-panel {panel_surface}"));
        set("Panel.frame.tight", "p-panel-tight".into());
        set("Panel.frame.flush", "p-0".into());
        set(
            "Panel.frame.plate",
            format!("p-panel-tight {plate_surface}"),
        );
        set(
            "Panel.title",
            match (self.frame, self.material) {
                (FrameKind::Edge, _) => {
                    "font-display text-title font-bold leading-tight uppercase tracking-label text-fg".into()
                }
                (FrameKind::Line, _) => {
                    "font-display text-title font-bold leading-tight uppercase tracking-label text-accent-ink text-shadow-glow".into()
                }
                (_, MaterialKind::Wood) => {
                    "font-display text-title font-bold leading-tight tracking-wide text-gold text-shadow-lift".into()
                }
                (FrameKind::Lipped, MaterialKind::Flat) => {
                    "font-display text-title font-black leading-tight text-fg".into()
                }
                _ if is_anime => {
                    "font-display italic text-title font-bold leading-tight tracking-wide text-fg text-shadow-lift".into()
                }
                _ => "font-display text-title font-bold leading-tight text-fg".into(),
            },
        );
        set(
            "Plate.frame",
            format!("px-plate-x py-plate-y {plate_surface}"),
        );
        set(
            "Plate.frame.tight",
            "px-plate-tight-x py-plate-tight-y".into(),
        );
        // Generous tag clearance for Pixel/Comic borders so titles NEVER collide with edges!
        set(
            "Plate.frame.tag",
            if self.is_pixel || self.frame == FrameKind::Lipped {
                "px-3 py-1".into()
            } else {
                "px-plate-tag-x py-plate-tag-y".into()
            },
        );
        set("Plate.frame.flush", "p-0".into());
        set("Well.frame", format!("p-md {well_surface}"));
        set("Avatar.frame", format!("overflow-hidden {tile_surface}"));
        set(
            "EmptyState.frame",
            format!("flex-col items-center justify-center gap-2 p-xl {well_surface} text-fg-muted"),
        );

        // 2. Dialog, Sheet, Menu, Popover, Command, Select, Tooltip
        set(
            "Dialog.scrim",
            if self.is_pixel {
                "absolute inset-0 bg-scrim".into()
            } else {
                "absolute inset-0 bg-scrim backdrop-blur-thin".into()
            },
        );
        set(
            "Dialog.frame",
            format!(
                "@Layout.pane flex-col gap-3 w-pane-sm max-w-full max-h-full overflow-hidden m-auto p-xl {panel_surface}"
            ),
        );
        set(
            "Dialog.title",
            match (self.frame, self.material) {
                (FrameKind::Edge, _) => {
                    "font-display text-title font-bold leading-tight uppercase tracking-label text-fg".into()
                }
                (FrameKind::Line, _) => {
                    "font-display text-title font-bold leading-tight uppercase tracking-label text-accent-ink text-shadow-glow".into()
                }
                (_, MaterialKind::Wood) => {
                    "font-display text-title font-bold leading-tight text-gold".into()
                }
                _ if is_anime => {
                    "font-display italic text-title font-bold leading-tight tracking-wide text-fg".into()
                }
                _ => "font-display text-title font-bold leading-tight text-fg".into(),
            },
        );
        set(
            "Dialog.body",
            "text-base leading-normal text-fg-muted".into(),
        );
        set(
            "Sheet.frame",
            format!(
                "@Layout.pane flex-col gap-md w-full max-w-pane-lg max-h-full mx-auto mt-auto px-safe-gutter pt-sm pb-safe-gutter overflow-hidden {panel_surface} rounded-b-none {}",
                if self.is_stepped {
                    "transition duration-0 starting:opacity-0 exit:opacity-0 exit:duration-0"
                } else {
                    "transition ease-out duration-base starting:translate-y-12 starting:opacity-0 exit:translate-y-12 exit:opacity-0 exit:duration-fast exit:ease-exit"
                }
            ),
        );
        set(
            "Sheet.grabber",
            format!("self-center w-10 h-1.5 my-xs {chip_radius} bg-fg-subtle opacity-dim"),
        );
        set(
            "Popover.frame",
            format!(
                "@Layout.pane flex-col gap-2 w-pane-xs overflow-hidden p-3 {plate_surface} shadow-float {pop_motion}"
            ),
        );
        set(
            "Menu.frame",
            format!(
                "@Layout.pane flex-col w-pane-xs overflow-hidden p-1 {plate_surface} shadow-float {pop_motion}"
            ),
        );
        set(
            "Menu.item",
            format!(
                "flex-row items-center gap-2.5 min-h-control px-3 {c} rounded-control text-sm {label_type} text-fg {step_t} hover:bg-hover focus:bg-hover active:bg-pressed disabled:text-fg-subtle"
            ),
        );
        let group_label = match (self.frame, self.material) {
            (FrameKind::Line, _) => {
                "px-3 pt-2 pb-1 text-xs font-bold uppercase tracking-label text-accent-ink"
            }
            (_, MaterialKind::Wood) => {
                "px-3 pt-2 pb-1 font-display text-xs font-bold uppercase tracking-wide text-gold"
            }
            (_, MaterialKind::Pixel) => {
                "px-3 pt-2 pb-1 font-display text-xs font-bold uppercase text-fg-muted"
            }
            _ => "px-3 pt-2 pb-1 text-xs font-bold uppercase tracking-label text-fg-muted",
        };
        set("Menu.label", group_label.into());
        set("Command.label", group_label.into());
        set(
            "Command.frame",
            format!(
                "@Layout.pane flex-col gap-2 w-full max-w-pane-sm max-h-full overflow-hidden p-2 {plate_surface} shadow-float {tip_motion}"
            ),
        );
        set(
            "Tooltip.frame",
            format!(
                "max-w-64 px-2.5 py-1.5 {plate_surface} rounded-control text-xs font-semibold shadow-float {tip_motion}"
            ),
        );
        set(
            "Tooltip.arrow",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => {
                    "size-2 rotate-45 bg-plate-lo inset-ring-hairline inset-ring-accent/75".into()
                }
                (FrameKind::Lipped, MaterialKind::Flat) => {
                    "size-2 rotate-45 bg-surface-raised border-hairline border-border-strong".into()
                }
                (FrameKind::Lipped, MaterialKind::Plastic) => {
                    "size-2 rotate-45 bg-surface-raised inset-ring-hairline inset-ring-border"
                        .into()
                }
                (_, MaterialKind::Wood) => {
                    "size-2 rotate-45 bg-surface-raised border-hairline border-gold/55".into()
                }
                (_, MaterialKind::Pixel) => {
                    "size-2 rotate-45 bg-surface-raised border-hairline border-border-strong".into()
                }
                _ => "size-2 rotate-45 bg-plate-lo inset-ring-hairline inset-ring-border".into(),
            },
        );

        // 3. Buttons (100% coherent corner geometry across neutral, primary, danger, warning, outline!)
        let (btn_base, btn_primary, btn_danger, btn_warning) = match (self.frame, self.material) {
            (FrameKind::Edge, _) => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-rim shadow-raise inset-ring-hairline inset-ring-border-strong {step_t} hover:from-raised-hover-hi hover:to-raised-hover-lo hover:inset-ring-accent hover:text-accent-ink active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-accent selected:bg-none selected:bg-accent-surface selected:inset-ring-regular selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-accent-hi/50 active:brightness-95 active:translate-y-0 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/45 active:brightness-95 active:translate-y-0 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 active:brightness-95"
                ),
            ),
            (FrameKind::Line, _) => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-plate-hi to-plate-lo surface-rim shadow-plate inset-ring-regular inset-ring-accent/75 {step_t} hover:inset-ring-accent hover:text-accent-ink hover:shadow-glow-sm active:bg-accent-surface aria-pressed:bg-accent-surface aria-pressed:inset-ring-accent selected:bg-accent-surface selected:inset-ring-accent disabled:text-fg-subtle disabled:opacity-50 aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-glow-sm shadow-accent/50 inset-ring-regular inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow active:brightness-95 active:translate-y-0"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-glow-sm shadow-danger/50 inset-ring-regular inset-ring-lit hover:brightness-110 hover:-translate-y-px active:brightness-95 active:translate-y-0"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim inset-ring-regular inset-ring-lit hover:brightness-110 active:brightness-95"
                ),
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-surface-raised to-layer-3 surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-border-strong {step_t} hover:brightness-105 hover:scale-105 hover:shadow-raise-hover active:scale-press active:shadow-held aria-pressed:bg-accent-surface aria-pressed:inset-ring-accent selected:bg-accent-surface selected:inset-ring-accent disabled:text-fg-subtle disabled:opacity-50 aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:scale-105 active:scale-press"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:scale-105 active:scale-press"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:scale-105 active:scale-press"
                ),
            ),
            (FrameKind::Lipped, _) => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise {step_t} hover:brightness-105 hover:scale-105 active:translate-y-0.5 active:shadow-none aria-pressed:bg-accent-surface selected:bg-accent-surface disabled:text-fg-subtle disabled:opacity-50 aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise hover:brightness-110 hover:scale-105 active:translate-y-0.5 active:shadow-none"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise hover:brightness-110 hover:scale-105 active:translate-y-0.5 active:shadow-none"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise hover:brightness-110 hover:scale-105 active:translate-y-0.5 active:shadow-none"
                ),
            ),
            (_, MaterialKind::Wood) => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-wood surface-bevel border-hairline border-gold/60 shadow-raise {step_t} hover:border-gold hover:brightness-110 active:bg-raised-pressed active:shadow-held aria-pressed:bg-accent-surface aria-pressed:border-gold selected:bg-accent-surface selected:border-gold disabled:text-fg-subtle disabled:opacity-50 aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-bevel surface-rim border-hairline border-gold shadow-raise hover:brightness-110 hover:shadow-glow-sm hover:shadow-gold/35 active:brightness-95 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-bevel surface-rim border-hairline border-danger-border shadow-raise hover:brightness-110 active:brightness-95"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-bevel surface-rim border-hairline border-gold shadow-raise hover:brightness-110 active:brightness-95"
                ),
            ),
            (_, MaterialKind::Pixel) => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-raised-lo surface-bevel border-regular border-border-strong shadow-raise {step_t} hover:bg-raised-hover-lo hover:brightness-105 active:bg-raised-pressed active:translate-y-0.5 active:shadow-none aria-pressed:bg-accent-surface aria-pressed:border-accent selected:bg-accent-surface selected:border-accent disabled:text-fg-subtle disabled:opacity-50 aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-accent-hi surface-bevel border-regular border-border-strong shadow-raise hover:brightness-110 active:translate-y-0.5 active:shadow-none"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-danger-hi surface-bevel border-regular border-border-strong shadow-raise hover:brightness-110 active:translate-y-0.5 active:shadow-none"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-warn-hi surface-bevel border-regular border-border-strong shadow-raise hover:brightness-110 active:translate-y-0.5 active:shadow-none"
                ),
            ),
            _ if is_anime => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-rim shadow-raise inset-ring-hairline inset-ring-gold/35 {step_t} hover:from-raised-hover-hi hover:to-raised-hover-lo hover:inset-ring-gold hover:shadow-glow-sm hover:shadow-gold/30 active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-gold-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-gold selected:bg-none selected:bg-gold-surface selected:inset-ring-regular selected:inset-ring-gold disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-gold-hi/60 hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-gold/55 active:brightness-95 active:translate-y-0 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/45 active:brightness-95 active:translate-y-0 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 active:brightness-95"
                ),
            ),
            _ => (
                format!(
                    "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-rim shadow-raise inset-ring-hairline inset-ring-border-strong {step_t} hover:from-raised-hover-hi hover:to-raised-hover-lo hover:shadow-raise-hover hover:inset-ring-well-rim active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-accent selected:bg-none selected:bg-accent-surface selected:inset-ring-regular selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none aria-busy:opacity-80"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-accent/40 active:brightness-95 active:translate-y-0 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/40 active:brightness-95 active:translate-y-0 active:shadow-held"
                ),
                format!(
                    "{c} {btn_radius} {label_type} text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 active:brightness-95"
                ),
            ),
        };
        set("Button.plate", btn_base);
        // A filled button stays filled when selected or pressed: the neutral
        // base clears its gradient for those states, the fills bring it back.
        let held = "selected:bg-linear-to-b aria-pressed:bg-linear-to-b";
        set("Button.plate.primary", format!("{btn_primary} {held}"));
        set("Button.plate.danger", format!("{btn_danger} {held}"));
        set("Button.plate.warning", format!("{btn_warning} {held}"));
        set(
            "Button.plate.outline",
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-none bg-transparent shadow-none border-0 inset-ring-regular inset-ring-border-strong hover:bg-hover active:bg-pressed disabled:opacity-50"
            ),
        );
        set(
            "Button.plate.ghost",
            format!(
                "{c} {btn_radius} text-fg bg-none bg-transparent shadow-none border-0 inset-ring-0 hover:bg-hover active:bg-pressed disabled:text-fg-subtle"
            ),
        );
        set(
            "Button.plate.ghost-muted",
            format!(
                "{c} {btn_radius} text-fg-muted hover:text-fg bg-none bg-transparent shadow-none border-0 inset-ring-0 hover:bg-hover active:bg-pressed disabled:text-fg-subtle"
            ),
        );
        set(
            "Button.plate.ghost-faint",
            format!(
                "{c} {btn_radius} text-fg-subtle hover:text-fg-muted bg-none bg-transparent shadow-none border-0 inset-ring-0 hover:bg-hover active:bg-pressed disabled:text-fg-subtle"
            ),
        );
        set("IconButton.frame", format!("{c} {btn_radius}"));
        set(
            "Hero.frame",
            format!(
                "min-h-12 w-full max-w-50 py-3 px-4 gap-x-3 {c} rounded-card {label_type} bg-linear-to-b from-accent-hi to-accent-lo surface-rim text-accent-fill-fg shadow-raise inset-ring-hairline inset-ring-lit transition duration-fast hover:brightness-110 hover:-translate-y-px active:translate-y-0.5 disabled:opacity-dim"
            ),
        );

        // 4. Form controls (Fields, Select, NumberInput, Tabs, Switch, Checkbox, Radio, Slider, Progress, Meter)
        let field_box = match (self.frame, self.material) {
            (FrameKind::Line, _) => format!(
                "{c} rounded-field bg-well text-fg inset-ring-hairline inset-ring-accent/60 focus:inset-ring-regular focus:inset-ring-accent aria-invalid:inset-ring-danger"
            ),
            (_, MaterialKind::Wood) => format!(
                "{c} rounded-field bg-well surface-bevel text-fg inset-ring-hairline inset-ring-gold/45 focus:inset-ring-regular focus:inset-ring-gold aria-invalid:inset-ring-danger"
            ),
            (_, MaterialKind::Pixel) => format!(
                "{c} rounded-field bg-well text-fg border-regular border-border-strong focus:border-accent aria-invalid:border-danger"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "{c} rounded-field bg-well text-fg border-regular border-border-strong focus:border-accent aria-invalid:border-danger"
            ),
            _ => format!(
                "{c} rounded-field bg-well text-fg inset-ring-hairline inset-ring-well-rim focus:inset-ring-regular focus:inset-ring-accent aria-invalid:inset-ring-danger"
            ),
        };
        set(
            "Field.frame",
            format!(
                "min-h-control px-3 py-2 text-base placeholder:text-fg-subtle {field_box} disabled:opacity-50"
            ),
        );
        set(
            "Field.area",
            format!(
                "min-h-control px-3 py-2 text-base placeholder:text-fg-subtle {field_box} disabled:opacity-50"
            ),
        );
        set(
            "Select.trigger",
            format!(
                "flex-row items-center justify-between gap-2 min-h-control px-3 {field_box} transition duration-instant hover:inset-ring-rim-strong active:bg-pressed aria-expanded:inset-ring-accent disabled:text-fg-subtle disabled:opacity-50"
            ),
        );
        set(
            "Select.list",
            format!(
                "flex-col p-1 {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:-translate-y-1 exit:opacity-0"
            ),
        );
        set(
            "Select.option",
            format!(
                "flex-row items-center gap-2 min-h-control px-3 {c} rounded-control text-fg hover:bg-hover focus:bg-hover active:bg-pressed selected:bg-layer-3 selected:text-fg selected:font-semibold disabled:text-fg-subtle"
            ),
        );
        set(
            "NumberInput.frame",
            format!("flex-row items-center {field_box} disabled:opacity-50"),
        );

        let switch_shape = match self.shape {
            ShapeKind::Cut4 | ShapeKind::Cut | ShapeKind::Pixel => format!("{c} rounded-control"),
            _ => "rounded-capsule".into(),
        };
        let checked_glow = if self.is_pixel {
            ""
        } else {
            "checked:shadow-glow-sm checked:shadow-accent/35"
        };
        set(
            "Switch.track",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => format!(
                    "relative h-6 w-11 shrink-0 {switch_shape} bg-fill-strong shadow-sunk border-regular border-border-strong {step_t} group-hover/switch:border-accent group-active/switch:scale-press disabled:opacity-50"
                ),
                (_, MaterialKind::Pixel) => format!(
                    "relative h-6 w-11 shrink-0 {switch_shape} bg-fill-strong shadow-sunk border-regular border-border-strong {step_t} group-hover/switch:border-accent disabled:opacity-50"
                ),
                _ => format!(
                    "relative h-6 w-11 shrink-0 {switch_shape} bg-fill-strong shadow-sunk inset-ring-hairline inset-ring-rim-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent {checked_glow} disabled:opacity-50"
                ),
            },
        );
        set(
            "Switch.range",
            format!(
                "absolute inset-0.5 {switch_shape} bg-linear-to-r from-accent-lo to-accent-hi opacity-0 checked:opacity-100 {}",
                if self.is_stepped {
                    "transition-opacity duration-0"
                } else {
                    "transition-opacity duration-200"
                }
            ),
        );
        set(
            "Switch.thumb",
            format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-knob shadow-raise inset-ring-hairline inset-ring-lit {} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5",
                self.switch_motion
            ),
        );
        set(
            "Checkbox.indicator",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => format!(
                    "flex items-center justify-center size-5 shrink-0 {c} rounded-control bg-fill-strong border-regular border-border-strong text-accent-fg {step_t} group-hover/checkbox:border-accent group-active/checkbox:scale-press checked:bg-accent indeterminate:bg-accent aria-invalid:border-danger disabled:opacity-50"
                ),
                (_, MaterialKind::Pixel) => format!(
                    "flex items-center justify-center size-5 shrink-0 {c} rounded-control bg-fill-strong border-regular border-border-strong text-accent-fg {step_t} group-hover/checkbox:border-accent checked:bg-accent checked:border-accent indeterminate:bg-accent aria-invalid:border-danger disabled:opacity-50"
                ),
                _ => format!(
                    "flex items-center justify-center size-5 shrink-0 {c} rounded-control bg-fill-strong inset-ring-regular inset-ring-rim-strong text-accent-fg {step_t} group-hover/checkbox:inset-ring-accent group-active/checkbox:scale-press checked:bg-accent checked:inset-ring-0 {checked_glow} indeterminate:bg-accent indeterminate:inset-ring-0 aria-invalid:inset-ring-danger disabled:opacity-50"
                ),
            },
        );
        set(
            "Radio.indicator",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => format!(
                    "flex items-center justify-center size-5 shrink-0 rounded-capsule bg-fill-strong border-regular border-border-strong {step_t} group-hover/radio:border-accent group-active/radio:scale-press checked:border-accent disabled:opacity-50"
                ),
                (_, MaterialKind::Pixel) => format!(
                    "flex items-center justify-center size-5 shrink-0 {c} rounded-control bg-fill-strong border-regular border-border-strong {step_t} group-hover/radio:border-accent checked:border-accent disabled:opacity-50"
                ),
                (_, MaterialKind::Wood) => format!(
                    "flex items-center justify-center size-5 shrink-0 rounded-capsule bg-fill-strong inset-ring-regular inset-ring-gold/55 {step_t} group-hover/radio:inset-ring-gold group-active/radio:scale-press checked:inset-ring-gold checked:shadow-glow-sm checked:shadow-gold/30 disabled:opacity-50"
                ),
                _ => format!(
                    "flex items-center justify-center size-5 shrink-0 rounded-capsule bg-fill-strong inset-ring-regular inset-ring-rim-strong {step_t} group-hover/radio:inset-ring-accent group-active/radio:scale-press checked:inset-ring-accent {checked_glow} disabled:opacity-50"
                ),
            },
        );
        set(
            "Radio.dot",
            format!(
                "size-2.5 {} bg-accent scale-0 {} group-checked/radio:scale-100",
                if self.is_pixel {
                    "corner-pixel rounded-control"
                } else {
                    "rounded-capsule"
                },
                if self.is_stepped {
                    "transition-transform duration-0"
                } else {
                    "transition-transform ease-spring-[620,28]"
                }
            ),
        );
        set(
            "Collapsible.chevron",
            format!(
                "size-4 text-fg-muted {} group-aria-expanded/collapsible:rotate-180",
                if self.is_stepped {
                    "transition-transform duration-0"
                } else {
                    "transition-transform duration-200 ease-out"
                }
            ),
        );
        set(
            "Collapsible.panel",
            if self.is_stepped {
                "flex-col gap-2 px-3 pb-3 text-fg-muted".into()
            } else {
                "flex-col gap-2 px-3 pb-3 text-fg-muted transition ease-out duration-200 starting:opacity-0 starting:-translate-y-1 exit:opacity-0 exit:duration-instant".into()
            },
        );
        set(
            "Slider.track",
            format!("relative grow h-1.5 {chip_radius} bg-track shadow-sunk disabled:opacity-50"),
        );
        set(
            "Slider.range",
            format!("absolute left-0 top-0 h-full {chip_radius} bg-accent"),
        );
        set(
            "Slider.thumb",
            format!(
                "absolute top-1/2 size-5 -translate-x-1/2 -translate-y-1/2 {switch_shape} bg-knob shadow-raise inset-ring-regular inset-ring-accent {} group-hover/slider:scale-105 group-active/slider:scale-110 disabled:opacity-50",
                if self.is_stepped {
                    "transition-transform duration-0"
                } else {
                    "transition-transform duration-instant"
                }
            ),
        );
        set(
            "Slider.bubble",
            format!(
                "px-2 py-0.5 {c} rounded-control bg-surface-raised text-xs font-bold tabular-nums text-fg shadow-float inset-ring-hairline inset-ring-border"
            ),
        );
        set(
            "Tab.item",
            format!(
                "flex-row items-center justify-center gap-2 min-h-control px-3 shrink-0 whitespace-nowrap text-sm {label_type} text-fg-muted {step_t} hover:text-fg active:bg-pressed selected:text-fg disabled:text-fg-subtle"
            ),
        );
        set(
            "Tab.list.pills",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => format!(
                    "flex-row items-center gap-1 p-1 {c} {chip_radius} bg-layer-2 border-regular border-border-strong"
                ),
                (_, MaterialKind::Pixel) => format!(
                    "flex-row items-center gap-1 p-1 {c} {chip_radius} bg-layer-2 border-regular border-border-strong"
                ),
                _ => format!(
                    "flex-row items-center gap-1 p-1 {c} {chip_radius} bg-layer-2 border-b-0 inset-ring-hairline inset-ring-border"
                ),
            },
        );
        set(
            "Tab.item.pills",
            format!(
                "{c} {chip_radius} px-3.5 selected:bg-accent selected:text-accent-fg selected:shadow-raise"
            ),
        );
        set(
            "Tab.list.enclosed",
            format!(
                "flex-row items-stretch gap-0.5 p-0.5 {c} rounded-field bg-layer-2 border-b-0 inset-ring-hairline inset-ring-border"
            ),
        );
        set(
            "Tab.item.enclosed",
            format!(
                "{c} rounded-control px-3.5 selected:bg-surface-raised selected:text-fg selected:shadow-raise"
            ),
        );
        set(
            "Tab.mark",
            match (self.frame, self.material) {
                (_, MaterialKind::Wood) => {
                    format!(
                        "inset-x-2 bottom-0 h-0.75 {chip_radius} bg-linear-to-r from-gold via-gold-hi to-gold"
                    )
                }
                _ if is_anime => {
                    format!(
                        "inset-x-2 bottom-0 h-0.75 {chip_radius} bg-linear-to-r from-gold/40 via-gold-hi to-gold/40 shadow-glow-sm shadow-gold/55"
                    )
                }
                (FrameKind::Edge, _) => {
                    format!(
                        "inset-x-2 bottom-0 h-0.5 {chip_radius} bg-accent-hi shadow-glow-sm shadow-accent-hi/55"
                    )
                }
                _ => format!(
                    "inset-x-2 bottom-0 h-0.75 {chip_radius} bg-accent {}",
                    if self.has_glow {
                        "shadow-glow-sm shadow-accent"
                    } else {
                        ""
                    }
                ),
            },
        );
        set(
            "Toggle.item",
            format!(
                "flex-row items-center justify-center gap-2 min-h-control min-w-control px-3 {c} rounded-control text-sm {label_type} text-fg-muted {step_t} hover:bg-hover hover:text-fg active:bg-pressed aria-pressed:bg-accent-surface aria-pressed:text-accent-ink aria-pressed:inset-ring-hairline aria-pressed:inset-ring-accent checked:bg-accent-surface checked:text-accent-ink checked:inset-ring-hairline checked:inset-ring-accent disabled:text-fg-subtle"
            ),
        );
        set(
            "ToggleGroup.frame",
            format!(
                "flex-row items-stretch gap-0.5 p-0.5 {c} rounded-field bg-layer-2 inset-ring-hairline inset-ring-border"
            ),
        );
        set(
            "Toolbar.frame",
            format!("flex-row items-center gap-1 p-1 {plate_surface} rounded-field"),
        );
        let track_edge = match (self.frame, self.material) {
            (FrameKind::Lipped, MaterialKind::Flat) => "border-regular border-border-strong",
            (_, MaterialKind::Pixel) => "border-regular border-border-strong",
            (FrameKind::Line, _) => "inset-ring-hairline inset-ring-accent/50",
            (_, MaterialKind::Wood) => "inset-ring-hairline inset-ring-gold/45",
            _ => "",
        };
        let fill_glow = if self.frame == FrameKind::Line {
            "shadow-glow-sm shadow-accent/55"
        } else {
            ""
        };
        set(
            "Progress.track",
            format!(
                "w-full h-2 overflow-hidden {c} {chip_radius} bg-track shadow-sunk {track_edge}"
            ),
        );
        set(
            "Progress.fill",
            format!(
                "{c} {chip_radius} bg-linear-to-r from-accent-lo to-accent-hi surface-rim {fill_glow}"
            ),
        );
        set(
            "Meter.track",
            format!(
                "w-full h-2.5 overflow-hidden {c} {chip_radius} bg-track shadow-sunk {track_edge}"
            ),
        );
        set(
            "Meter.fill",
            format!("{c} {chip_radius} bg-accent surface-rim {fill_glow}"),
        );
        set(
            "Bar.frame",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => {
                    format!(
                        "h-meter overflow-hidden {c} {chip_radius} bg-track shadow-plate border-regular border-border-strong"
                    )
                }
                (_, MaterialKind::Pixel) => {
                    format!(
                        "h-meter overflow-hidden {c} {chip_radius} bg-track shadow-plate border-regular border-border-strong"
                    )
                }
                (FrameKind::Edge, _) => format!(
                    "h-meter overflow-hidden {c} rounded-control bg-linear-to-b from-shade-deep to-transparent to-60% bg-track shadow-plate ring ring-border/70"
                ),
                (FrameKind::Lipped, _) => format!(
                    "h-meter overflow-hidden {c} {chip_radius} bg-track shadow-plate ring ring-border"
                ),
                _ => "h-meter overflow-hidden -skew-x-12 bg-linear-to-b from-shade-deep to-transparent to-60% bg-track shadow-plate ring ring-border/70".into(),
            },
        );
        if self.is_pixel {
            set(
                "Bar.value",
                "text-2xs font-bold leading-none tabular-nums text-fg bg-well px-1 py-0 rounded-control".into(),
            );
        }

        // 5. Rows, Chips, Badges, Tiles, Cards, Radial, Abilities
        set(
            "Row.frame",
            format!(
                "{c} rounded-control bg-layer-2/85 text-fg inset-ring-hairline inset-ring-border-muted"
            ),
        );
        set(
            "Row.frame.muted",
            format!("{c} rounded-control bg-layer-2/65 text-fg-muted"),
        );
        set(
            "Head.frame",
            format!("{c} rounded-control bg-surface text-fg-muted"),
        );
        set(
            "Chip.frame",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => {
                    format!(
                        "px-2 py-0.5 {c} {chip_radius} bg-layer-3 text-fg border-hairline border-border-strong"
                    )
                }
                (_, MaterialKind::Pixel) => {
                    format!(
                        "px-2 py-0.5 {c} rounded-control bg-layer-3 text-fg border-hairline border-border-strong"
                    )
                }
                _ => format!(
                    "px-2 py-0.5 {c} rounded-control bg-layer-3 text-fg inset-ring-hairline inset-ring-border"
                ),
            },
        );
        set("Chip.frame.tight", "px-1 py-0".into());
        set(
            "Badge.frame",
            match (self.frame, self.material) {
                (FrameKind::Lipped, MaterialKind::Flat) => format!(
                    "min-w-5 h-5 px-1.5 {c} {chip_radius} text-2xs font-bold uppercase tracking-label whitespace-nowrap bg-layer-3 text-fg border-hairline border-border-strong"
                ),
                (_, MaterialKind::Pixel) => format!(
                    "min-w-5 h-5 px-1.5 {c} rounded-control text-2xs font-display font-bold uppercase whitespace-nowrap bg-layer-3 text-fg border-hairline border-border-strong"
                ),
                (FrameKind::Line, _) => format!(
                    "min-w-5 h-5 px-1.5 {c} rounded-control text-2xs font-bold uppercase tracking-label whitespace-nowrap bg-layer-3 text-accent-ink inset-ring-hairline inset-ring-accent/60"
                ),
                _ => format!(
                    "min-w-5 h-5 px-1.5 {c} {chip_radius} text-2xs font-bold uppercase tracking-label whitespace-nowrap bg-layer-3 text-fg inset-ring-hairline inset-ring-border"
                ),
            },
        );

        set("Slot.frame", tile_surface.clone());
        set("Tile.frame", tile_surface);
        set(
            "Tile.face",
            format!("{c} rounded-control overflow-hidden bg-surface/60"),
        );
        set(
            "Tile.badge",
            format!(
                "px-1.25 py-0 {c} rounded-control bg-well text-2xs font-bold tabular-nums text-fg inset-ring-hairline inset-ring-border"
            ),
        );
        set(
            "Card.frame",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim surface-scanlines text-fg shadow-float inset-ring-hairline inset-ring-accent/75"
                ),
                (FrameKind::Lipped, MaterialKind::Flat) => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-surface-raised surface-lip surface-halftone text-fg border-regular border-border-strong inset-ring-hairline inset-ring-lit shadow-float"
                ),
                (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-lip surface-rim text-fg shadow-float inset-ring-regular inset-ring-border"
                ),
                (_, MaterialKind::Wood) => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel text-fg border-hairline border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold),var(--color-gold)/65)] shadow-float"
                ),
                (_, MaterialKind::Pixel) => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-surface-raised surface-bevel text-fg border-regular border-border-strong shadow-float"
                ),
                _ if is_anime => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim {lm} text-fg shadow-float border-hairline border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold)/45,var(--color-gold)/70)]"
                ),
                (FrameKind::Edge, _) => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim {lm} text-fg shadow-float inset-ring-hairline inset-ring-border"
                ),
                _ => format!(
                    "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border"
                ),
            },
        );
        set(
            "Card.header",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => {
                    "px-3 py-1.5 bg-layer-2/90 border-b border-accent/50 font-display font-bold uppercase tracking-label text-sm text-accent-ink".into()
                }
                (_, MaterialKind::Wood) => {
                    "px-3 py-1.5 bg-layer-3/95 border-b border-gold/45 font-display font-bold text-sm text-gold".into()
                }
                (_, MaterialKind::Pixel) => {
                    "px-3 py-2 bg-layer-3 border-b-2 border-border-strong font-display font-bold text-sm text-fg".into()
                }
                _ if is_anime => {
                    "px-3 py-1.5 bg-linear-to-r from-gold-surface to-layer-3/90 border-s-4 border-gold border-b border-gold/30 font-display italic font-bold text-sm text-fg".into()
                }
                (FrameKind::Edge, _) => {
                    "px-3 py-1.5 bg-layer-3/90 border-s-2 border-accent-hi border-b border-border-muted font-display font-bold uppercase tracking-label text-sm text-fg".into()
                }
                _ => "px-3 py-1.5 bg-layer-3/85 border-b border-border-muted font-display font-bold text-sm text-fg".into(),
            },
        );
        set(
            "Card.rules",
            "px-3 py-2 text-xs leading-snug text-fg-muted".into(),
        );
        set(
            "Card.cost",
            format!(
                "px-1.5 py-0.5 {chip_radius} bg-accent text-accent-fg font-bold tabular-nums shadow-raise"
            ),
        );
        // Radial menu wheels must stay strictly circular (`corner-round rounded-full`);
        // applying staircase/cut corners like `corner-pixel` on a `rounded-full` box clips
        // the `nine-disc` wedge into a half-size inner square!
        set(
            "Radial.disc",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => {
                    "corner-round rounded-full bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim text-fg shadow-overlay inset-ring-regular inset-ring-accent".into()
                }
                (_, MaterialKind::Wood) => {
                    "corner-round rounded-full bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel text-fg border-regular border-gold/60 shadow-overlay".into()
                }
                (_, MaterialKind::Pixel) => {
                    "corner-round rounded-full bg-surface surface-bevel text-fg border-regular border-border-strong shadow-overlay".into()
                }
                (FrameKind::Lipped, MaterialKind::Flat) => {
                    "corner-round rounded-full bg-surface-raised surface-lip text-fg border-regular border-border-strong shadow-overlay".into()
                }
                (FrameKind::Lipped, MaterialKind::Plastic) => {
                    "corner-round rounded-full bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim text-fg inset-ring-regular inset-ring-border shadow-overlay".into()
                }
                _ => {
                    "corner-round rounded-full bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim text-fg shadow-overlay inset-ring-hairline inset-ring-border".into()
                }
            },
        );
        set(
            "Radial.slice",
            "corner-round rounded-full bg-layer-2/75 text-fg inset-ring-hairline inset-ring-border transition duration-instant hover:bg-layer-3".into(),
        );
        set(
            "Radial.slice.active",
            "corner-round rounded-full bg-accent text-accent-fg inset-ring-regular inset-ring-lit shadow-glow shadow-accent/60".into(),
        );
        set(
            "Radial.center",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => {
                    "corner-round rounded-full bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim text-fg shadow-float inset-ring-hairline inset-ring-accent/75".into()
                }
                (_, MaterialKind::Wood) => {
                    "corner-round rounded-full bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel text-fg border-hairline border-gold/55 shadow-float".into()
                }
                (_, MaterialKind::Pixel) => {
                    "corner-round rounded-full bg-surface-raised surface-bevel text-fg border-regular border-border-strong shadow-float".into()
                }
                (FrameKind::Lipped, MaterialKind::Flat) => {
                    "corner-round rounded-full bg-surface-raised surface-lip text-fg border-regular border-border-strong shadow-float".into()
                }
                (FrameKind::Lipped, MaterialKind::Plastic) => {
                    "corner-round rounded-full bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim text-fg inset-ring-regular inset-ring-border shadow-float".into()
                }
                _ => {
                    "corner-round rounded-full bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border".into()
                }
            },
        );

        // 6. HintBar, Hint.bar, InputGlyph.key (100% cohesive with EVERY theme!)
        let hint_bar = match (self.frame, self.material) {
            (FrameKind::Edge, _) => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} rounded-control bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim surface-ticks inset-ring-hairline inset-ring-border shadow-plate text-xs font-semibold uppercase tracking-label text-fg"
            ),
            (FrameKind::Line, _) => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} rounded-control bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim inset-ring-hairline inset-ring-accent/75 shadow-plate text-xs font-bold uppercase tracking-label text-fg"
            ),
            (_, MaterialKind::Wood) => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel border-hairline border-gold/60 shadow-plate text-sm font-display font-semibold text-fg"
            ),
            (_, MaterialKind::Pixel) => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} rounded-card bg-surface surface-bevel border-regular border-border-strong shadow-plate text-sm font-display text-fg"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} rounded-card bg-surface-raised surface-lip border-regular border-border-strong inset-ring-hairline inset-ring-lit shadow-plate text-sm font-display font-bold text-fg"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} rounded-capsule bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim inset-ring-regular inset-ring-border shadow-plate text-sm font-display font-bold text-fg"
            ),
            _ => format!(
                "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-4 py-1.5 {c} {chip_radius} bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim inset-ring-hairline inset-ring-border shadow-plate text-sm font-semibold text-fg"
            ),
        };
        set("Hint.bar", hint_bar.clone());
        set("HintBar.frame", hint_bar);

        let keycap = match (self.frame, self.material) {
            (FrameKind::Edge, _) => format!(
                "{c} px-1.5 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-rim text-key-fg shadow-key inset-ring-hairline inset-ring-border-strong font-mono font-bold uppercase"
            ),
            (FrameKind::Line, _) => format!(
                "{c} px-2 py-0.5 rounded-control bg-well text-accent-ink inset-ring-hairline inset-ring-accent shadow-glow-sm font-mono font-bold uppercase"
            ),
            (_, MaterialKind::Wood) => format!(
                "{c} px-2 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-bevel text-key-fg border-hairline border-gold/65 shadow-key font-display font-bold"
            ),
            (_, MaterialKind::Pixel) => format!(
                "{c} px-2 py-0.5 rounded-control bg-key-lo surface-bevel text-key-fg border-regular border-border-strong shadow-key font-display font-bold"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "{c} px-2 py-0.5 rounded-control bg-gold text-gold-fg border-regular border-border-strong shadow-key font-display font-bold"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "{c} px-2 py-0.5 rounded-capsule bg-linear-to-b from-surface-raised to-layer-3 surface-lip text-fg inset-ring-hairline inset-ring-border-strong shadow-key font-display font-bold"
            ),
            _ if is_anime => format!(
                "{c} px-2 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-rim text-key-fg shadow-key inset-ring-hairline inset-ring-gold/55 font-display font-bold"
            ),
            _ => format!(
                "{c} px-1.5 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-rim text-key-fg shadow-key inset-ring-hairline inset-ring-border font-mono font-bold"
            ),
        };
        set("InputGlyph.key", keycap);

        // 7. Screen veil & prompt (always translucent + blur for glass/modern; crisp dim for pixel!)
        set(
            "Screen.veil.full",
            if self.is_pixel {
                "bg-scrim".into()
            } else {
                "bg-scrim backdrop-blur-thin".into()
            },
        );
        set(
            "Screen.prompt",
            format!(
                "flex-row items-center gap-x-3 px-6 py-2.5 {plate_surface} font-display text-lg {label_type}"
            ),
        );

        // 8. Selection dimension (menu list indicator & selected row)
        match self.selection {
            SelectionKind::Ribbon => {
                set("MenuList.frame", "flex-col gap-1".into());
                set(
                    "MenuList.indicator",
                    "absolute inset-0 -skew-x-12 bg-linear-to-r from-gold/40 via-gold/12 to-transparent border-s-4 border-gold-hi shadow-glow-sm shadow-gold/35 pointer-events-none".into(),
                );
                set(
                    "MenuList.indicator.danger",
                    "from-danger/45 via-danger/15 border-danger shadow-danger/40".into(),
                );
                set(
                    "MenuList.label",
                    "text-start font-display italic font-bold text-menu @sm/menu:text-menu-wide leading-tight tracking-wide text-shadow-lift text-shadow-bg".into(),
                );
                set(
                    "MenuList.label.md",
                    "text-menu-minor @sm/menu:text-menu-minor-wide".into(),
                );
                set(
                    "MenuList.line",
                    "text-start text-base font-semibold text-fg-muted group-data-current/entry:text-fg whitespace-nowrap overflow-hidden".into(),
                );
                set(
                    "Row.frame.selected",
                    format!(
                        "{c} rounded-control bg-linear-to-r from-gold/25 to-gold/5 text-fg border-s-4 border-gold shadow-glow-sm shadow-gold/30"
                    ),
                );
            }
            SelectionKind::Sticker => {
                set("MenuList.frame", "flex-col gap-2".into());
                set(
                    "MenuList.indicator",
                    format!(
                        "absolute inset-0 {c} {btn_radius} bg-accent-surface inset-ring-regular inset-ring-accent shadow-raise pointer-events-none"
                    ),
                );
                set(
                    "MenuList.indicator.danger",
                    "bg-danger-surface inset-ring-danger".into(),
                );
                set("MenuList.cursor", "hidden".into());
                set("MenuList.chevron", "hidden".into());
                set(
                    "MenuList.label",
                    "text-start font-display font-bold text-menu @sm/menu:text-menu-wide leading-tight".into(),
                );
                set(
                    "MenuList.label.md",
                    "text-menu-minor @sm/menu:text-menu-minor-wide".into(),
                );
                set(
                    "MenuList.line",
                    "text-start text-sm font-semibold text-fg-muted group-data-current/entry:text-fg whitespace-nowrap overflow-hidden".into(),
                );
                set(
                    "Button.plate.menu",
                    format!(
                        "relative w-full justify-start py-2.5 px-5 {c} {btn_radius} text-fg-muted bg-transparent border-0 shadow-none inset-ring-0 hover:bg-transparent data-current:text-fg data-current:scale-105 focus-visible:text-fg focus-visible:scale-105 disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Button.plate.menu-danger",
                    format!(
                        "relative w-full justify-start py-2.5 px-5 {c} {btn_radius} text-fg-muted bg-transparent border-0 shadow-none inset-ring-0 hover:bg-transparent data-current:text-danger data-current:scale-105 focus-visible:text-danger disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Row.frame.selected",
                    format!(
                        "{c} rounded-control bg-accent-surface text-fg inset-ring-regular inset-ring-accent shadow-raise"
                    ),
                );
            }
            SelectionKind::Cursor => {
                set(
                    "MenuList.frame",
                    format!("flex-col gap-1 p-3 {panel_surface}"),
                );
                set(
                    "MenuList.indicator",
                    format!(
                        "absolute inset-0 {c} rounded-control bg-linear-to-r from-gold/25 via-gold/10 to-transparent border-s-4 border-gold pointer-events-none"
                    ),
                );
                set(
                    "MenuList.indicator.danger",
                    "from-danger/28 via-danger/10 border-danger".into(),
                );
                set("MenuList.cursor", "hidden".into());
                set(
                    "MenuList.label",
                    "text-start font-display font-bold text-menu @sm/menu:text-menu-wide leading-tight".into(),
                );
                set(
                    "MenuList.label.md",
                    "text-menu-minor @sm/menu:text-menu-minor-wide".into(),
                );
                set(
                    "MenuList.line",
                    "text-start text-sm text-fg-muted group-data-current/entry:text-fg whitespace-nowrap overflow-hidden".into(),
                );
                set(
                    "Button.plate.menu",
                    format!(
                        "relative w-full justify-start py-2 px-4 {c} rounded-control bg-transparent border-0 shadow-none inset-ring-0 text-fg-muted hover:bg-transparent data-current:text-fg focus-visible:text-fg disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Button.plate.menu-danger",
                    format!(
                        "relative w-full justify-start py-2 px-4 {c} rounded-control bg-transparent border-0 shadow-none inset-ring-0 text-fg-muted hover:bg-transparent data-current:text-danger focus-visible:text-danger disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Row.frame.selected",
                    format!(
                        "{c} rounded-control bg-gold-surface text-fg inset-ring-regular inset-ring-gold"
                    ),
                );
            }
            SelectionKind::Underline => {
                set(
                    "MenuList.frame",
                    format!("flex-col gap-1 p-3 {panel_surface}"),
                );
                set(
                    "MenuList.indicator",
                    "absolute inset-0 bg-linear-to-r from-accent/22 to-transparent border-b-2 border-accent shadow-glow-sm shadow-accent/45 pointer-events-none".into(),
                );
                set(
                    "MenuList.indicator.danger",
                    "from-danger/25 border-danger shadow-danger/45".into(),
                );
                set("MenuList.cursor", "hidden".into());
                set(
                    "MenuList.label",
                    "text-start font-display font-bold uppercase tracking-label text-menu @sm/menu:text-menu-wide leading-tight".into(),
                );
                set(
                    "MenuList.label.md",
                    "text-menu-minor @sm/menu:text-menu-minor-wide".into(),
                );
                set(
                    "MenuList.line",
                    "text-start text-xs uppercase tracking-label text-fg-muted group-data-current/entry:text-fg whitespace-nowrap overflow-hidden".into(),
                );
                set(
                    "Button.plate.menu",
                    format!(
                        "relative w-full justify-start py-2 px-4 {c} rounded-control bg-transparent border-0 shadow-none inset-ring-0 text-fg-muted hover:bg-transparent data-current:text-accent-ink focus-visible:text-accent-ink disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Button.plate.menu-danger",
                    format!(
                        "relative w-full justify-start py-2 px-4 {c} rounded-control bg-transparent border-0 shadow-none inset-ring-0 text-fg-muted hover:bg-transparent data-current:text-danger focus-visible:text-danger disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Row.frame.selected",
                    format!(
                        "{c} rounded-control bg-accent-surface text-fg inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/40"
                    ),
                );
            }
            SelectionKind::Bar => {
                set("MenuList.frame", "flex-col gap-0.5".into());
                set(
                    "MenuList.indicator",
                    "absolute inset-0 bg-linear-to-r from-accent-hi/28 via-accent-hi/8 to-transparent border-s-2 border-accent-hi shadow-glow-sm shadow-accent-hi/30 pointer-events-none".into(),
                );
                set(
                    "MenuList.indicator.danger",
                    "from-danger/28 via-danger/8 border-danger shadow-danger/30".into(),
                );
                set("MenuList.cursor", "hidden".into());
                set(
                    "MenuList.label",
                    "text-start font-display font-bold uppercase tracking-label text-menu @sm/menu:text-menu-wide leading-tight".into(),
                );
                set(
                    "MenuList.label.md",
                    "text-menu-minor @sm/menu:text-menu-minor-wide".into(),
                );
                set(
                    "MenuList.line",
                    "text-start text-xs uppercase tracking-label text-fg-muted group-data-current/entry:text-accent-ink whitespace-nowrap overflow-hidden".into(),
                );
                set(
                    "Button.plate.menu",
                    format!(
                        "relative w-full justify-start py-2 px-4 {c} rounded-control bg-transparent border-0 shadow-none inset-ring-0 text-fg-muted hover:bg-transparent hover:text-fg data-current:text-fg focus-visible:text-fg disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Button.plate.menu-danger",
                    format!(
                        "relative w-full justify-start py-2 px-4 {c} rounded-control bg-transparent border-0 shadow-none inset-ring-0 text-fg-muted hover:bg-transparent data-current:text-danger focus-visible:text-danger disabled:text-fg-subtle"
                    ),
                );
                set(
                    "Row.frame.selected",
                    format!(
                        "{c} rounded-control bg-accent-surface text-fg border-s-2 border-accent-hi"
                    ),
                );
            }
            SelectionKind::Default => {}
        }

        // 9. Heading dimension (clean, high-contrast metallic/luminous gradients in both light & dark, CJK-safe leading)
        match self.heading {
            HeadingKind::Slant => {
                set(
                    "Screen.heading",
                    "font-display italic font-bold text-display-lg leading-tight tracking-display-lg text-fg text-shadow-soft text-shadow-bg".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display italic font-black text-display-3xl leading-tight tracking-display-3xl text-fg bg-linear-to-b from-fg via-gold-hi to-gold bg-clip-text text-shadow-soft text-shadow-gold".into(),
                );
            }
            HeadingKind::Drop => {
                set(
                    "Screen.heading",
                    "font-display font-black text-display-lg leading-tight text-fg text-shadow-soft".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-black text-display-3xl leading-tight text-fg text-shadow-soft".into(),
                );
            }
            HeadingKind::Engraved => {
                set(
                    "Screen.heading",
                    "font-display font-bold text-display-lg leading-tight uppercase tracking-wide text-gold bg-linear-to-b from-gold-hi via-gold to-gold bg-clip-text text-shadow-soft text-shadow-bg".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-bold text-display-3xl leading-tight uppercase tracking-wide text-gold bg-linear-to-b from-gold-hi via-gold to-gold bg-clip-text text-shadow-soft text-shadow-bg".into(),
                );
            }
            HeadingKind::Glow => {
                set(
                    "Screen.heading",
                    "font-display font-black text-display-lg leading-tight uppercase tracking-label text-fg bg-linear-to-b from-fg via-accent-ink to-accent bg-clip-text text-shadow-glow".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-black text-display-3xl leading-tight uppercase tracking-label text-fg bg-linear-to-b from-fg via-accent-ink to-accent bg-clip-text text-shadow-glow".into(),
                );
                set(
                    "Screen.note",
                    "text-xs uppercase tracking-label text-fg-muted".into(),
                );
            }
            HeadingKind::Outline => {
                set(
                    "Screen.heading",
                    "font-display font-bold text-display-lg leading-tight uppercase text-fg text-shadow-lift".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-bold text-display-3xl leading-tight uppercase text-fg text-shadow-lift".into(),
                );
            }
            HeadingKind::Default => {}
        }

        // 10. Pattern dimension (clean semantic colors + GPU procedural micro-textures)
        match self.pattern {
            PatternKind::SpeedLines => {
                set(
                    "Screen.backdrop",
                    "bg-bg bg-linear-to-br from-accent/22 via-bg to-layer-3".into(),
                );
                set(
                    "Screen.glow",
                    "bg-radial from-accent/26 via-accent/8 to-transparent to-85%".into(),
                );
                set("Screen.texture", "surface-grain".into());
            }
            PatternKind::Stripes => {
                set(
                    "Screen.backdrop",
                    "bg-bg bg-linear-to-b from-accent/18 via-bg to-gold/18".into(),
                );
                set(
                    "Screen.glow",
                    "bg-radial from-accent/24 via-gold/10 to-transparent to-85%".into(),
                );
                set("Screen.texture", "surface-halftone".into());
            }
            PatternKind::Sunburst => {
                set(
                    "Screen.backdrop",
                    "bg-bg bg-linear-to-br from-gold/22 via-bg to-accent/20".into(),
                );
                set(
                    "Screen.glow",
                    "bg-radial from-gold/26 via-accent/10 to-transparent to-85%".into(),
                );
                set("Screen.texture", "surface-halftone".into());
            }
            PatternKind::Grain => {
                set(
                    "Screen.backdrop",
                    "bg-bg bg-linear-to-b from-layer-2 via-bg to-bg-subtle".into(),
                );
                set(
                    "Screen.glow",
                    "bg-radial from-gold/22 via-gold/6 to-transparent to-80%".into(),
                );
                set("Screen.texture", "surface-grain".into());
            }
            PatternKind::Grid => {
                set(
                    "Screen.backdrop",
                    "bg-bg bg-linear-to-b from-accent/18 via-bg to-layer-2".into(),
                );
                set(
                    "Screen.glow",
                    "bg-radial from-accent/28 via-info/10 to-transparent to-85%".into(),
                );
                set("Screen.texture", "surface-scanlines".into());
            }
            PatternKind::Scanlines => {
                set(
                    "Screen.backdrop",
                    "bg-bg bg-linear-to-b from-layer-2 via-bg to-bg-subtle".into(),
                );
                set(
                    "Screen.glow",
                    "bg-radial from-gold/22 via-accent/8 to-transparent to-80%".into(),
                );
                set("Screen.texture", "surface-scanlines".into());
            }
            PatternKind::None => {}
        }

        // 11. In-play HUD readouts (HudPlate): the room (`Hud.plate.*`) carries no look; the ground
        // layer under it (`Hud.ground.*`) is the theme's: leaning smoke that fades into the scene for the
        // glass themes, bracketed smoked steel for tactical, gold-trimmed filigree for anime, and the
        // theme's own drawn plaque for the material themes. Data-end grounds fade the other way.
        let fade = "bg-linear-to-r data-end:bg-linear-to-l";
        let (ground_tactical, ground_ribbon, ground_emblem) = match (self.frame, self.material) {
            (FrameKind::Edge, _) => (
                format!(
                    "{c} rounded-card {fade} from-plate-hi via-plate-lo to-hud-edge backdrop-blur-thin backdrop-saturate-150 surface-rim surface-brackets shadow-plate"
                ),
                format!(
                    "{c} rounded-control bg-linear-to-r from-hud-edge via-plate-hi to-hud-edge backdrop-blur-thin surface-brackets surface-ticks shadow-plate"
                ),
                format!(
                    "{c} rounded-card {fade} from-plate-hi via-plate-hi/85 to-hud-edge backdrop-blur-thin surface-rim surface-brackets shadow-plate"
                ),
            ),
            (FrameKind::Line, _) => (
                format!(
                    "-skew-x-12 {fade} from-glass-hi via-glass-lo/80 via-70% to-hud-fade surface-scanlines border-t-2 border-gradient-[linear-gradient(90deg,var(--color-accent),var(--color-focus)/60,transparent)] data-end:border-gradient-[linear-gradient(270deg,var(--color-accent),var(--color-focus)/60,transparent)]"
                ),
                "-skew-x-12 bg-linear-to-r from-hud-edge via-glass-hi to-hud-edge surface-scanlines border-y border-gradient-[linear-gradient(90deg,transparent,var(--color-accent),var(--color-focus),transparent)] shadow-glow-sm shadow-accent/30".into(),
                format!(
                    "-skew-x-12 {fade} from-glass-hi via-glass-hi/80 via-70% to-hud-fade surface-scanlines border-b-2 border-gradient-[linear-gradient(90deg,var(--color-accent),transparent)] data-end:border-gradient-[linear-gradient(270deg,var(--color-accent),transparent)]"
                ),
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => (
                plate_surface.clone(),
                format!("{plate_surface} rounded-capsule"),
                plate_surface.clone(),
            ),
            (FrameKind::Lipped, _) => (
                format!("-skew-x-3 {plate_surface}"),
                format!("-skew-x-6 {plate_surface} rounded-control"),
                format!("-skew-x-3 {plate_surface}"),
            ),
            (_, MaterialKind::Wood | MaterialKind::Pixel) => (
                plate_surface.clone(),
                format!("{plate_surface} rounded-control"),
                plate_surface.clone(),
            ),
            _ if is_anime => (
                format!(
                    "{c} rounded-card {fade} from-plate-hi via-plate-lo/90 to-hud-edge surface-rim {lm} border-hairline border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold)/45,transparent)] data-end:border-gradient-[linear-gradient(225deg,var(--color-gold-hi),var(--color-gold)/45,transparent)]"
                ),
                "-skew-x-12 bg-linear-to-r from-hud-edge via-plate-hi to-hud-edge border-y border-gradient-[linear-gradient(90deg,transparent,var(--color-gold),var(--color-gold-hi),var(--color-gold),transparent)]".into(),
                format!(
                    "{c} rounded-card {fade} from-plate-hi via-plate-hi/80 via-70% to-hud-fade surface-rim {lm} border-b border-gradient-[linear-gradient(90deg,var(--color-gold-hi),var(--color-gold)/40,transparent)] data-end:border-gradient-[linear-gradient(270deg,var(--color-gold-hi),var(--color-gold)/40,transparent)]"
                ),
            ),
            // The default studio glass grounds stand (Hud.ground.* of the default pack).
            _ => (String::new(), String::new(), String::new()),
        };
        if !ground_tactical.is_empty() {
            set("Hud.ground.tactical", ground_tactical);
            set("Hud.ground.ribbon", ground_ribbon);
            set("Hud.ground.emblem", ground_emblem);
        }
        set(
            "Hud.ground.minimal",
            match (self.frame, self.material) {
                (_, MaterialKind::Pixel) => format!("{c} rounded-card bg-well/70"),
                (FrameKind::Lipped, _) => {
                    "bg-radial from-surface-raised/90 via-surface-raised/70 to-transparent to-90%"
                        .into()
                }
                _ => "bg-radial from-plate-hi via-plate-hi/70 to-hud-fade to-90%".into(),
            },
        );
        set(
            "Hud.accent.glow",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => "inset-0 -skew-x-12 bg-none bg-transparent inset-ring-hairline inset-ring-current shadow-glow shadow-current/45".into(),
                (FrameKind::Edge, _) => format!(
                    "inset-0 {c} rounded-card bg-none bg-transparent inset-ring-hairline inset-ring-current shadow-glow shadow-current/45"
                ),
                _ if is_anime => format!(
                    "inset-0 {c} rounded-card bg-none bg-transparent inset-ring-hairline inset-ring-current shadow-glow shadow-current/45"
                ),
                _ => format!(
                    "inset-0 {c} rounded-card bg-none bg-transparent inset-ring-hairline inset-ring-current shadow-glow shadow-current/45"
                ),
            },
        );
        set(
            "Hud.tone.accent",
            match (self.frame, self.material) {
                (FrameKind::Edge, _) => "text-accent-hi".into(),
                (FrameKind::Line, _) => "text-accent".into(),
                (_, MaterialKind::Wood | MaterialKind::Pixel) => "text-gold".into(),
                _ if is_anime => "text-gold".into(),
                (FrameKind::Lipped, _) => "text-accent-hi".into(),
                _ => "text-hud-accent".into(),
            },
        );
        set(
            "Hud.tray",
            match (self.frame, self.material) {
                (FrameKind::Lipped, _) | (_, MaterialKind::Wood | MaterialKind::Pixel) => format!(
                    "flex-row items-end gap-1.5 w-fit max-w-full px-2 py-1.5 {well_surface}"
                ),
                (FrameKind::Edge, _) => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2.5 bg-linear-to-t from-plate-lo via-plate-lo/45 to-transparent surface-ticks border-b border-gradient-[linear-gradient(90deg,transparent,var(--color-accent-hi),transparent)]".into(),
                (FrameKind::Line, _) => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2 bg-linear-to-t from-glass-lo via-glass-lo/40 to-transparent border-b-2 border-gradient-[linear-gradient(90deg,transparent,var(--color-accent),var(--color-focus),transparent)]".into(),
                _ if is_anime => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2 bg-linear-to-t from-plate-lo via-plate-lo/45 to-transparent border-b border-gradient-[linear-gradient(90deg,transparent,var(--color-gold),var(--color-gold-hi),var(--color-gold),transparent)]".into(),
                _ => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2 bg-linear-to-t from-plate-lo via-plate-lo/45 to-transparent border-b border-gradient-[linear-gradient(90deg,transparent,var(--color-hud-accent),transparent)]".into(),
            },
        );
        set(
            "Hud.counter",
            match (self.frame, self.material) {
                (FrameKind::Line, _) => "font-display text-display-sm leading-none font-black tabular-nums text-fg text-shadow-glow".into(),
                (FrameKind::Edge, _) => "font-display text-display-sm leading-none font-bold tabular-nums tracking-tight text-fg text-shadow-tag".into(),
                (_, MaterialKind::Wood) => "font-display text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-lift".into(),
                (_, MaterialKind::Pixel) => "font-display text-display-sm leading-none tabular-nums text-fg text-shadow-tag".into(),
                (FrameKind::Lipped, _) => "font-display text-display-sm leading-none font-black tabular-nums text-fg text-shadow-tag".into(),
                _ if is_anime => "font-display italic text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-tag".into(),
                _ => "font-display text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-tag".into(),
            },
        );
        set(
            "Hud.label",
            match (self.frame, self.material) {
                (FrameKind::Edge, _) => "font-display text-caption leading-tight font-bold uppercase tracking-label text-accent-ink text-shadow-tag".into(),
                (FrameKind::Line, _) => "text-caption leading-tight font-bold uppercase tracking-label text-accent-ink text-shadow-tag".into(),
                (_, MaterialKind::Wood) => "font-display text-caption leading-tight font-bold uppercase tracking-wide text-gold text-shadow-tag".into(),
                (_, MaterialKind::Pixel) => "font-display text-caption leading-tight uppercase text-fg-muted text-shadow-tag".into(),
                _ if is_anime => "font-display text-caption leading-tight font-bold uppercase tracking-label text-gold text-shadow-tag".into(),
                (FrameKind::Lipped, _) => "font-display text-caption leading-tight font-bold uppercase tracking-label text-fg text-shadow-tag".into(),
                _ => "text-caption leading-tight font-bold uppercase tracking-label text-fg-muted text-shadow-tag".into(),
            },
        );
        set(
            "Hud.divider",
            match (self.frame, self.material) {
                (_, MaterialKind::Wood) => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-gold/60 to-transparent".into(),
                (_, MaterialKind::Pixel) => "self-stretch w-0.5 my-0.5 bg-border-strong".into(),
                _ if is_anime => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-gold/55 to-transparent".into(),
                (FrameKind::Edge | FrameKind::Line, _) => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-accent/45 to-transparent".into(),
                _ => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-border-strong to-transparent".into(),
            },
        );
    }
}

/// Compiles a resolved theme recipe into a dual-scheme (Light & Dark) native
/// pack layer using the Rust OKLCH perceptual palette engine and typed
/// Surface Recipe compiler.
pub fn compile(recipe: &Map<String, Value>, read: &mut Read) -> Result<Theme, String> {
    let mut dim = |name: &str| -> Result<Option<Map<String, Value>>, String> {
        let Some(v) = recipe.get(name).and_then(Value::as_str) else {
            return Ok(None);
        };
        let src = Source::Dimension(name, v);
        load(read, &src)
            .map(Some)
            .map_err(|e| format!("{name} \"{v}\": no such value ({e})"))
    };

    let material_name = recipe.get("material").and_then(Value::as_str);
    let shape_name = recipe.get("shape").and_then(Value::as_str);
    let frame_name = recipe.get("frame").and_then(Value::as_str);
    let selection_name = recipe.get("selection").and_then(Value::as_str);
    let heading_name = recipe.get("heading").and_then(Value::as_str);
    let pattern_name = recipe.get("pattern").and_then(Value::as_str);

    // Validate referenced dimension files exist so invalid names remain errors.
    let material_doc = dim("material")?;
    let _shape_doc = dim("shape")?;
    let ty = dim("type")?;
    let motion = dim("motion")?;
    let effects = dim("effects")?;
    let sound = dim("sound")?;
    let icons = dim("icons")?;
    let density = dim("density")?;
    let _frame_doc = dim("frame")?;
    let _selection_doc = dim("selection")?;
    let _pattern_doc = dim("pattern")?;
    let _heading_doc = dim("heading")?;
    let layout_doc = dim("layout")?;

    if let Some(Value::Object(o)) = recipe.get("ornament") {
        for v in o.values() {
            let v = v.as_str().unwrap_or_default();
            let src = Source::Dimension("ornament", v);
            load(read, &src).map_err(|e| format!("ornament \"{v}\": no such value ({e})"))?;
        }
    }

    let empty = Map::new();
    let color = recipe
        .get("color")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let col = |k: &str| color.get(k).and_then(Value::as_str);
    let scheme = col("scheme")
        .or_else(|| material_doc.as_ref()?.get("scheme")?.as_str())
        .map(str::to_owned);

    let material_kind = MaterialKind::parse(material_name);
    let shape_kind = ShapeKind::parse(shape_name);
    let frame_kind = FrameKind::parse(frame_name);
    let selection_kind = SelectionKind::parse(selection_name);
    let heading_kind = HeadingKind::parse(heading_name);
    let pattern_kind = PatternKind::parse(pattern_name);

    let mut pack = Map::new();
    pack.insert(
        "about".into(),
        json!(
            recipe
                .get("about")
                .cloned()
                .unwrap_or(json!("A compiled theme recipe."))
        ),
    );
    if let Some(s) = &scheme {
        pack.insert("scheme".into(), json!(s));
    }

    // 1. Unified Rust OKLCH Perceptual Palette Engine (implements color.variant & neutralChroma!)
    let mut seeds = Map::new();
    for (key, seed) in [
        ("source", "primary"),
        ("accent", "accent"),
        ("neutral", "neutral"),
        ("danger", "danger"),
    ] {
        if let Some(c) = col(key) {
            lch(c).map_err(|e| format!("color.{key}: {e}"))?;
            seeds.insert(seed.into(), json!(c));
        }
    }
    if !seeds.is_empty() {
        pack.insert("seeds".into(), Value::Object(seeds));
    }

    let variant = col("variant").map(ColorVariant::parse).unwrap_or_default();
    let explicit_nc = color
        .get("neutralChroma")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let neutral_chroma = explicit_nc.or_else(|| {
        if material_name.is_some() {
            Some(material_kind.neutral_chroma())
        } else {
            None
        }
    });
    let palette_spec = PaletteSpec {
        primary: col("source").map(str::to_owned),
        accent: col("accent").map(str::to_owned),
        neutral: col("neutral").map(str::to_owned),
        danger: col("danger").map(str::to_owned),
        variant,
        neutral_chroma,
        ..Default::default()
    };

    let palettes = [
        generate_palette(&palette_spec, Scheme::Light),
        generate_palette(&palette_spec, Scheme::Dark),
    ];

    let mut theme = Map::new();
    let mut variants = Map::new();
    let mut colors = Map::new();

    // Populate complete dual-scheme palette whenever color or material is configured.
    if !color.is_empty() || material_name.is_some() {
        let joined = crate::pack::design::join(
            &Value::Object(palettes[0].clone()),
            &Value::Object(palettes[1].clone()),
        );
        if let Value::Object(m) = joined {
            colors.extend(m);
        }
        // High-contrast ink overrides (`prefers-contrast: more`).
        let mut more = Map::new();
        solve_inks(&palettes, &[Vec::new(), Vec::new()], &mut more, true);
        set_more(&mut pack, more);
    }

    // 2. Shape corner radii (real non-zero chamfer/pixel/squircle radii!)
    if shape_name.is_some() {
        theme.insert("radius".into(), shape_kind.radius_table());
    }

    // 3. Typography (`type` dimension)
    if let Some(t) = &ty {
        for k in ["fontFamily", "tracking"] {
            if let Some(Value::Object(m)) = t.get(k)
                && !m.is_empty()
            {
                theme.insert(k.into(), Value::Object(m.clone()));
            }
        }
        if let Some(f) = t.get("fonts") {
            pack.insert("fonts".into(), f.clone());
        }
        if let Some(Value::Object(t_theme)) = t.get("theme") {
            for (k, v) in t_theme {
                deep(theme.entry(k.clone()).or_insert(json!({})), v);
            }
        }
    }

    // 4. Typed Surface Recipe compilation (replaces 55-hole frame/*.json macros!)
    let is_pixel = material_kind == MaterialKind::Pixel
        || effects
            .as_ref()
            .and_then(|e| e.get("pixel"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let has_glow = effects
        .as_ref()
        .and_then(|e| e.get("shadow"))
        .and_then(Value::as_str)
        == Some("glow");
    let motion_name = recipe.get("motion").and_then(Value::as_str);
    let is_stepped = motion_name == Some("stepped") || is_pixel;
    let switch_motion = motion
        .as_ref()
        .and_then(|m| m.get("params"))
        .and_then(|p| p.get("switch-motion"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(if is_stepped {
            "transition-transform duration-0"
        } else {
            "transition-transform ease-spring-[520,32]"
        })
        .to_owned();

    if material_name.is_some()
        || shape_name.is_some()
        || frame_name.is_some()
        || selection_name.is_some()
        || heading_name.is_some()
        || pattern_name.is_some()
    {
        let surface_recipe = SurfaceRecipe {
            panel_marks: ornament_marks(recipe, "panel"),
            plate_marks: ornament_marks(recipe, "plate"),
            slot_marks: ornament_marks(recipe, "slot"),
            material: material_kind,
            shape: shape_kind,
            frame: frame_kind,
            selection: selection_kind,
            heading: heading_kind,
            pattern: pattern_kind,
            has_glow,
            is_pixel,
            is_stepped,
            switch_motion,
        };
        surface_recipe.compile_variants(&mut variants);
    }

    // 5. Layout, Motion & Density dimensions
    for d in [&layout_doc, &motion, &density].into_iter().flatten() {
        if let Some(layout) = d.get("layout") {
            deep(pack.entry("layout").or_insert(json!({})), layout);
        }
        if let Some(Value::Object(v)) = d.get("variants") {
            for (slot, classes) in v {
                variants.insert(slot.clone(), classes.clone());
            }
        }
        if let Some(Value::Object(t)) = d.get("theme") {
            for (k, v) in t {
                deep(theme.entry(k.clone()).or_insert(json!({})), v);
            }
        }
    }

    // 6. Sound dimension
    if let Some(s) = sound.as_ref().and_then(|s| s.get("sounds")) {
        pack.insert("sounds".into(), s.clone());
    }

    // 7. Icons dimension (resolves against generated light/dark palettes)
    if let Some(i) = &icons {
        if let Some(set) = i.get("set") {
            pack.insert("iconSet".into(), set.clone());
        }
        if let Some(Value::Object(cs)) = i.get("colors") {
            for (k, v) in cs {
                let v = v.as_str().unwrap_or_default();
                let resolved = if v.starts_with('#') {
                    json!(v)
                } else if v == "outline" {
                    json!({
                        "light": palettes[0].get("fg").and_then(Value::as_str).unwrap_or("#111827"),
                        "dark": palettes[1].get("bg").and_then(Value::as_str).unwrap_or("#090d16"),
                    })
                } else {
                    match (palettes[0].get(v), palettes[1].get(v)) {
                        (Some(l), Some(d)) => json!({ "light": l, "dark": d }),
                        _ => {
                            return Err(format!(
                                "icons.colors.{k}: \"{v}\" is no colour or palette role"
                            ));
                        }
                    }
                };
                colors.insert(k.clone(), resolved);
            }
        }
    }

    // 8. Effects dimension (text glow & elevation shadow personality, adaptive in light & dark)
    if let Some(ef) = &effects {
        let light_accent = palettes[0]
            .get("accent")
            .and_then(Value::as_str)
            .unwrap_or("#2563eb");
        let dark_accent = palettes[1]
            .get("accent")
            .and_then(Value::as_str)
            .unwrap_or("#6ea8ff");

        let glow = ef.get("textGlow").and_then(Value::as_f64).unwrap_or(0.0);
        if glow > 0.0 {
            let blur = (glow * 22.0).round().clamp(4.0, 16.0) as u32;
            let dark_alpha = (glow.clamp(0.0, 1.0) * 230.0).round() as u8;
            let light_alpha = (glow.clamp(0.0, 1.0) * 90.0).round() as u8;
            let mut ts = Map::new();
            ts.insert(
                "glow".into(),
                json!({
                    "light": format!("0 0 {blur}px {light_accent}{light_alpha:02x}"),
                    "dark": format!("0 0 {blur}px {dark_accent}{dark_alpha:02x}"),
                }),
            );
            deep(
                theme.entry("textShadow").or_insert(json!({})),
                &Value::Object(ts),
            );
        }

        if let Some(kind) = ef.get("shadow").and_then(Value::as_str) {
            let mut sh = Map::new();
            match kind {
                "none" if is_pixel => {
                    sh.insert(
                        "panel".into(),
                        json!({ "light": "0 4px 0 0 #3a200c4d", "dark": "0 4px 0 0 #070510b3" }),
                    );
                    sh.insert(
                        "plate".into(),
                        json!({ "light": "0 3px 0 0 #3a200c40", "dark": "0 3px 0 0 #07051099" }),
                    );
                    sh.insert(
                        "float".into(),
                        json!({ "light": "0 3px 0 0 #3a200c4d", "dark": "0 3px 0 0 #070510a6" }),
                    );
                    sh.insert(
                        "overlay".into(),
                        json!({ "light": "0 5px 0 0 #3a200c59", "dark": "0 5px 0 0 #070510cc" }),
                    );
                    sh.insert(
                        "raise".into(),
                        json!({ "light": "0 2px 0 0 #3a200c40", "dark": "0 2px 0 0 #0705108c" }),
                    );
                    sh.insert(
                        "raise-hover".into(),
                        json!({ "light": "0 3px 0 0 #3a200c52", "dark": "0 3px 0 0 #070510a6" }),
                    );
                }
                "none" => {
                    for k in ["panel", "plate", "float", "overlay", "raise", "raise-hover"] {
                        sh.insert(k.into(), json!("none"));
                    }
                }
                "glow" => {
                    sh.insert(
                        "glow-sm".into(),
                        json!({
                            "light": format!("0 0 8px 0 {light_accent}55"),
                            "dark": format!("0 0 10px 0 {dark_accent}bb"),
                        }),
                    );
                    sh.insert(
                        "glow".into(),
                        json!({
                            "light": format!("0 0 14px 0 {light_accent}66"),
                            "dark": format!("0 0 16px 0 {dark_accent}cc"),
                        }),
                    );
                    sh.insert(
                        "glow-lg".into(),
                        json!({
                            "light": format!("0 0 22px 0 {light_accent}77"),
                            "dark": format!("0 0 26px 0 {dark_accent}e6"),
                        }),
                    );
                    sh.insert(
                        "plate".into(),
                        json!({
                            "light": format!("inset 0 1px 0 0 #ffffffcc, 0 0 12px -2px {light_accent}2b, 0 6px 18px -6px #0f172a24"),
                            "dark": format!("inset 0 1px 0 0 #ffffff1f, 0 0 14px -2px {dark_accent}59, 0 6px 18px -6px #00000099"),
                        }),
                    );
                    sh.insert(
                        "panel".into(),
                        json!({
                            "light": format!("inset 0 1px 0 0 #ffffffdd, 0 0 18px -4px {light_accent}24, 0 18px 40px -14px #0f172a28"),
                            "dark": format!("inset 0 1px 0 0 #ffffff24, 0 0 22px -4px {dark_accent}4d, 0 20px 44px -16px #000000cc"),
                        }),
                    );
                }
                "soft" if material_kind == MaterialKind::Wood => {
                    sh.insert(
                        "panel".into(),
                        json!({
                            "light": "inset 0 1px 0 0 #fff7e6cc, 0 16px 38px -12px #2b180838",
                            "dark": "inset 0 1px 0 0 #f0c46324, 0 20px 46px -12px #0a0502b3"
                        }),
                    );
                    sh.insert(
                        "plate".into(),
                        json!({
                            "light": "inset 0 1px 0 0 #fff7e6b8, 0 6px 18px -4px #2b18082b",
                            "dark": "inset 0 1px 0 0 #f0c4631c, 0 8px 22px -4px #0a05028c"
                        }),
                    );
                    sh.insert(
                        "float".into(),
                        json!({
                            "light": "0 8px 24px -6px #2b180830",
                            "dark": "0 10px 28px -6px #0a050299"
                        }),
                    );
                }
                "soft" => {
                    sh.insert(
                        "panel".into(),
                        json!({
                            "light": "inset 0 1px 0 0 #ffffffcc, 0 14px 36px -12px #0f172a28",
                            "dark": "inset 0 1px 0 0 #ffffff18, 0 18px 42px -12px #00000099"
                        }),
                    );
                    sh.insert(
                        "plate".into(),
                        json!({
                            "light": "inset 0 1px 0 0 #ffffffb8, 0 6px 18px -4px #0f172a20",
                            "dark": "inset 0 1px 0 0 #ffffff14, 0 8px 22px -4px #00000073"
                        }),
                    );
                    sh.insert(
                        "float".into(),
                        json!({
                            "light": "0 8px 24px -6px #0f172a24",
                            "dark": "0 10px 28px -6px #00000080"
                        }),
                    );
                }
                "drop" if material_kind == MaterialKind::Flat => {
                    // Chunky comic solid ink-drop offset
                    sh.insert(
                        "panel".into(),
                        json!({
                            "light": "0 5px 0 0 #1e122bcc, 0 14px 28px -10px #1e122b33",
                            "dark": "0 5px 0 0 #09040fe0, 0 16px 32px -10px #000000b3",
                        }),
                    );
                    sh.insert(
                        "plate".into(),
                        json!({
                            "light": "0 4px 0 0 #1e122bb3",
                            "dark": "0 4px 0 0 #09040fcc",
                        }),
                    );
                    sh.insert(
                        "raise".into(),
                        json!({
                            "light": "0 3px 0 0 #1e122bcc",
                            "dark": "0 3px 0 0 #09040fe0",
                        }),
                    );
                }
                "drop" => {
                    // Glossy toy plastic (Candy): juicy berry-violet shadow
                    sh.insert(
                        "panel".into(),
                        json!({
                            "light": "0 6px 0 0 #2b124c2e, 0 16px 34px -10px #2b124c30",
                            "dark": "0 6px 0 0 #0a041899, 0 18px 36px -10px #06020fb3",
                        }),
                    );
                    sh.insert(
                        "plate".into(),
                        json!({
                            "light": "0 4px 0 0 #2b124c24, 0 8px 20px -6px #2b124c24",
                            "dark": "0 4px 0 0 #0a041880, 0 10px 22px -6px #06020f99",
                        }),
                    );
                    sh.insert(
                        "raise".into(),
                        json!({
                            "light": "0 3px 0 0 #2b124c2e",
                            "dark": "0 3px 0 0 #0a04188c",
                        }),
                    );
                }
                _ => {}
            }
            if !sh.is_empty() {
                deep(
                    theme.entry("shadow").or_insert(json!({})),
                    &Value::Object(sh),
                );
            }
        }
    }

    if let Some(d) = density
        .as_ref()
        .and_then(|d| d.get("density").and_then(Value::as_str))
    {
        pack.insert("density".into(), json!(d));
    }

    // Ensure every <role>-fg pair holds >= 4.5:1 with alpha-aware compositing!
    if !colors.is_empty() {
        solve_pairs(&palettes, &mut colors);
        theme.insert("colors".into(), Value::Object(colors));
    }
    if !theme.is_empty() {
        pack.insert("theme".into(), Value::Object(theme));
    }
    if !variants.is_empty() {
        pack.insert("variants".into(), Value::Object(variants));
    }

    let over = recipe
        .get("pack")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    Ok(Theme {
        pack,
        // GPU-native themes emit ZERO unused procedural PNGs into `.ogb`!
        art: Value::Null,
        over,
        effects: effects.map(|mut e| {
            e.remove("about");
            e
        }),
        density: density.and_then(|d| d.get("density")?.as_str().map(str::to_owned)),
    })
}
