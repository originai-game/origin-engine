//! Form controls: fields, select, number input, switch, checkbox, radio,
//! collapsible, slider, tabs, toggles, toolbar, progress, meter and bar.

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
                "relative h-6 w-11 shrink-0 {switch_shape} bg-well surface-wood shadow-sunk border-hairline border-gold/60 {step_t} group-hover/switch:border-gold group-active/switch:scale-press checked:border-gold-hi disabled:opacity-50"
            ),
            (_, MaterialKind::Pixel) => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-well surface-bevel border-regular border-border-strong {step_t} group-hover/switch:border-accent checked:border-accent disabled:opacity-50"
            ),
            (FrameKind::Edge, _) => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-well surface-brushed shadow-sunk inset-ring-hairline inset-ring-border-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent-hi disabled:opacity-50"
            ),
            (FrameKind::Gilt, _) => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-well shadow-sunk inset-ring-hairline inset-ring-gold/55 {step_t} group-hover/switch:inset-ring-gold group-active/switch:scale-press checked:inset-ring-gold-hi checked:shadow-glow-sm checked:shadow-gold/35 disabled:opacity-50"
            ),
            (FrameKind::Line, _) => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-well shadow-sunk inset-ring-regular inset-ring-accent/65 {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent checked:shadow-glow-sm checked:shadow-accent/55 disabled:opacity-50"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-layer-3 surface-lip shadow-sunk inset-ring-regular inset-ring-border-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent disabled:opacity-50"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-layer-3 shadow-sunk border-regular border-border-strong {step_t} group-hover/switch:border-accent group-active/switch:scale-press checked:border-border-strong disabled:opacity-50"
            ),
            _ => format!(
                "relative h-6 w-11 shrink-0 {switch_shape} bg-fill-strong shadow-sunk inset-ring-hairline inset-ring-rim-strong {step_t} group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent {checked_glow} disabled:opacity-50"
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
                "absolute inset-0.5 {switch_shape} bg-linear-to-r from-gold/45 to-gold-hi/75 opacity-0 checked:opacity-100 {range_t}"
            ),
            (_, MaterialKind::Pixel) => format!(
                "absolute inset-0.5 {switch_shape} bg-accent-hi opacity-0 checked:opacity-100 {range_t}"
            ),
            (FrameKind::Gilt, _) => format!(
                "absolute inset-0.5 {switch_shape} bg-linear-to-r from-gold/60 to-gold-hi opacity-0 checked:opacity-100 {range_t}"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "absolute inset-0.5 {switch_shape} bg-linear-to-b from-accent-hi to-accent-lo surface-lip surface-rim opacity-0 checked:opacity-100 {range_t}"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "absolute inset-0.5 {switch_shape} bg-accent-hi surface-lip opacity-0 checked:opacity-100 {range_t}"
            ),
            _ => format!(
                "absolute inset-0.5 {switch_shape} bg-linear-to-r from-accent-lo to-accent-hi opacity-0 checked:opacity-100 {range_t}"
            ),
        },
    );
    let sm = &look.switch_motion;
    set(
        "Switch.thumb",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-linear-to-b from-gold-hi via-gold to-bronze surface-bevel shadow-raise border-hairline border-gold-hi/75 {sm} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            (_, MaterialKind::Pixel) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-surface-raised surface-bevel border-hairline border-border-strong shadow-key {sm} checked:bg-gold-fill checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            (FrameKind::Edge, _) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-linear-to-b from-raised-hover-hi to-raised-lo surface-brushed surface-rim shadow-raise inset-ring-hairline inset-ring-rim-strong {sm} group-active/switch:scale-95 checked:from-fg checked:to-fg-muted checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            (FrameKind::Gilt, _) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-linear-to-b from-fg to-gold-hi surface-rim shadow-raise inset-ring-hairline inset-ring-lit {sm} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            (FrameKind::Line, _) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-knob shadow-glow-sm shadow-accent/60 inset-ring-hairline inset-ring-lit {sm} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim shadow-raise inset-ring-hairline inset-ring-lit {sm} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-gold-fill surface-lip border-hairline border-border-strong shadow-key {sm} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
            _ => format!(
                "absolute top-0.5 start-0.5 size-5 {switch_shape} bg-knob shadow-raise inset-ring-hairline inset-ring-lit {sm} group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5"
            ),
        },
    );
    set(
        "Checkbox.indicator",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "flex items-center justify-center size-5 shrink-0 {c} rounded-control bg-well surface-bevel inset-ring-regular inset-ring-gold/55 text-gold-fg {step_t} group-hover/checkbox:inset-ring-gold group-active/checkbox:scale-press checked:bg-gold checked:inset-ring-0 indeterminate:bg-gold indeterminate:inset-ring-0 aria-invalid:inset-ring-danger disabled:opacity-50"
            ),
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
        match (look.frame, look.material) {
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
            if look.is_pixel {
                "corner-pixel rounded-control"
            } else {
                "rounded-capsule"
            },
            if look.is_stepped {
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
            if look.is_stepped {
                "transition-transform duration-0"
            } else {
                "transition-transform duration-200 ease-out"
            }
        ),
    );
    set(
        "Collapsible.panel",
        if look.is_stepped {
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
            "px-2 py-0.5 {c} rounded-control bg-surface-raised text-xs font-bold tabular-nums text-fg shadow-float inset-ring-hairline inset-ring-border"
        ),
    );
    // The option cycle (`‹ High ›`): its arrows are the theme's small press
    // targets (a keycap, a lipped button, a lit chevron), its pips its slider's dots.
    set(
        "OptionCycle.frame",
        format!(
            "gap-1 min-h-control px-0.5 {c} rounded-control text-fg {step_t} hover:bg-hover disabled:text-fg-subtle disabled:opacity-50"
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
        format!("text-base {label_type} text-center leading-tight"),
    );
    let pip_shape = if look.is_pixel {
        "corner-pixel rounded-control"
    } else {
        "rounded-capsule"
    };
    set(
        "OptionCycle.pip",
        format!("size-dot {pip_shape} bg-fg-subtle/45 {step_t}"),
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
    set(
        "Tab.item",
        format!(
            "flex-row items-center justify-center gap-2 min-h-control px-3 shrink-0 whitespace-nowrap text-sm {label_type} text-fg-muted {step_t} hover:text-fg active:bg-pressed selected:text-fg disabled:text-fg-subtle"
        ),
    );
    set(
        "Tab.list.pills",
        match (look.frame, look.material) {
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
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => {
                format!(
                    "inset-x-2 bottom-0 h-0.75 {chip_radius} bg-linear-to-r from-gold via-gold-hi to-gold"
                )
            }
            (FrameKind::Gilt, _) => {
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
                if look.has_glow {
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
        "Meter.track",
        format!("w-full h-2.5 overflow-hidden {c} {chip_radius} bg-track shadow-sunk {track_edge}"),
    );
    set(
        "Meter.fill",
        format!("{c} {chip_radius} bg-accent surface-rim {fill_glow}"),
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
