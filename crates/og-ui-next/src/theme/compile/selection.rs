//! The `selection` dimension: the menu list's indicator, labels and
//! entries, and the selected row.

use super::look::Look;
use super::recipe::*;

pub(super) fn selection(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        btn_radius,
        panel_surface,
        step_t,
        ..
    } = look;
    match look.selection {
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
                "MenuList.cursor",
                "relative shrink-0 w-1.5 h-4 -skew-x-12 bg-linear-to-b from-fg via-gold-hi to-gold shadow-glow-sm shadow-gold/80".into(),
            );
            set(
                "MenuList.cursor.danger",
                "from-fg via-danger to-danger-lo shadow-danger/80".into(),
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
                    "{c} rounded-control bg-linear-to-r from-gold/14 to-gold/4 text-fg border-s-4 border-gold shadow-glow-sm shadow-gold/30"
                ),
            );
            set(
                "Settings.row",
                format!("{c} rounded-control text-fg-muted data-current:text-fg {step_t}"),
            );
            set("Settings.label", "text-start font-display italic font-bold text-lg leading-tight tracking-wide text-shadow-lift text-shadow-bg".into());
        }
        SelectionKind::Sticker => {
            set(
                "MenuList.frame",
                format!("flex-col gap-2 p-3 {panel_surface}"),
            );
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
            set(
                "MenuList.cursor",
                if look.material == MaterialKind::Flat {
                    "relative shrink-0 size-3 rounded-capsule bg-accent-hi border-regular border-border-strong shadow-key".into()
                } else {
                    "relative shrink-0 size-3 rounded-capsule bg-accent-hi inset-ring-hairline inset-ring-lit shadow-raise".into()
                },
            );
            set("MenuList.cursor.danger", "bg-danger-hi".into());
            set("MenuList.chevron", "hidden".into());
            set(
                "MenuList.label",
                if look.heavy_display {
                    "text-start font-rounded font-bold text-menu @sm/menu:text-menu-wide leading-tight"
                } else {
                    "text-start font-display font-bold text-menu @sm/menu:text-menu-wide leading-tight"
                }
                .into(),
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
            set(
                "Settings.row",
                format!("{c} {btn_radius} text-fg-muted data-current:text-fg {step_t}"),
            );
            set(
                "Settings.label",
                if look.heavy_display {
                    "text-start font-rounded font-bold text-lg leading-tight"
                } else {
                    "text-start font-display font-bold text-lg leading-tight"
                }
                .into(),
            );
        }
        SelectionKind::Cursor => {
            set(
                "MenuList.frame",
                format!("flex-col gap-1 p-3 {panel_surface}"),
            );
            if look.is_pixel {
                // Pure stepped pixel indicator & pointing arrow (zero smooth gradient or blur).
                set(
                    "MenuList.indicator",
                    format!(
                        "absolute inset-0 {c} rounded-control bg-accent-surface border-s-4 border-accent pointer-events-none"
                    ),
                );
                set(
                    "MenuList.indicator.danger",
                    "bg-danger-surface border-danger".into(),
                );
                set(
                    "MenuList.cursor",
                    "relative shrink-0 size-2.5 rotate-45 border-r-thick border-t-thick border-accent pixelated".into(),
                );
                set("MenuList.cursor.danger", "border-danger".into());
            } else {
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
                set(
                    "MenuList.cursor",
                    "relative shrink-0 size-2.5 rotate-45 bg-linear-to-br from-gold-hi to-gold ring-hairline ring-gold-hi/80 shadow-glow-sm shadow-gold/70".into(),
                );
                set(
                    "MenuList.cursor.danger",
                    "from-danger to-danger-lo ring-danger shadow-danger/70".into(),
                );
            }
            set(
                "MenuList.label",
                if look.heavy_display {
                    "text-start font-rounded font-bold text-menu @sm/menu:text-menu-wide leading-tight"
                } else {
                    "text-start font-display font-bold text-menu @sm/menu:text-menu-wide leading-tight"
                }
                .into(),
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
                if look.is_pixel {
                    format!(
                        "{c} rounded-control bg-accent-surface text-fg border-regular border-accent"
                    )
                } else {
                    format!(
                        "{c} rounded-control bg-gold-surface text-fg inset-ring-regular inset-ring-gold"
                    )
                },
            );
            set(
                "Settings.row",
                format!("{c} rounded-control text-fg-muted data-current:text-fg {step_t}"),
            );
            set(
                "Settings.label",
                if look.heavy_display {
                    "text-start font-rounded font-bold text-lg leading-tight"
                } else {
                    "text-start font-display font-bold text-lg leading-tight"
                }
                .into(),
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
            set(
                "MenuList.cursor",
                "relative shrink-0 size-2 rotate-45 bg-accent shadow-glow-sm shadow-accent".into(),
            );
            set("MenuList.cursor.danger", "bg-danger shadow-danger".into());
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
            set(
                "Settings.row",
                format!("{c} rounded-control text-fg-muted data-current:text-accent-ink {step_t}"),
            );
            set("Settings.label", "text-start font-display font-bold uppercase tracking-label text-base leading-tight".into());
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
            set(
                "MenuList.cursor",
                "relative shrink-0 size-2.5 rotate-45 border-r-regular border-t-regular border-accent-hi".into(),
            );
            set("MenuList.cursor.danger", "border-danger".into());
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
            set(
                "Settings.row",
                format!(
                    "{c} rounded-control text-fg-muted hover:text-fg data-current:text-fg {step_t}"
                ),
            );
            set("Settings.label", "text-start font-display font-bold uppercase tracking-label text-base leading-tight".into());
        }
        SelectionKind::Default => {}
    }
}
