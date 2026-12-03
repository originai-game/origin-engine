//! Form controls: fields, select, number input, switch, checkbox, slider,
//! option cycle, tabs, toggles, toolbar, progress and bar.

use super::look::Look;
use super::recipe::*;

pub(super) fn controls(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        step_t,
        chip_radius,
        label_type,
        plate_surface,
        ..
    } = look;
    let field_box = match (look.frame, look.material) {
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
            "min-h-control-lg px-4 py-2 text-lg placeholder:text-fg-subtle {field_box} disabled:opacity-50"
        ),
    );
    set(
        "Field.area",
        format!(
            "min-h-control-lg px-4 py-2 text-lg placeholder:text-fg-subtle {field_box} disabled:opacity-50"
        ),
    );
    set(
        "Select.trigger",
        format!(
            "flex-row items-center gap-2 min-h-control-lg p-1 {field_box} transition duration-instant hover:inset-ring-rim-strong active:bg-pressed aria-expanded:inset-ring-accent disabled:text-fg-subtle disabled:opacity-50"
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

    let switch_shape = match (look.shape, look.material) {
        (ShapeKind::Cut4 | ShapeKind::Cut | ShapeKind::Pixel, _) => format!("{c} rounded-control"),
        (_, MaterialKind::Wood) => "corner-round rounded-control".into(),
        _ => "rounded-capsule".into(),
    };
    let checked_glow = if look.is_pixel {
        ""
    } else {
        "checked:shadow-glow-sm checked:shadow-accent/35"
    };
    set(
        "Switch.track",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-well surface-wood shadow-sunk border-hairline border-gold/60 {step_t} group-hover/switch:border-gold group-active/switch:scale-press checked:border-gold-hi disabled:opacity-50"
            ),
            (_, MaterialKind::Pixel) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-well surface-bevel border-regular border-border-strong {step_t} group-hover/switch:border-accent checked:border-accent disabled:opacity-50"
            ),
            (FrameKind::Edge, _) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-well surface-brushed shadow-sunk inset-ring-hairline inset-ring-border-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent-hi disabled:opacity-50"
            ),
            (FrameKind::Gilt, _) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-well shadow-sunk inset-ring-hairline inset-ring-gold/55 {step_t} group-hover/switch:inset-ring-gold group-active/switch:scale-press checked:inset-ring-gold-hi checked:shadow-glow-sm checked:shadow-gold/35 disabled:opacity-50"
            ),
            (FrameKind::Line, _) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-well shadow-sunk inset-ring-regular inset-ring-accent/65 {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent checked:shadow-glow-sm checked:shadow-accent/55 disabled:opacity-50"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-layer-3 surface-lip shadow-sunk inset-ring-regular inset-ring-border-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent disabled:opacity-50"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-layer-3 shadow-sunk border-regular border-border-strong {step_t} group-hover/switch:border-accent group-active/switch:scale-press checked:border-border-strong disabled:opacity-50"
            ),
            _ => format!(
                "relative flex-row items-center w-28 h-10 shrink-0 {switch_shape} surface-ticks bg-fill-strong shadow-sunk inset-ring-hairline inset-ring-rim-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent {checked_glow} disabled:opacity-50"
            ),
        },
    );
    let range_t = if look.is_stepped {
        "transition-opacity duration-0"
    } else {
        "transition-opacity duration-200"
    };
    set(
        "Switch.range",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "absolute inset-1 {switch_shape} bg-linear-to-r from-gold/45 to-gold-hi/75 opacity-0 checked:opacity-100 {range_t}"
            ),
            (_, MaterialKind::Pixel) => format!(
                "absolute inset-1 {switch_shape} bg-accent-hi opacity-0 checked:opacity-100 {range_t}"
            ),
            (FrameKind::Gilt, _) => format!(
                "absolute inset-1 {switch_shape} bg-linear-to-r from-gold/60 to-gold-hi opacity-0 checked:opacity-100 {range_t}"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "absolute inset-1 {switch_shape} bg-linear-to-b from-accent-hi to-accent-lo surface-lip surface-rim opacity-0 checked:opacity-100 {range_t}"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "absolute inset-1 {switch_shape} bg-accent-hi surface-lip opacity-0 checked:opacity-100 {range_t}"
            ),
            _ => format!(
                "absolute inset-1 {switch_shape} bg-linear-to-r from-accent-lo to-accent-hi opacity-0 checked:opacity-100 {range_t}"
            ),
        },
    );
    let sm = &look.switch_motion;
    // The lever: a steel plate in the foreground ink while off, the theme's
    // lit fill with its paired ink while on, so the word on it always reads.
    let lever_on = match (look.frame, look.material) {
        (_, MaterialKind::Wood)
        | (FrameKind::Gilt, _)
        | (FrameKind::Lipped, MaterialKind::Flat) => {
            "checked:from-gold-hi checked:to-gold checked:text-gold-fill-fg checked:border-gold-hi"
        }
        (_, MaterialKind::Pixel) => {
            "checked:from-gold-fill checked:to-gold-fill checked:text-gold-fill-fg"
        }
        (FrameKind::Line, _) => {
            "checked:from-accent-hi checked:to-accent-lo checked:text-accent-fill-fg checked:shadow-glow-sm checked:shadow-accent/60"
        }
        _ => {
            "checked:from-accent-hi checked:to-accent-lo checked:text-accent-fill-fg checked:inset-ring-lit"
        }
    };
    let lever_edge = match (look.frame, look.material) {
        (_, MaterialKind::Wood) => "surface-bevel border-hairline border-gold/60",
        (_, MaterialKind::Pixel) | (FrameKind::Lipped, MaterialKind::Flat) => {
            "surface-bevel border-hairline border-border-strong shadow-key"
        }
        (FrameKind::Edge, _) => {
            "surface-brushed surface-rim inset-ring-hairline inset-ring-rim-strong"
        }
        (FrameKind::Lipped, _) => "surface-lip surface-rim inset-ring-hairline inset-ring-lit",
        _ => "surface-bevel inset-ring-hairline inset-ring-border-strong",
    };
    set(
        "Switch.thumb",
        format!(
            "absolute top-1 start-1 flex-row items-center justify-center w-13 h-8 {switch_shape} text-fg bg-linear-to-b from-raised-hover-hi to-raised-lo shadow-raise {lever_edge} {sm} group-active/switch:scale-95 checked:translate-x-13 rtl:checked:-translate-x-13 {lever_on}"
        ),
    );
    set(
        "Checkbox.indicator",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "flex items-center justify-center size-8 shrink-0 {c} rounded-control shadow-sunk bg-well surface-bevel inset-ring-regular inset-ring-gold/55 text-gold-fg {step_t} group-hover/checkbox:inset-ring-gold group-active/checkbox:scale-press checked:bg-gold checked:inset-ring-0 indeterminate:bg-gold indeterminate:inset-ring-0 aria-invalid:inset-ring-danger disabled:opacity-50"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "flex items-center justify-center size-8 shrink-0 {c} rounded-control shadow-sunk bg-fill-strong border-regular border-border-strong text-accent-fg {step_t} group-hover/checkbox:border-accent group-active/checkbox:scale-press checked:bg-accent indeterminate:bg-accent aria-invalid:border-danger disabled:opacity-50"
            ),
            (_, MaterialKind::Pixel) => format!(
                "flex items-center justify-center size-8 shrink-0 {c} rounded-control shadow-sunk bg-fill-strong border-regular border-border-strong text-accent-fg {step_t} group-hover/checkbox:border-accent checked:bg-accent checked:border-accent indeterminate:bg-accent aria-invalid:border-danger disabled:opacity-50"
            ),
            _ => format!(
                "flex items-center justify-center size-8 shrink-0 {c} rounded-control shadow-sunk bg-fill-strong inset-ring-regular inset-ring-rim-strong text-accent-fg {step_t} group-hover/checkbox:inset-ring-accent group-active/checkbox:scale-press checked:bg-accent checked:inset-ring-0 {checked_glow} indeterminate:bg-accent indeterminate:inset-ring-0 aria-invalid:inset-ring-danger disabled:opacity-50"
            ),
        },
    );
    let track_edge = match (look.frame, look.material) {
        (FrameKind::Lipped, MaterialKind::Flat) => "border-regular border-border-strong",
        (_, MaterialKind::Pixel) => "border-regular border-border-strong",
        (FrameKind::Line, _) => "inset-ring-hairline inset-ring-accent/50",
        (_, MaterialKind::Wood) => "inset-ring-hairline inset-ring-gold/45",
        _ => "",
    };
    let fill_glow = if look.frame == FrameKind::Line {
        "shadow-glow-sm shadow-accent/55"
    } else {
        ""
    };
    set(
        "Slider.track",
        format!(
            "relative grow h-4 {c} {chip_radius} bg-well shadow-sunk inset-ring-regular inset-ring-border {track_edge} disabled:opacity-50"
        ),
    );
    set(
        "Slider.range",
        format!(
            "absolute top-0 h-full {c} {chip_radius} bg-linear-to-b from-accent-hi to-accent-lo surface-bevel {fill_glow}"
        ),
    );
    set(
        "Slider.thumb",
        format!(
            "absolute top-1/2 flex items-center justify-center w-5 h-9 -translate-x-1/2 -translate-y-1/2 {c} rounded-control bg-linear-to-b from-raised-hover-hi to-raised-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-lit {} group-hover/slider:scale-105 group-active/slider:scale-110 group-focus-visible/slider:inset-ring-accent disabled:opacity-50",
            if look.is_stepped {
                "transition-transform duration-0"
            } else {
                "transition-transform duration-instant"
            }
        ),
    );
    set(
        "Slider.bubble",
        format!(
            "px-2.5 py-1 {c} rounded-control bg-surface-raised surface-bevel font-display text-lg font-bold tabular-nums text-fg shadow-float inset-ring-regular inset-ring-border-strong"
        ),
    );
    // The option cycle (`‹ High ›`): its arrows are the theme's small press
    // targets (a keycap, a lipped button, a lit chevron), its pips its slider's dots.
    set(
        "OptionCycle.frame",
        format!(
            "gap-2 min-h-control-lg p-1 {field_box} shadow-sunk {step_t} disabled:text-fg-subtle disabled:opacity-50"
        ),
    );
    let arrow_box = format!("flex items-center justify-center size-control shrink-0 {c}");
    set(
        "OptionCycle.arrow",
        match (look.frame, look.material) {
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "{arrow_box} rounded-control bg-surface-raised text-fg border-regular border-border-strong shadow-key {step_t} hover:bg-accent-surface active:translate-y-px active:shadow-none group-focus-visible/cycle:border-accent disabled:opacity-40"
            ),
            (FrameKind::Lipped, _) => format!(
                "{arrow_box} rounded-capsule bg-linear-to-b from-surface-raised to-layer-3 surface-lip text-fg inset-ring-hairline inset-ring-border-strong shadow-key {step_t} hover:brightness-110 active:scale-press group-focus-visible/cycle:inset-ring-accent disabled:opacity-40"
            ),
            (_, MaterialKind::Pixel) => format!(
                "{arrow_box} rounded-control bg-key-lo text-key-fg border-regular border-border-strong shadow-key {step_t} hover:bg-accent-surface active:translate-y-px active:shadow-none group-focus-visible/cycle:border-accent disabled:opacity-40"
            ),
            (_, MaterialKind::Wood) => format!(
                "{arrow_box} rounded-control text-gold {step_t} hover:text-gold-hi hover:bg-gold/12 active:bg-gold/20 active:scale-press group-focus-visible/cycle:text-gold-hi disabled:text-fg-subtle disabled:opacity-40"
            ),
            (FrameKind::Line, _) => format!(
                "{arrow_box} rounded-control text-accent-ink {step_t} hover:bg-accent/15 hover:shadow-glow-sm hover:shadow-accent/40 active:bg-accent/25 active:scale-press disabled:text-fg-subtle disabled:opacity-40"
            ),
            (FrameKind::Edge, _) => format!(
                "{arrow_box} rounded-control text-fg-muted {step_t} hover:text-accent-ink hover:bg-accent-hi/12 active:bg-accent-hi/20 active:scale-press group-focus-visible/cycle:text-accent-ink disabled:text-fg-subtle disabled:opacity-40"
            ),
            (FrameKind::Gilt, _) => format!(
                "{arrow_box} rounded-control text-gold {step_t} hover:text-gold-hi hover:bg-gold/15 active:bg-gold/25 active:scale-press group-focus-visible/cycle:text-gold-hi disabled:text-fg-subtle disabled:opacity-40"
            ),
            _ => format!(
                "{arrow_box} rounded-control text-fg-muted {step_t} hover:text-fg hover:bg-hover active:bg-pressed active:scale-press group-focus-visible/cycle:text-accent-ink disabled:text-fg-subtle disabled:opacity-40"
            ),
        },
    );
    set(
        "OptionCycle.value",
        format!("text-2xl {label_type} font-bold text-center leading-tight"),
    );
    let pip_shape = if look.is_pixel {
        "corner-pixel rounded-control"
    } else {
        "rounded-capsule"
    };
    set(
        "OptionCycle.pip",
        format!("h-1.5 w-5 {pip_shape} bg-fg-subtle/35 {step_t}"),
    );
    set(
        "OptionCycle.pip.on",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) | (FrameKind::Gilt, _) => "bg-gold".into(),
            (FrameKind::Edge, _) => "bg-accent-hi".into(),
            _ if look.has_glow => "bg-accent shadow-glow-sm shadow-accent".into(),
            _ => "bg-accent".into(),
        },
    );
    // The tab bar: a plate the tabs stand on, a lit plate behind the selected
    // one (gold on wood and gilt, the accent elsewhere), big display words.
    let (tab_lit, tab_ink) = match (look.frame, look.material) {
        (_, MaterialKind::Wood) | (FrameKind::Gilt, _) => (
            format!(
                "inset-0 {c} rounded-control bg-linear-to-b from-gold-hi to-gold surface-bevel shadow-glow-sm shadow-gold/40 inset-ring-regular inset-ring-gold-hi"
            ),
            "selected:text-gold-fill-fg",
        ),
        (FrameKind::Edge, _) => (
            format!(
                "inset-0 {c} rounded-control bg-linear-to-b from-accent-hi to-accent-lo surface-brushed shadow-glow-sm shadow-accent-hi/45"
            ),
            "selected:text-accent-fill-fg",
        ),
        _ => (
            format!(
                "inset-0 {c} rounded-control bg-linear-to-b from-accent-hi to-accent-lo surface-bevel inset-ring-regular inset-ring-lit {}",
                if look.has_glow {
                    "shadow-glow-sm shadow-accent/45"
                } else {
                    ""
                }
            ),
            "selected:text-accent-fill-fg",
        ),
    };
    set(
        "Tab.list",
        format!("flex-row items-stretch gap-1 p-1 {plate_surface} rounded-field"),
    );
    set(
        "Tab.item",
        format!(
            "flex-row items-center justify-center gap-2 min-h-control-lg px-5 shrink-0 whitespace-nowrap {c} rounded-control text-lg {label_type} uppercase tracking-md text-fg-muted {step_t} hover:text-fg hover:bg-hover active:bg-pressed {tab_ink} selected:hover:bg-transparent disabled:text-fg-subtle"
        ),
    );
    set(
        "Tab.item.pills",
        format!(
            "min-h-control px-4 text-base {c} {chip_radius} bg-layer-3 inset-ring-regular inset-ring-border hover:inset-ring-accent selected:bg-accent selected:text-accent-fg selected:shadow-raise"
        ),
    );
    set("Tab.mark", tab_lit);
    set(
        "Toggle.item",
        format!(
            "flex-row items-center justify-center gap-2 min-h-control min-w-control px-5 {c} rounded-control text-base {label_type} uppercase tracking-md text-fg-muted bg-linear-to-b from-raised-hi to-raised-lo surface-bevel shadow-raise inset-ring-regular inset-ring-border {step_t} hover:text-fg hover:inset-ring-border-strong active:translate-y-px active:shadow-held aria-pressed:from-accent-hi aria-pressed:to-accent-lo aria-pressed:text-accent-fill-fg aria-pressed:inset-ring-lit checked:from-accent-hi checked:to-accent-lo checked:text-accent-fill-fg checked:inset-ring-lit disabled:text-fg-subtle disabled:opacity-60"
        ),
    );
    set(
        "ToggleGroup.frame",
        format!(
            "flex-row items-stretch gap-1 p-1 {c} rounded-field bg-well shadow-sunk inset-ring-regular inset-ring-border"
        ),
    );
    set(
        "Toolbar.frame",
        format!("flex-row items-center gap-1.5 p-1.5 {plate_surface} rounded-field"),
    );
    set(
        "Progress.track",
        format!("w-full h-2 overflow-hidden {c} {chip_radius} bg-track shadow-sunk {track_edge}"),
    );
    set(
        "Progress.fill",
        format!(
            "{c} {chip_radius} bg-linear-to-r from-accent-lo to-accent-hi surface-rim {fill_glow}"
        ),
    );
    set(
        "Bar.frame",
        match (look.frame, look.material) {
            // Straight comic / toy / wood / pixel bars (NO cyberpunk -skew-x-12!).
            (FrameKind::Lipped, MaterialKind::Flat) => {
                format!(
                    "h-meter overflow-hidden {c} {chip_radius} bg-stage/82 shadow-plate border-regular border-border-strong"
                )
            }
            (FrameKind::Lipped, MaterialKind::Plastic) => {
                format!(
                    "h-meter overflow-hidden {c} {chip_radius} bg-stage/78 shadow-sunk inset-ring-regular inset-ring-border-strong"
                )
            }
            (_, MaterialKind::Wood) => {
                format!(
                    "h-meter overflow-hidden {c} rounded-control bg-well surface-bevel shadow-sunk border-hairline border-gold/60"
                )
            }
            (_, MaterialKind::Pixel) => {
                format!(
                    "h-meter overflow-hidden {c} {chip_radius} bg-stage/85 shadow-plate border-regular border-border-strong"
                )
            }
            // Slanted kinetic bars reserved for tactical / anime / neon / default.
            (FrameKind::Edge, _) => {
                "h-meter overflow-hidden -skew-x-12 bg-linear-to-b from-shade-deep to-transparent to-60% bg-track surface-ticks shadow-plate ring ring-border-strong/75".into()
            }
            (FrameKind::Gilt, _) => {
                "h-meter overflow-hidden -skew-x-12 bg-linear-to-b from-shade-deep to-transparent to-60% bg-track shadow-plate ring ring-gold/55".into()
            }
            (FrameKind::Line, _) => {
                "h-meter overflow-hidden -skew-x-12 bg-linear-to-b from-shade-deep to-transparent to-60% bg-track shadow-plate ring ring-accent/70 shadow-glow-sm shadow-accent/25".into()
            }
            (FrameKind::Lipped, _) => {
                format!(
                    "h-meter overflow-hidden {c} {chip_radius} bg-stage/80 shadow-plate ring ring-border"
                )
            }
            _ => "h-meter overflow-hidden -skew-x-12 bg-linear-to-b from-shade-deep to-transparent to-60% bg-track shadow-plate ring ring-border/70".into(),
        },
    );
    if look.is_pixel {
        set(
            "Bar.value",
            "text-2xs font-display font-bold leading-none tabular-nums text-stage-fg text-stroke-2 text-stroke-stage px-1".into(),
        );
    } else if !look.dark {
        // Crisp light text with dark shadow over dark bar wells & vivid fills,
        // using crisp rounded sans so numerals never collapse on cartoon/candy.
        set(
            "Bar.value",
            "font-rounded text-caption font-bold leading-none tabular-nums text-stage-fg text-shadow-lift text-shadow-stage px-1.5".into(),
        );
    }
}
