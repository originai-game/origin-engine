//! The look every slot section reads: a [`SurfaceRecipe`]'s dimension values
//! with the classes derived from them once (corners, marks, motion, radii,
//! label type) and the four surface fills the framed slots stand on.

use super::recipe::*;

pub(super) struct Look {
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
    /// True when the `type` dimension uses an ultra-heavy novelty display face
    /// (`Luckiest Guy`, `Titan One`, `Bangers`, `Lilita One`) that collapses below
    /// ~24px — reserve `font-display` strictly for `>= 24px` display headings and
    /// render controls, badges, keycaps, and HUD numerals in `font-rounded`.
    pub(super) heavy_display: bool,
    /// The switch thumb's transition.
    pub(super) switch_motion: String,
    /// The corner shape of buttons, cards, plates and controls.
    pub(super) c: &'static str,
    /// The ornament marks on plates (cards and HUD grounds draw them too).
    pub(super) lm: &'static str,
    /// A control's state transition.
    pub(super) step_t: &'static str,
    /// The popover and menu enter and exit.
    pub(super) pop_motion: &'static str,
    /// The tooltip and command enter and exit.
    pub(super) tip_motion: &'static str,
    pub(super) btn_radius: &'static str,
    /// The radius of chips, tracks, pills and grabbers.
    pub(super) chip_radius: &'static str,
    /// The type of button, tab, menu and prompt labels.
    pub(super) label_type: &'static str,
    /// Panels, dialogs and sheets.
    pub(super) panel_surface: String,
    /// Plates, popovers, menus, tooltips and the prompt.
    pub(super) plate_surface: String,
    /// Wells and empty states.
    pub(super) well_surface: String,
    /// Tiles, slots and avatars.
    pub(super) tile_surface: String,
}

impl Look {
    pub(super) fn new(r: SurfaceRecipe) -> Self {
        let c = r.shape.corner_class(r.material);
        let cp = r.shape.panel_corner_class(r.material);
        let (pm, lm, sm) = (r.panel_marks, r.plate_marks, r.slot_marks);
        let step_t = if r.is_stepped {
            "transition duration-0"
        } else {
            "transition duration-instant"
        };
        let pop_motion = if r.is_stepped {
            "transition duration-0"
        } else {
            "transition duration-instant ease-out starting:opacity-0 starting:scale-95 starting:-translate-y-1 exit:opacity-0 exit:duration-90"
        };
        let tip_motion = if r.is_stepped {
            "transition duration-0"
        } else {
            "transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90"
        };
        let btn_radius = match (r.frame, r.material, r.shape) {
            (FrameKind::Lipped, MaterialKind::Plastic, _) => "rounded-capsule",
            _ => "rounded-button",
        };
        let chip_radius = match r.shape {
            ShapeKind::Pixel | ShapeKind::Cut4 | ShapeKind::Cut | ShapeKind::Sharp => {
                "rounded-control"
            }
            _ => "rounded-capsule",
        };
        let label_type = if r.heavy_display {
            "font-rounded font-bold"
        } else {
            match (r.frame, r.material) {
                (FrameKind::Line, _) => "font-bold uppercase tracking-label",
                (FrameKind::Edge, _) => "font-display font-semibold uppercase tracking-label",
                (FrameKind::Lipped, MaterialKind::Plastic) => "font-rounded font-bold",
                (FrameKind::Lipped, MaterialKind::Flat) => "font-rounded font-bold",
                (_, MaterialKind::Wood) => "font-display font-bold",
                (_, MaterialKind::Pixel) => "font-display",
                (FrameKind::Gilt, _) => "font-display font-semibold tracking-wide",
                _ => "font-semibold",
            }
        };

        // The surface fills, borders and GPU material shading, by frame and material.
        // Backdrop blur is reserved strictly for top-level overlays (`panel_surface`,
        // `Dialog.frame`, `Sheet.frame`, `Hud.ground.*`) — NEVER nested `plate_surface`
        // cards — so multi-card screens stay cleanly inside the GPU filter budget.
        let (panel_surface, plate_surface, well_surface, tile_surface) = match (r.frame, r.material)
        {
            // Line: translucent glass, scanlines and an accent-to-focus gradient rim.
            (FrameKind::Line, _) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-scanlines text-fg shadow-panel border-regular border-gradient-[linear-gradient(135deg,var(--color-accent),var(--color-focus)/85)]"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim text-fg shadow-plate inset-ring-hairline inset-ring-accent/75"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-accent/55"
                ),
                format!(
                    "{c} rounded-card bg-tile text-fg shadow-sunk inset-ring-hairline inset-ring-accent/55 {step_t} hover:inset-ring-accent hover:shadow-glow-sm active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent selected:shadow-glow"
                ),
            ),
            // Edge: smoked low-tint steel glass, brushed metal sheen and GPU corner brackets.
            (FrameKind::Edge, _) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-brushed surface-grain {pm} text-fg shadow-panel inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim surface-brushed {lm} text-fg shadow-plate inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted"
                ),
                format!(
                    "{c} rounded-card bg-tile {sm} text-fg shadow-sunk inset-ring-hairline inset-ring-border {step_t} hover:inset-ring-accent hover:brightness-110 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent-hi selected:shadow-glow-sm selected:shadow-accent-hi/40"
                ),
            ),
            // Lipped plastic: squircle corners, a bottom lip and a top specular rim.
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
            // Lipped: thick ink outlines (`border-border-strong`), halftone shading and a lip.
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
            // Wood: carved wood with a gold gradient bezel.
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
                // One inset ring, so `Tile.rarity.*` never meets an outer border.
                format!(
                    "{c} rounded-card bg-tile surface-bevel text-fg shadow-sunk inset-ring-hairline inset-ring-gold/45 {step_t} hover:inset-ring-gold hover:brightness-110 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-gold selected:shadow-glow-sm"
                ),
            ),
            // Pixel: staircase corners and hard pixel shadows.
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
                    "{c} rounded-card bg-tile surface-bevel text-fg shadow-sunk inset-ring-regular inset-ring-border-strong {step_t} hover:inset-ring-accent active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-gold-fill"
                ),
            ),
            // Metal: brushed alloy plates with carved bevels and specular top rim.
            (_, MaterialKind::Metal) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-surface-raised to-surface surface-brushed surface-bevel surface-rim {pm} text-fg shadow-panel inset-ring-regular inset-ring-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-surface-raised to-layer-2 surface-brushed surface-rim {lm} text-fg shadow-plate inset-ring-hairline inset-ring-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-well surface-brushed text-fg shadow-sunk inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-tile surface-brushed surface-bevel {sm} text-fg shadow-sunk inset-ring-hairline inset-ring-border-strong {step_t} hover:inset-ring-accent hover:brightness-110 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent"
                ),
            ),
            // Stone: chiseled mineral grain with deep carved bevels.
            (_, MaterialKind::Stone) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-surface-raised to-surface surface-grain surface-bevel {pm} text-fg shadow-panel border-regular border-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-surface-raised to-layer-2 surface-grain surface-bevel {lm} text-fg shadow-plate border-hairline border-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-well surface-grain text-fg shadow-sunk inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-tile surface-grain surface-bevel text-fg shadow-sunk inset-ring-hairline inset-ring-border-strong {step_t} hover:inset-ring-accent active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent"
                ),
            ),
            // Paper & Cloth: tactile woven/parchment grain without glass blur.
            (_, MaterialKind::Paper | MaterialKind::Cloth) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-surface-raised to-surface surface-grain {pm} text-fg shadow-panel border-hairline border-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-surface-raised surface-grain {lm} text-fg shadow-plate border-hairline border-border"
                ),
                format!(
                    "{c} rounded-card bg-well surface-grain text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted"
                ),
                format!(
                    "{c} rounded-card bg-tile surface-grain text-fg shadow-sunk inset-ring-hairline inset-ring-border {step_t} hover:inset-ring-accent active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent"
                ),
            ),
            // Ink & Matte: crisp opaque editorial/cel surfaces without frosted blur.
            (_, MaterialKind::Ink | MaterialKind::Matte) => (
                format!(
                    "{cp} rounded-panel bg-surface {pm} text-fg shadow-panel border-regular border-border-strong"
                ),
                format!(
                    "{c} rounded-card bg-surface-raised {lm} text-fg shadow-plate border-hairline border-border"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted"
                ),
                format!(
                    "{c} rounded-card bg-tile text-fg shadow-sunk inset-ring-hairline inset-ring-border {step_t} hover:inset-ring-accent active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent"
                ),
            ),
            // Gilt: velvet glass, a gold gradient hairline and top-level GPU filigree.
            (FrameKind::Gilt, _) => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim {pm} text-fg shadow-panel border-hairline border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold)/70,var(--color-gold)/20,var(--color-gold)/75)]"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim {lm} text-fg shadow-plate inset-ring-hairline inset-ring-gold/35"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-gold/20"
                ),
                format!(
                    "{c} rounded-card bg-tile {sm} text-fg shadow-sunk inset-ring-hairline inset-ring-gold/30 {step_t} hover:inset-ring-gold hover:shadow-glow-sm hover:shadow-gold/30 hover:brightness-105 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-gold selected:shadow-glow-sm selected:shadow-gold/40"
                ),
            ),
            // Otherwise: frosted glass.
            _ => (
                format!(
                    "{cp} rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-grain {pm} text-fg shadow-panel inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim {lm} text-fg shadow-plate inset-ring-hairline inset-ring-border"
                ),
                format!(
                    "{c} rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted"
                ),
                format!(
                    "{c} rounded-card bg-tile text-fg shadow-sunk inset-ring-hairline inset-ring-border {step_t} hover:inset-ring-rim-strong hover:brightness-105 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent selected:shadow-slot-selected"
                ),
            ),
        };
        Look {
            material: r.material,
            shape: r.shape,
            frame: r.frame,
            selection: r.selection,
            heading: r.heading,
            pattern: r.pattern,
            dark: r.dark,
            has_glow: r.has_glow,
            is_pixel: r.is_pixel,
            is_stepped: r.is_stepped,
            heavy_display: r.heavy_display,
            switch_motion: r.switch_motion,
            c,
            lm,
            step_t,
            pop_motion,
            tip_motion,
            btn_radius,
            chip_radius,
            label_type,
            panel_surface,
            plate_surface,
            well_surface,
            tile_surface,
        }
    }
}
