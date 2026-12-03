//! In-play HUD readouts (HudPlate): the grounds under their rooms, tray,
//! counter, label, divider, accent tone and glow.

use super::look::Look;
use super::recipe::*;

pub(super) fn hud(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        lm,
        plate_surface,
        well_surface,
        ..
    } = look;
    // The room (`Hud.plate.*`) carries no look; the ground layer under it
    // (`Hud.ground.*`) is the theme's: leaning smoke that fades into the scene
    // for the glass themes, bracketed smoked steel for edge frames,
    // gold-trimmed filigree for gilt frames, and the theme's own drawn plaque
    // for the material themes. Data-end grounds fade the other way.
    let fade = "bg-linear-to-r data-end:bg-linear-to-l";
    let (ground_tactical, ground_ribbon, ground_emblem) = match (look.frame, look.material) {
        (FrameKind::Edge, _) => (
            format!(
                "{c} rounded-card {fade} from-plate-hi via-plate-lo to-hud-edge backdrop-blur-thin backdrop-saturate-150 surface-rim surface-brushed surface-brackets shadow-plate"
            ),
            format!(
                "{c} rounded-control bg-linear-to-r from-hud-edge via-plate-hi to-hud-edge surface-brushed surface-brackets surface-ticks shadow-plate"
            ),
            format!(
                "{c} rounded-card {fade} from-plate-hi via-plate-hi/85 to-hud-edge backdrop-blur-thin surface-rim surface-brushed surface-brackets shadow-plate"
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
        (FrameKind::Gilt, _) => (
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
        match (look.frame, look.material) {
            // No opaque beige slab behind Boss Bar or frameless HUD readouts in pixel mode.
            (_, MaterialKind::Pixel) => "bg-transparent".into(),
            (FrameKind::Lipped, _) => {
                "bg-radial from-surface-raised/90 via-surface-raised/70 to-transparent to-90%"
                    .into()
            }
            _ => "bg-radial from-plate-hi via-plate-hi/70 to-hud-fade to-90%".into(),
        },
    );
    set(
        "Hud.accent.glow",
        match (look.frame, look.material) {
            (_, MaterialKind::Pixel) => {
                format!("inset-0 {c} rounded-card bg-none bg-transparent inset-ring-regular inset-ring-current")
            }
            (FrameKind::Line, _) => "inset-0 -skew-x-12 bg-none bg-transparent inset-ring-hairline inset-ring-current shadow-glow shadow-current/45".into(),
            _ => format!(
                "inset-0 {c} rounded-card bg-none bg-transparent inset-ring-hairline inset-ring-current shadow-glow shadow-current/45"
            ),
        },
    );
    set(
        "Hud.tone.accent",
        match (look.frame, look.material) {
            (FrameKind::Edge, _) => "text-accent-hi".into(),
            (FrameKind::Line, _) => "text-accent".into(),
            (_, MaterialKind::Wood | MaterialKind::Pixel) => "text-gold".into(),
            (FrameKind::Gilt, _) => "text-gold".into(),
            (FrameKind::Lipped, _) => "text-accent-hi".into(),
            _ => "text-hud-accent".into(),
        },
    );
    set(
        "Hud.tray",
        match (look.frame, look.material) {
            (FrameKind::Lipped, _) | (_, MaterialKind::Wood | MaterialKind::Pixel) => format!(
                "flex-row items-end gap-1.5 w-fit max-w-full px-2 py-1.5 {well_surface}"
            ),
            (FrameKind::Edge, _) => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2.5 bg-linear-to-t from-plate-lo via-plate-lo/45 to-transparent surface-ticks border-b border-gradient-[linear-gradient(90deg,transparent,var(--color-accent-hi),transparent)]".into(),
            (FrameKind::Line, _) => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2 bg-linear-to-t from-glass-lo via-glass-lo/40 to-transparent border-b-2 border-gradient-[linear-gradient(90deg,transparent,var(--color-accent),var(--color-focus),transparent)]".into(),
            (FrameKind::Gilt, _) => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2 bg-linear-to-t from-plate-lo via-plate-lo/45 to-transparent border-b border-gradient-[linear-gradient(90deg,transparent,var(--color-gold),var(--color-gold-hi),var(--color-gold),transparent)]".into(),
            _ => "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2 bg-linear-to-t from-plate-lo via-plate-lo/45 to-transparent border-b border-gradient-[linear-gradient(90deg,transparent,var(--color-hud-accent),transparent)]".into(),
        },
    );
    set(
        "Hud.counter",
        if look.heavy_display {
            "font-rounded text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-tag".into()
        } else {
            match (look.frame, look.material) {
                (FrameKind::Line, _) => "font-display text-display-sm leading-none font-black tabular-nums text-fg text-stroke-2 text-stroke-plate-lo text-shadow-glow".into(),
                (FrameKind::Edge, _) => "font-display text-display-sm leading-none font-bold tabular-nums tracking-tight text-fg text-shadow-tag".into(),
                (_, MaterialKind::Wood) => "font-display text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-lift".into(),
                (_, MaterialKind::Pixel) => "font-display text-display-sm leading-none tabular-nums text-fg text-shadow-tag".into(),
                (FrameKind::Lipped, _) => "font-rounded text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-tag".into(),
                (FrameKind::Gilt, _) => "font-display italic text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-tag".into(),
                _ => "font-display text-display-sm leading-none font-bold tabular-nums text-fg text-shadow-tag".into(),
            }
        },
    );
    set(
        "Hud.label",
        if look.heavy_display {
            "font-rounded text-caption leading-tight font-bold uppercase tracking-label text-fg text-shadow-tag".into()
        } else {
            match (look.frame, look.material) {
                (FrameKind::Edge, _) => "font-display text-caption leading-tight font-bold uppercase tracking-label text-accent-ink text-shadow-tag".into(),
                (FrameKind::Line, _) => "text-caption leading-tight font-bold uppercase tracking-label text-accent-ink text-shadow-tag".into(),
                (_, MaterialKind::Wood) => "font-display text-caption leading-tight font-bold uppercase tracking-wide text-gold text-shadow-tag".into(),
                (_, MaterialKind::Pixel) => "font-display text-caption leading-tight uppercase text-fg-muted text-shadow-tag".into(),
                (FrameKind::Gilt, _) => "font-display text-caption leading-tight font-bold uppercase tracking-label text-gold text-shadow-tag".into(),
                (FrameKind::Lipped, _) => "font-rounded text-caption leading-tight font-bold uppercase tracking-label text-fg text-shadow-tag".into(),
                _ => "text-caption leading-tight font-bold uppercase tracking-label text-fg-muted text-shadow-tag".into(),
            }
        },
    );
    set(
        "Hud.divider",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-gold/60 to-transparent".into(),
            (_, MaterialKind::Pixel) => "self-stretch w-0.5 my-0.5 bg-border-strong".into(),
            (FrameKind::Gilt, _) => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-gold/55 to-transparent".into(),
            (FrameKind::Edge | FrameKind::Line, _) => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-accent/45 to-transparent".into(),
            _ => "self-stretch w-px my-0.5 bg-linear-to-b from-transparent via-border-strong to-transparent".into(),
        },
    );
}
