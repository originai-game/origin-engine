//! Screen chrome: the hint bar, input glyph keycaps, the screen veil and the
//! prompt.

use super::look::Look;
use super::recipe::*;

pub(super) fn chrome(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        chip_radius,
        label_type,
        plate_surface,
        step_t,
        ..
    } = look;
    // The hint bar and the input glyph keycap.
    let hint_bar = match (look.frame, look.material) {
        (FrameKind::Edge, _) => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} rounded-control bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim surface-brushed surface-ticks inset-ring-hairline inset-ring-border shadow-plate text-xs font-semibold uppercase tracking-label text-fg"
        ),
        (FrameKind::Line, _) => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} rounded-control bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim inset-ring-hairline inset-ring-accent/75 shadow-plate text-xs font-bold uppercase tracking-label text-fg"
        ),
        (_, MaterialKind::Wood) => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} rounded-card bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel border-hairline border-gold/60 shadow-plate text-lg font-display font-semibold text-fg"
        ),
        (_, MaterialKind::Pixel) => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} rounded-card bg-surface surface-bevel border-regular border-border-strong shadow-plate text-lg font-display text-fg"
        ),
        (FrameKind::Lipped, MaterialKind::Flat) => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} rounded-card bg-surface-raised surface-lip border-regular border-border-strong inset-ring-hairline inset-ring-lit shadow-plate text-lg font-rounded font-bold text-fg"
        ),
        (FrameKind::Lipped, MaterialKind::Plastic) => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} rounded-capsule bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim inset-ring-regular inset-ring-border shadow-plate text-lg font-rounded font-bold text-fg"
        ),
        _ => format!(
            "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-5 py-2 {c} {chip_radius} bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim inset-ring-hairline inset-ring-border shadow-plate text-lg font-semibold text-fg"
        ),
    };
    set("Hint.bar", hint_bar.clone());
    set("HintBar.frame", hint_bar.clone());
    // On a screen's footer the hints are its legend: type along a band at
    // the screen's foot in a dark look, with no plate of their own. A light
    // look's dark ink keeps its plate.
    let legend_type = match (look.frame, look.material) {
        (FrameKind::Edge, _) => "text-sm font-semibold uppercase tracking-label",
        (FrameKind::Line, _) => "text-sm font-bold uppercase tracking-label",
        (_, MaterialKind::Wood) => "text-lg font-display font-semibold",
        _ => "text-lg font-semibold",
    };
    set(
        "HintBar.stage",
        if look.dark {
            format!(
                "flex-row flex-wrap items-center gap-x-6 gap-y-1 max-w-full {legend_type} text-fg text-shadow-lift text-shadow-stage"
            )
        } else {
            hint_bar
        },
    );
    set(
        "Screen.footer",
        if look.dark {
            "pt-3 border-t border-fg/15".into()
        } else {
            String::new()
        },
    );

    // A hint a pointer presses: the plain hint at rest, lit in the bar's own accent.
    let hint_lit = match (look.frame, look.material) {
        (FrameKind::Edge, _) => {
            "hover:bg-accent-hi/12 hover:text-accent-ink active:bg-accent-hi/20 active:scale-press"
        }
        (FrameKind::Line, _) => {
            "hover:bg-accent/15 hover:text-accent-ink hover:shadow-glow-sm hover:shadow-accent/40 active:bg-accent/25 active:scale-press"
        }
        (_, MaterialKind::Wood) => {
            "hover:bg-gold/15 hover:text-gold-hi active:bg-gold/25 active:scale-press"
        }
        (_, MaterialKind::Pixel) => {
            "hover:bg-accent-surface hover:text-accent-ink active:bg-pressed"
        }
        (FrameKind::Lipped, _) => {
            "hover:bg-accent-surface hover:text-accent-ink active:bg-pressed active:scale-press"
        }
        (FrameKind::Gilt, _) => {
            "hover:bg-gold/15 hover:text-gold-hi active:bg-gold/25 active:scale-press"
        }
        _ => "hover:bg-hover active:bg-pressed active:scale-press",
    };
    let hint_radius = match (look.frame, look.material) {
        (FrameKind::Lipped, MaterialKind::Plastic) => "rounded-capsule",
        _ => "rounded-control",
    };
    set(
        "HintBar.action",
        format!("-mx-2 -my-1 px-2 py-1 {c} {hint_radius} {step_t} {hint_lit}"),
    );

    let keycap = match (look.frame, look.material) {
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
            "{c} px-2 py-0.5 rounded-control bg-gold-fill text-gold-fill-fg border-regular border-border-strong shadow-key font-rounded font-bold"
        ),
        (FrameKind::Lipped, MaterialKind::Plastic) => format!(
            "{c} px-2 py-0.5 rounded-capsule bg-linear-to-b from-surface-raised to-layer-3 surface-lip text-fg inset-ring-hairline inset-ring-border-strong shadow-key font-rounded font-bold"
        ),
        (FrameKind::Gilt, _) => format!(
            "{c} px-2 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-rim text-key-fg shadow-key inset-ring-hairline inset-ring-gold/55 font-display font-bold"
        ),
        _ => format!(
            "{c} px-1.5 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-rim text-key-fg shadow-key inset-ring-hairline inset-ring-border font-mono font-bold"
        ),
    };
    set("InputGlyph.key", keycap);

    // Screen veils & vignette always use dark theatrical stage/scrim tokens
    // so light themes (`candy`, `cartoon`, `pixel`) never paint milky white fog.
    // Pixel uses a crisp flat/stepped frame treatment with zero banded radial blur.
    if look.is_pixel {
        set(
            "Screen.vignette",
            "bg-transparent inset-ring-thick inset-ring-stage/85".into(),
        );
        // A pixel menu is a window over the picture: no veil darkens the scene behind it.
        set("Screen.veil.side", String::new());
        set("Screen.veil.foot", String::new());
    } else {
        set(
            "Screen.vignette",
            "bg-radial from-transparent via-transparent via-55% to-stage/82".into(),
        );
        set(
            "Screen.veil.side",
            "bg-linear-to-r from-stage/85 via-scrim to-transparent portrait:bg-linear-to-t phone:bg-linear-to-t".into(),
        );
        set(
            "Screen.veil.foot",
            "bg-linear-to-t from-stage/85 via-scrim via-40% to-transparent".into(),
        );
    }
    set("Screen.veil.full", "bg-scrim".into());
    // The held picture behind a pause: out of focus and drained. Pixel art
    // is never blurred; it only loses its colour.
    set(
        "Screen.hold",
        if look.is_pixel {
            "backdrop-saturate-50".into()
        } else {
            "backdrop-blur-regular backdrop-saturate-50".into()
        },
    );
    // The frosted wash behind the screens that browse over the game: a
    // light look's glass is paper, which its stage headings would not read
    // on, so it frosts the picture under the dark scrim instead.
    if look.is_pixel {
        set("Screen.glass", "bg-scrim backdrop-saturate-50".into());
    } else if !look.dark {
        set("Screen.glass", "bg-scrim backdrop-blur-regular".into());
    }
    let prompt_font = if look.heavy_display {
        "font-rounded"
    } else {
        "font-display"
    };
    set(
        "Screen.prompt",
        format!(
            "flex-row items-center gap-x-3 px-6 py-2.5 {plate_surface} {prompt_font} text-lg {label_type}"
        ),
    );
}
