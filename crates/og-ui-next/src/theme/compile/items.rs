//! Collection items: rows, chips, badges, slots, tiles, cards and the radial
//! menu.

use super::look::Look;
use super::recipe::*;

pub(super) fn items(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        lm,
        chip_radius,
        tile_surface,
        ..
    } = look;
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
        match (look.frame, look.material) {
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
        match (look.frame, look.material) {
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
    set("Tile.frame", tile_surface.clone());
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
        match (look.frame, look.material) {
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
            (FrameKind::Gilt, _) => format!(
                "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim {lm} text-fg shadow-float border-hairline border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold)/45,var(--color-gold)/70)]"
            ),
            (FrameKind::Edge, _) => format!(
                "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-brushed surface-rim {lm} text-fg shadow-float inset-ring-hairline inset-ring-border"
            ),
            _ => format!(
                "flex-col overflow-hidden {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border"
            ),
        },
    );
    set(
        "Card.header",
        match (look.frame, look.material) {
            (FrameKind::Line, _) => {
                "px-3 py-1.5 bg-layer-2/90 border-b border-accent/50 font-display font-bold uppercase tracking-label text-sm text-accent-ink".into()
            }
            (_, MaterialKind::Wood) => {
                "px-3 py-1.5 bg-layer-3/95 border-b border-gold/45 font-display font-bold text-sm text-gold".into()
            }
            (_, MaterialKind::Pixel) => {
                "px-3 py-2 bg-layer-3 border-b-2 border-border-strong font-display font-bold text-sm text-fg".into()
            }
            (FrameKind::Gilt, _) => {
                "px-3 py-1.5 bg-linear-to-r from-gold-surface to-layer-3/90 border-s-4 border-gold border-b border-gold/30 font-display italic font-bold text-sm text-fg".into()
            }
            (FrameKind::Edge, _) => {
                "px-3 py-1.5 bg-layer-3/90 border-s-2 border-accent-hi border-b border-border-muted font-display font-bold uppercase tracking-label text-sm text-fg".into()
            }
            (FrameKind::Lipped, _) => {
                "px-3 py-1.5 bg-layer-3/85 border-b border-border-muted font-rounded font-bold text-sm text-fg".into()
            }
            _ if look.heavy_display => {
                "px-3 py-1.5 bg-layer-3/85 border-b border-border-muted font-rounded font-bold text-sm text-fg".into()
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
    // the `nine-disc` wedge into a half-size inner square.
    set(
        "Radial.disc",
        match (look.frame, look.material) {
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
        if look.is_pixel {
            "corner-round rounded-full bg-accent text-accent-fg border-regular border-border-strong"
                .into()
        } else {
            "corner-round rounded-full bg-accent text-accent-fg inset-ring-regular inset-ring-lit shadow-glow shadow-accent/60".into()
        },
    );
    set(
        "Radial.center",
        match (look.frame, look.material) {
            (FrameKind::Line, _) => {
                "corner-round rounded-full bg-linear-to-b from-plate-hi to-plate-lo surface-rim text-fg shadow-float inset-ring-hairline inset-ring-accent/75".into()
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
                "corner-round rounded-full bg-linear-to-b from-plate-hi to-plate-lo surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border".into()
            }
        },
    );
}
