//! The focus ring and the framed surfaces: panels, plates, wells, avatars,
//! empty states, and the overlays drawn on them (dialog, sheet, popover,
//! menu, command, tooltip).

use super::look::Look;
use super::recipe::*;

pub(super) fn surfaces(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        step_t,
        pop_motion,
        tip_motion,
        chip_radius,
        label_type,
        panel_surface,
        plate_surface,
        well_surface,
        tile_surface,
        ..
    } = look;
    // The focus ring.
    set(
        "Focus.ring",
        match (look.frame, look.material) {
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
            (FrameKind::Gilt, _) => {
                "outline-regular outline-focus outline-offset-2 shadow-glow-sm shadow-focus/45 transition duration-instant".into()
            }
            _ => "outline-thick outline-focus outline-offset-2 transition duration-instant".into(),
        },
    );

    // Panels, plates, wells, avatars and empty states.
    set("Panel.frame", format!("p-panel {panel_surface}"));
    set("Panel.frame.tight", "p-panel-tight".into());
    set("Panel.frame.flush", "p-0".into());
    set(
        "Panel.frame.plate",
        format!("p-panel-tight {plate_surface}"),
    );
    set(
        "Panel.title",
        match (look.frame, look.material) {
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
                "font-display text-title font-bold leading-tight text-fg".into()
            }
            (FrameKind::Gilt, _) => {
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
    // Pixel and lipped borders are thick: their tags take more clearance.
    set(
        "Plate.frame.tag",
        if look.is_pixel || look.frame == FrameKind::Lipped {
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

    // Overlays: dialog, sheet, popover, menu, command and tooltip.
    set(
        "Dialog.scrim",
        if look.is_pixel {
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
        match (look.frame, look.material) {
            (FrameKind::Edge, _) => {
                "font-display text-title font-bold leading-tight uppercase tracking-label text-fg".into()
            }
            (FrameKind::Line, _) => {
                "font-display text-title font-bold leading-tight uppercase tracking-label text-accent-ink text-shadow-glow".into()
            }
            (_, MaterialKind::Wood) => {
                "font-display text-title font-bold leading-tight text-gold".into()
            }
            (FrameKind::Gilt, _) => {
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
            if look.is_stepped {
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
    let group_label = match (look.frame, look.material) {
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
            "max-w-pane-xs px-3 py-2 {plate_surface} rounded-control text-sm font-semibold leading-snug shadow-float {tip_motion}"
        ),
    );
    set(
        "Tooltip.arrow",
        match (look.frame, look.material) {
            (FrameKind::Line, _) => {
                "size-2 rotate-45 bg-plate-lo inset-ring-hairline inset-ring-accent/75".into()
            }
            (FrameKind::Lipped, MaterialKind::Flat) => {
                "size-2 rotate-45 bg-surface-raised border-hairline border-border-strong".into()
            }
            (FrameKind::Lipped, MaterialKind::Plastic) => {
                "size-2 rotate-45 bg-surface-raised inset-ring-hairline inset-ring-border".into()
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
}
