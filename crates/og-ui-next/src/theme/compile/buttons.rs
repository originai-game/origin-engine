//! Buttons: the neutral, primary, danger and warning plates, outline and
//! ghost plates, icon buttons and the hero button.

use super::look::Look;
use super::recipe::*;

pub(super) fn buttons(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        step_t,
        btn_radius,
        label_type,
        ..
    } = look;
    let (btn_base, btn_primary, btn_danger, btn_warning) = match (look.frame, look.material) {
        (FrameKind::Edge, _) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-brushed surface-rim shadow-raise inset-ring-hairline inset-ring-border-strong {step_t} hover:from-raised-hover-hi hover:to-raised-hover-lo hover:inset-ring-accent hover:text-accent-ink active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-accent selected:bg-none selected:bg-accent-surface selected:inset-ring-regular selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-accent-hi/50 active:brightness-95 active:translate-y-0 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/45 active:brightness-95 active:translate-y-0 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 active:brightness-95"
            ),
        ),
        (FrameKind::Line, _) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-plate-hi to-plate-lo surface-rim shadow-plate inset-ring-regular inset-ring-accent/75 {step_t} hover:inset-ring-accent hover:text-accent-ink hover:shadow-glow-sm active:bg-accent-surface aria-pressed:bg-accent-surface aria-pressed:inset-ring-accent selected:bg-accent-surface selected:inset-ring-accent disabled:text-fg-subtle disabled:opacity-50 aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-glow-sm shadow-accent/50 inset-ring-regular inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow active:brightness-95 active:translate-y-0"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-glow-sm shadow-danger/50 inset-ring-regular inset-ring-lit hover:brightness-110 hover:-translate-y-px active:brightness-95 active:translate-y-0"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim inset-ring-regular inset-ring-lit hover:brightness-110 active:brightness-95"
            ),
        ),
        (FrameKind::Lipped, MaterialKind::Plastic) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-surface-raised to-layer-3 surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-border-strong {step_t} hover:brightness-105 hover:scale-105 hover:shadow-raise-hover active:scale-press active:shadow-held aria-pressed:bg-accent-surface aria-pressed:inset-ring-accent selected:bg-accent-surface selected:inset-ring-accent disabled:text-fg-subtle disabled:opacity-50 aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:scale-105 active:scale-press"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:scale-105 active:scale-press"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-lip surface-rim shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:scale-105 active:scale-press"
            ),
        ),
        (FrameKind::Lipped, _) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise {step_t} hover:brightness-105 hover:scale-105 active:translate-y-0.5 active:shadow-none aria-pressed:bg-accent-surface selected:bg-accent-surface disabled:text-fg-subtle disabled:opacity-50 aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise hover:brightness-110 hover:scale-105 active:translate-y-0.5 active:shadow-none"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise hover:brightness-110 hover:scale-105 active:translate-y-0.5 active:shadow-none"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit shadow-raise hover:brightness-110 hover:scale-105 active:translate-y-0.5 active:shadow-none"
            ),
        ),
        (_, MaterialKind::Wood) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-wood surface-bevel border-hairline border-gold/60 shadow-raise {step_t} hover:border-gold hover:brightness-110 active:bg-raised-pressed active:shadow-held aria-pressed:bg-accent-surface aria-pressed:border-gold selected:bg-accent-surface selected:border-gold disabled:text-fg-subtle disabled:opacity-50 aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-bevel surface-rim border-hairline border-gold shadow-raise hover:brightness-110 hover:shadow-glow-sm hover:shadow-gold/35 active:brightness-95 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-bevel surface-rim border-hairline border-danger-border shadow-raise hover:brightness-110 active:brightness-95"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-bevel surface-rim border-hairline border-gold shadow-raise hover:brightness-110 active:brightness-95"
            ),
        ),
        (_, MaterialKind::Pixel) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-raised-lo surface-bevel border-regular border-border-strong shadow-raise {step_t} hover:bg-raised-hover-lo hover:brightness-105 active:bg-raised-pressed active:translate-y-0.5 active:shadow-none aria-pressed:bg-accent-surface aria-pressed:border-accent selected:bg-accent-surface selected:border-accent disabled:text-fg-subtle disabled:opacity-50 aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-accent-hi surface-bevel border-regular border-border-strong shadow-raise hover:brightness-110 active:translate-y-0.5 active:shadow-none"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-danger-hi surface-bevel border-regular border-border-strong shadow-raise hover:brightness-110 active:translate-y-0.5 active:shadow-none"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-warn-hi surface-bevel border-regular border-border-strong shadow-raise hover:brightness-110 active:translate-y-0.5 active:shadow-none"
            ),
        ),
        (FrameKind::Gilt, _) => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-rim shadow-raise inset-ring-hairline inset-ring-gold/35 {step_t} hover:from-raised-hover-hi hover:to-raised-hover-lo hover:inset-ring-gold hover:shadow-glow-sm hover:shadow-gold/30 active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-gold-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-gold selected:bg-none selected:bg-gold-surface selected:inset-ring-regular selected:inset-ring-gold disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-gold-hi/60 hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-gold/55 active:brightness-95 active:translate-y-0 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/45 active:brightness-95 active:translate-y-0 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 active:brightness-95"
            ),
        ),
        _ => (
            format!(
                "{c} {btn_radius} {label_type} text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-rim shadow-raise inset-ring-hairline inset-ring-border-strong {step_t} hover:from-raised-hover-hi hover:to-raised-hover-lo hover:shadow-raise-hover hover:inset-ring-well-rim active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-accent selected:bg-none selected:bg-accent-surface selected:inset-ring-regular selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none aria-busy:cursor-wait"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-accent/40 active:brightness-95 active:translate-y-0 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/40 active:brightness-95 active:translate-y-0 active:shadow-held"
            ),
            format!(
                "{c} {btn_radius} {label_type} text-warn-fill-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 active:brightness-95"
            ),
        ),
    };
    set("Button.plate", btn_base);
    // A filled button stays filled when selected or pressed: the neutral
    // base gives those states its own ground, the fill brings its back.
    set("Button.plate.primary", held(&btn_primary));
    set("Button.plate.danger", held(&btn_danger));
    set("Button.plate.warning", held(&btn_warning));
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
            "min-h-16 min-w-5xl max-w-full px-8 py-3 gap-x-4 overflow-hidden {c} rounded-card {label_type} bg-linear-to-b from-accent-hi to-accent-lo surface-bevel surface-lip text-accent-fill-fg shadow-raise inset-ring-regular inset-ring-lit transition duration-fast hover:brightness-110 active:translate-y-0.5 active:brightness-95 disabled:opacity-dim"
        ),
    );
}

/// `fill` (a filled button's classes) with its ground kept when selected or
/// pressed: its gradient, or its flat `bg-*` fill.
fn held(fill: &str) -> String {
    let ground = if fill
        .split_ascii_whitespace()
        .any(|c| c.starts_with("bg-linear-"))
    {
        "bg-linear-to-b".to_owned()
    } else {
        match fill
            .split_ascii_whitespace()
            .find(|c| c.starts_with("bg-") && !c.contains(':'))
        {
            Some(bg) => bg.to_owned(),
            None => return fill.to_owned(),
        }
    };
    format!("{fill} selected:{ground} aria-pressed:{ground}")
}
