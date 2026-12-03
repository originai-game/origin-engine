//! Hero gameplay, HUD, rarity, minimap, results and meta-progression slots:
//! `Bar.tone.*`, `Boss.*`/`BossBar.*`, `Ability.*`/`HudSlot.*`, `Tile.rarity.*`,
//! `Card.rarity.*`, `Map.*`, `Results.*`, `Badge.frame.*`, `Shop.*`,
//! `PassTrack.*`, `DailyRewards.*`, `Reveal.*` and `RpgParty.*`.

use super::look::Look;
use super::recipe::*;

pub(super) fn gameplay(look: &Look, set: &mut impl FnMut(&str, String)) {
    bars_and_boss(look, set);
    abilities(look, set);
    rarities(look, set);
    minimap(look, set);
    results_and_badges(look, set);
    meta_and_rpg(look, set);
}

fn bars_and_boss(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look { c, chip_radius, .. } = look;

    // Bar tones: pure flat fills on pixel (zero smooth gradient or Gaussian glow),
    // juicy gloss on candy/cartoon, commanding crimson Boss HP everywhere.
    if look.is_pixel {
        set("Bar.tone", "bg-health".into());
        set("Bar.tone.mana", "bg-mana".into());
        set("Bar.tone.stamina", "bg-gold-fill".into());
        set("Bar.tone.shield", "bg-ally".into());
        set("Bar.tone.xp", "bg-xp".into());
        set("Bar.tone.boss", "bg-boss-hi".into());
        set("Bar.tone.low", "bg-critical".into());
        set("Bar.ghost", "bg-gold-fill".into());
        set("Bar.tick", "w-0.75 bg-stage".into());
    } else {
        let bar_fx = match (look.frame, look.material) {
            (FrameKind::Lipped, _) => "surface-lip surface-rim",
            (_, MaterialKind::Wood) => "surface-rim",
            _ => "",
        };
        set(
            "Bar.tone.boss",
            format!(
                "bg-linear-to-r from-boss-hi to-boss-lo {bar_fx} shadow-glow-sm shadow-critical"
            ),
        );
        set(
            "Bar.tone.stamina",
            format!("bg-gold-fill {bar_fx} shadow-gold"),
        );
        set("Bar.ghost", "bg-gold-fill".into());
        if look.frame == FrameKind::Lipped {
            set(
                "Bar.tone",
                "bg-linear-to-b from-sheen to-transparent to-45% bg-health surface-lip surface-rim"
                    .into(),
            );
            set("Bar.tone.mana", "bg-mana surface-lip surface-rim".into());
            set("Bar.tone.shield", "bg-ally surface-lip surface-rim".into());
            set("Bar.tone.xp", "bg-xp surface-lip surface-rim".into());
        }
    }

    // Boss readout: distinct per-theme emblem, typography and phase markers.
    set(
        "BossBar.name",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => {
                "font-display text-3xl leading-tight font-bold tracking-wide uppercase text-gold-hi text-shadow-soft text-shadow-stage".into()
            }
            (_, MaterialKind::Pixel) => {
                "font-display text-2xl leading-tight font-bold uppercase text-stage-fg text-stroke-2 text-stroke-stage".into()
            }
            (FrameKind::Edge, _) => {
                "font-display text-3xl leading-tight font-bold tracking-label uppercase text-fg text-shadow-tag".into()
            }
            (FrameKind::Gilt, _) => {
                "font-display italic text-3xl leading-tight font-bold tracking-wide uppercase text-fg text-shadow-soft text-shadow-stage".into()
            }
            (FrameKind::Line, _) => {
                "font-display text-3xl leading-tight font-black tracking-label uppercase text-accent-ink text-shadow-glow".into()
            }
            (FrameKind::Lipped, _) if !look.dark => {
                "font-display text-3xl leading-tight font-bold uppercase text-stage-fg text-stroke-2 text-stroke-stage text-shadow-lift".into()
            }
            _ => "font-display text-3xl leading-tight font-bold tracking-label uppercase text-fg text-shadow-tag".into(),
        },
    );
    set(
        "BossBar.epithet",
        if look.is_pixel {
            "text-xs font-display font-bold uppercase text-stage-muted text-stroke-2 text-stroke-stage".into()
        } else if !look.dark {
            "text-xs font-rounded font-bold tracking-label uppercase text-stage-muted text-shadow-lift text-shadow-stage".into()
        } else {
            "text-xs font-semibold tracking-label uppercase text-fg-muted".into()
        },
    );
    set(
        "BossBar.mark",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) | (FrameKind::Gilt, _) => {
                "rotate-45 bg-gold-fill shadow-glow-sm shadow-gold".into()
            }
            (_, MaterialKind::Pixel) => {
                "corner-pixel pixelated bg-boss-hi border-hairline border-border-strong".into()
            }
            (FrameKind::Edge, _) => "bg-accent-hi".into(),
            (FrameKind::Line, _) => "rotate-45 bg-accent shadow-glow-sm shadow-accent".into(),
            _ => "rotate-45 bg-boss-hi".into(),
        },
    );
    set(
        "Boss.phase",
        if look.is_pixel {
            "bg-stage border-hairline border-gold-fill".into()
        } else {
            "bg-stage ring-regular ring-gold-fill".into()
        },
    );
    set(
        "Boss.figure",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "text-base leading-none font-display font-bold tabular-nums text-gold-hi bg-surface border-hairline border-gold/65 px-2 py-0.5 {c} rounded-control phone:text-caption"
            ),
            (_, MaterialKind::Pixel) => format!(
                "text-sm leading-none font-display font-bold tabular-nums text-fg bg-surface border-regular border-border-strong px-1.5 py-0.5 {c} rounded-control phone:text-caption"
            ),
            (FrameKind::Edge, _) => format!(
                "text-base leading-none font-mono font-bold tabular-nums text-fg bg-well inset-ring-hairline inset-ring-border-strong px-2 py-0.5 {c} rounded-control phone:text-caption"
            ),
            (FrameKind::Gilt, _) => format!(
                "text-base leading-none font-display font-bold tabular-nums text-gold-hi bg-plate-hi inset-ring-hairline inset-ring-gold/55 px-2 py-0.5 {c} rounded-control phone:text-caption"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "text-base leading-none font-rounded font-bold tabular-nums text-fg bg-surface-raised border-regular border-border-strong px-2 py-0.5 {c} {chip_radius} phone:text-caption"
            ),
            (FrameKind::Lipped, _) => format!(
                "text-base leading-none font-rounded font-bold tabular-nums text-fg bg-surface-raised inset-ring-regular inset-ring-border-strong px-2 py-0.5 {c} {chip_radius} phone:text-caption"
            ),
            _ => format!(
                "text-base leading-none font-bold tabular-nums text-fg bg-raised-pressed px-1.5 py-0.5 {c} {chip_radius} phone:text-caption"
            ),
        },
    );
    set(
        "Boss.status",
        if look.is_pixel {
            format!(
                "text-2xs font-display font-bold uppercase text-boss-fill-fg bg-boss-hi border-hairline border-border-strong px-1.5 py-0.5 {c} rounded-control"
            )
        } else {
            format!(
                "text-xs font-semibold tracking-label uppercase text-fg bg-raised-pressed inset-ring-hairline inset-ring-border px-1.5 py-0.5 {c} {chip_radius}"
            )
        },
    );
    set(
        "BossBar.icon-frame",
        match (look.frame, look.material) {
            (_, MaterialKind::Pixel) => {
                format!("{c} rounded-control bg-surface border-regular border-border-strong")
            }
            (_, MaterialKind::Wood) => {
                format!("{c} rounded-control bg-surface border-hairline border-gold/65")
            }
            (FrameKind::Edge, _) => {
                format!("{c} rounded-control bg-well inset-ring-hairline inset-ring-danger-border")
            }
            (FrameKind::Line, _) => {
                format!("{c} rounded-control bg-well inset-ring-hairline inset-ring-accent/70")
            }
            (FrameKind::Lipped, MaterialKind::Flat) => {
                format!("{c} rounded-control bg-surface-raised border-regular border-border-strong")
            }
            _ => format!("{c} rounded-control inset-ring-hairline inset-ring-danger-border"),
        },
    );
}

fn abilities(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look {
        c,
        chip_radius,
        step_t,
        ..
    } = look;

    set(
        "Ability.frame",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "{c} rounded-card bg-linear-to-b from-gold-hi via-gold to-gold/60 surface-bevel {step_t}"
            ),
            (_, MaterialKind::Pixel) => format!(
                "{c} rounded-card bg-surface border-regular border-border-strong shadow-plate {step_t}"
            ),
            (FrameKind::Edge, _) => format!(
                "{c} rounded-card bg-linear-to-b from-rim-strong via-rim to-rim-soft surface-brushed surface-brackets {step_t}"
            ),
            (FrameKind::Gilt, _) => format!(
                "{c} rounded-card bg-linear-to-b from-gold-hi via-gold/75 to-gold/30 {step_t}"
            ),
            (FrameKind::Line, _) => format!(
                "{c} rounded-card bg-well inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/40 {step_t}"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "{c} rounded-card bg-linear-to-b from-surface-raised to-layer-3 surface-lip surface-rim inset-ring-regular inset-ring-border-strong {step_t}"
            ),
            (FrameKind::Lipped, _) => format!(
                "{c} rounded-card bg-surface-raised surface-lip border-regular border-border-strong {step_t}"
            ),
            _ => format!(
                "{c} rounded-card bg-linear-to-b from-rim-strong via-rim to-rim-soft {step_t}"
            ),
        },
    );
    set(
        "Ability.face",
        match (look.frame, look.material) {
            // Pixel uses inset-0 inside its solid border to eliminate the double-line artifact.
            (_, MaterialKind::Pixel) => format!("inset-0 {c} rounded-card overflow-hidden bg-tile"),
            (_, MaterialKind::Wood) => {
                format!("inset-0.5 {c} rounded-block overflow-hidden bg-surface surface-wood")
            }
            (FrameKind::Lipped, _) => {
                format!("inset-0.5 {c} rounded-block overflow-hidden bg-tile")
            }
            _ => format!("inset-0.5 {c} rounded-block overflow-hidden bg-plate-hi"),
        },
    );
    set(
        "Ability.frame.ready",
        if look.is_pixel {
            "border-gold-fill bg-gold-surface".into()
        } else if look.material == MaterialKind::Wood || look.frame == FrameKind::Gilt {
            "from-gold-hi to-gold shadow-glow shadow-gold/55 animate-breathe".into()
        } else {
            "from-hud-accent-hi to-hud-accent shadow-glow animate-breathe".into()
        },
    );
    set(
        "Ability.ring.ready",
        if look.is_pixel {
            "ring-regular ring-gold-fill".into()
        } else {
            "shadow-glow animate-breathe".into()
        },
    );
    set(
        "Ability.chip.key",
        match (look.frame, look.material) {
            (_, MaterialKind::Pixel) => format!(
                "{c} py-0 px-1 text-2xs leading-snug font-display font-bold text-center text-key-fg bg-key-lo border-hairline border-border-strong rounded-control shadow-key"
            ),
            (_, MaterialKind::Wood) => format!(
                "{c} py-0 px-1 text-xs leading-normal font-display font-bold text-center text-key-fg bg-linear-to-b from-key-hi to-key-lo border-hairline border-gold/60 rounded-control shadow-key"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "{c} py-0 px-1 text-xs leading-normal font-rounded font-bold text-center text-gold-fill-fg bg-gold-fill border-hairline border-border-strong rounded-control shadow-key"
            ),
            _ => format!(
                "{c} py-0 px-1 text-xs leading-normal font-bold text-center text-key-fg bg-linear-to-b from-key-hi to-key-lo rounded-control shadow-key"
            ),
        },
    );
    set(
        "Ability.chip.cost",
        if look.is_pixel {
            format!(
                "text-2xs font-display font-bold tabular-nums bg-none border-hairline border-border-strong px-1.5 {c} rounded-control"
            )
        } else {
            format!(
                "text-caption tabular-nums bg-none inset-ring-hairline inset-ring-border px-2 {c} {chip_radius}"
            )
        },
    );
    set(
        "Ability.chip.ready",
        if look.is_pixel {
            format!(
                "text-2xs leading-none font-display font-bold uppercase text-gold-fill-fg bg-gold-fill border-hairline border-border-strong px-1.5 py-0.5 {c} rounded-control"
            )
        } else {
            format!(
                "text-caption leading-none font-bold uppercase tracking-label text-hud-accent-fg bg-hud-accent px-1.5 py-0.5 {c} {chip_radius}"
            )
        },
    );
    set(
        "Ability.chip.ult",
        format!(
            "text-caption leading-none font-bold tabular-nums text-fg bg-raised-pressed inset-ring-hairline inset-ring-border px-1.5 py-0.5 {c} {chip_radius}"
        ),
    );
    set("Ability.pip", format!("w-2 h-1 {chip_radius} bg-track"));
    set("Ability.pip.on", "bg-gold-fill".into());

    // Unified HudSlot styling across themes.
    set("HudSlot.root", format!("{c} rounded-card"));
    set(
        "HudSlot.face",
        if look.is_pixel {
            format!("{c} rounded-control")
        } else {
            format!("{c} rounded-field data-ultimate:rounded-capsule")
        },
    );
    set(
        "HudSlot.glow",
        if look.is_pixel {
            "ring-regular ring-accent".into()
        } else {
            "shadow-glow".into()
        },
    );
    set(
        "HudSlot.glow.ultimate",
        if look.is_pixel {
            "ring-regular ring-gold-fill".into()
        } else {
            "shadow-glow shadow-gold".into()
        },
    );
    set(
        "HudSlot.key",
        if look.is_pixel {
            format!(
                "{c} text-2xs leading-snug font-display font-bold rounded-control border-hairline border-border-strong shadow-key text-shadow-none"
            )
        } else {
            format!(
                "{c} text-xs leading-loose font-bold rounded-control shadow-key text-shadow-none"
            )
        },
    );
    set(
        "HudSlot.key.ultimate",
        if look.is_pixel {
            "text-gold-fill-fg bg-gold-fill".into()
        } else {
            "text-gold-fill-fg bg-linear-to-b from-gold-fill to-legendary-fill".into()
        },
    );
    set(
        "HudSlot.key.plain",
        if look.is_pixel {
            "text-key-fg bg-key-lo".into()
        } else {
            "text-key-fg bg-linear-to-b from-key-hi to-key-lo".into()
        },
    );
    set(
        "HudSlot.count",
        if look.is_pixel {
            format!(
                "{c} bg-surface border-hairline border-border-strong text-2xs font-display font-bold tabular-nums leading-snug text-fg rounded-control"
            )
        } else {
            format!(
                "{c} bg-surface inset-ring-hairline inset-ring-border inset-shadow-lit text-xs font-bold tabular-nums leading-normal text-fg rounded-control"
            )
        },
    );
    set(
        "HudSlot.reason",
        if look.is_pixel {
            format!(
                "{c} text-2xs leading-none font-display font-bold uppercase rounded-control bg-stage text-stage-fg px-1"
            )
        } else {
            format!(
                "{c} text-2xs leading-none font-bold tracking-normal uppercase rounded-control bg-well text-info px-1"
            )
        },
    );
    set(
        "HudSlot.charge-track",
        format!("{c} rounded-control bg-sheen"),
    );
    set(
        "HudSlot.charge-fill",
        if look.is_pixel {
            "bg-gold-fill".into()
        } else {
            "bg-hud-accent shadow-glow-sm".into()
        },
    );
}

fn rarities(look: &Look, set: &mut impl FnMut(&str, String)) {
    // Pixel mode: crisp stepped solid rarity rims with ZERO Gaussian blur or bloom.
    if look.is_pixel {
        set(
            "Tile.rarity.common",
            "inset-ring-regular inset-ring-border-strong".into(),
        );
        set(
            "Tile.rarity.uncommon",
            "inset-ring-thick inset-ring-success-hi".into(),
        );
        set(
            "Tile.rarity.rare",
            "inset-ring-thick inset-ring-info-hi".into(),
        );
        set(
            "Tile.rarity.epic",
            "inset-ring-thick inset-ring-epic".into(),
        );
        set(
            "Tile.rarity.legendary",
            "inset-ring-thick inset-ring-gold-fill".into(),
        );
        set(
            "Tile.rarity.mythic",
            "inset-ring-thick inset-ring-boss-hi".into(),
        );

        set(
            "Card.rarity.common",
            "border-regular border-border-strong".into(),
        );
        set(
            "Card.rarity.uncommon",
            "border-thick border-success-hi".into(),
        );
        set("Card.rarity.rare", "border-thick border-info-hi".into());
        set("Card.rarity.epic", "border-thick border-epic".into());
        set(
            "Card.rarity.legendary",
            "border-thick border-gold-fill".into(),
        );
        set("Card.rarity.mythic", "border-thick border-boss-hi".into());
    } else if !look.dark {
        // Light themes (`candy`, `cartoon`): vivid saturated rarity rings (never muddy brown!).
        set(
            "Tile.rarity.common",
            "inset-ring-regular inset-ring-border".into(),
        );
        set(
            "Tile.rarity.uncommon",
            "inset-ring-thick inset-ring-success-hi shadow-glow-sm shadow-success-hi/35".into(),
        );
        set(
            "Tile.rarity.rare",
            "inset-ring-thick inset-ring-info-hi shadow-glow-sm shadow-info-hi/40".into(),
        );
        set(
            "Tile.rarity.epic",
            "inset-ring-thick inset-ring-epic shadow-glow-sm shadow-epic/45".into(),
        );
        set(
            "Tile.rarity.legendary",
            "inset-ring-thick inset-ring-gold-fill shadow-glow-sm shadow-gold-fill/55".into(),
        );
        set(
            "Tile.rarity.mythic",
            "inset-ring-thick inset-ring-boss-hi shadow-glow-sm shadow-boss-hi/55".into(),
        );
    } else if look.material == MaterialKind::Wood {
        // Fantasy walnut: gilded rarity rings harmonized with dark wood.
        set(
            "Tile.rarity.common",
            "inset-ring-hairline inset-ring-gold/35".into(),
        );
        set(
            "Tile.rarity.uncommon",
            "inset-ring-regular inset-ring-success shadow-glow-sm shadow-success/30".into(),
        );
        set(
            "Tile.rarity.rare",
            "inset-ring-regular inset-ring-info shadow-glow-sm shadow-info/35".into(),
        );
        set(
            "Tile.rarity.epic",
            "inset-ring-regular inset-ring-epic shadow-glow shadow-epic/45".into(),
        );
        set(
            "Tile.rarity.legendary",
            "inset-ring-regular inset-ring-gold-hi shadow-glow shadow-gold/55".into(),
        );
        set(
            "Tile.rarity.mythic",
            "inset-ring-regular inset-ring-boss-hi shadow-glow shadow-boss-hi/55".into(),
        );
    }
}

fn minimap(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look { c, .. } = look;
    if look.is_pixel {
        // Pure retro pixel RPG minimap: stepped square oak bezel, zero smooth circle/glare/vignette!
        set("Map.shape", "corner-pixel pixelated rounded-card".into());
        set(
            "Map.shape.round",
            "corner-pixel pixelated rounded-card".into(),
        );
        set(
            "Map.bezel",
            "corner-pixel pixelated rounded-card bg-surface border-thick border-border-strong shadow-panel".into(),
        );
        set(
            "Map.glass",
            "corner-pixel pixelated bg-tile border-regular border-border".into(),
        );
        set("Map.vignette", "hidden".into());
        set("Map.glare", "hidden".into());
        set(
            "Map.north-badge",
            "corner-pixel pixelated text-2xs font-display font-bold bg-boss-hi text-boss-fill-fg border-hairline border-border-strong px-1 rounded-control".into(),
        );
        return;
    }

    set("Map.shape", format!("{c} rounded-card"));
    set(
        "Map.bezel",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => {
                "bg-linear-to-b from-gold-hi via-gold to-bronze border-hairline border-gold-hi/60 shadow-float".into()
            }
            (FrameKind::Edge, _) => {
                "bg-linear-to-b from-raised-hi to-raised-lo surface-brushed surface-brackets inset-ring-hairline inset-ring-border-strong shadow-float".into()
            }
            (FrameKind::Gilt, _) => {
                "bg-linear-to-br from-gold-hi via-gold/70 to-surface shadow-float".into()
            }
            (FrameKind::Line, _) => {
                "bg-well inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/50".into()
            }
            (FrameKind::Lipped, MaterialKind::Flat) => {
                "bg-surface-raised surface-lip border-thick border-border-strong shadow-plate".into()
            }
            (FrameKind::Lipped, _) => {
                "bg-linear-to-b from-surface-raised to-layer-3 surface-lip surface-rim inset-ring-regular inset-ring-border-strong shadow-plate".into()
            }
            _ => "bg-conic from-rim-strong via-rim-soft to-rim-strong shadow-float".into(),
        },
    );
    if look.material == MaterialKind::Wood {
        set("Map.glass", "bg-surface surface-wood shadow-minimap".into());
    }
}

fn results_and_badges(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look { c, chip_radius, .. } = look;

    set(
        "Results.grade",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => {
                "min-w-art min-h-art px-md corner-scoop rounded-panel bg-linear-to-b from-surface-raised to-surface surface-wood surface-bevel border-regular border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold),var(--color-gold)/65)] text-gold-hi shadow-panel".into()
            }
            (_, MaterialKind::Pixel) => {
                "min-w-art min-h-art px-md corner-pixel pixelated rounded-card bg-gold-fill surface-bevel border-thick border-border-strong text-gold-fill-fg shadow-panel".into()
            }
            (FrameKind::Edge, _) => {
                "min-w-art min-h-art px-md corner-cut4 rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-brushed surface-brackets inset-ring-regular inset-ring-accent-hi text-accent-hi shadow-plate".into()
            }
            (FrameKind::Gilt, _) => {
                "min-w-art min-h-art px-md corner-cut rounded-panel bg-linear-to-b from-plate-hi to-plate-lo surface-rim border-regular border-gradient-[linear-gradient(135deg,var(--color-gold-hi),var(--color-gold),var(--color-gold)/45)] text-gold-hi shadow-glow-sm shadow-gold/35".into()
            }
            (FrameKind::Line, _) => {
                "min-w-art min-h-art px-md corner-cut4 rounded-card bg-well surface-scanlines inset-ring-regular inset-ring-accent text-accent-ink text-shadow-glow shadow-glow shadow-accent/55".into()
            }
            (FrameKind::Lipped, MaterialKind::Plastic) => {
                "min-w-art min-h-art px-md corner-squircle rounded-panel bg-linear-to-b from-gold-fill to-legendary-fill surface-lip surface-rim inset-ring-regular inset-ring-lit text-gold-fill-fg shadow-panel".into()
            }
            (FrameKind::Lipped, _) => {
                "min-w-art min-h-art px-md corner-squircle rounded-panel bg-gold-fill surface-lip border-thick border-border-strong inset-ring-hairline inset-ring-lit text-gold-fill-fg shadow-panel".into()
            }
            _ => format!("min-w-art min-h-art px-sm {c} rounded-card bg-plate-hi text-gold"),
        },
    );
    set(
        "Results.metric",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "min-h-row {c} rounded-card bg-linear-to-b from-surface-raised to-layer-2 surface-wood surface-bevel border-hairline border-gold/50 text-fg p-md shadow-plate"
            ),
            (_, MaterialKind::Pixel) => format!(
                "min-h-row {c} rounded-card bg-surface-raised surface-bevel border-regular border-border-strong text-fg p-md shadow-plate"
            ),
            (FrameKind::Edge, _) => format!(
                "min-h-row {c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-brushed surface-rim inset-ring-hairline inset-ring-border text-fg p-md shadow-plate"
            ),
            (FrameKind::Gilt, _) => format!(
                "min-h-row {c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim inset-ring-hairline inset-ring-gold/35 text-fg p-md shadow-plate"
            ),
            (FrameKind::Line, _) => format!(
                "min-h-row {c} rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim inset-ring-hairline inset-ring-accent/60 text-fg p-md shadow-plate"
            ),
            (FrameKind::Lipped, MaterialKind::Plastic) => format!(
                "min-h-row {c} rounded-card bg-linear-to-b from-surface-raised to-layer-2 surface-lip surface-rim inset-ring-regular inset-ring-border text-fg p-md shadow-plate"
            ),
            (FrameKind::Lipped, _) => format!(
                "min-h-row {c} rounded-card bg-surface-raised surface-lip border-regular border-border-strong text-fg p-md shadow-plate"
            ),
            _ => format!("min-h-row {c} rounded-card bg-plate-hi text-fg p-md"),
        },
    );
    set(
        "Results.row",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "min-h-row p-sm {c} rounded-control bg-layer-2/90 border-hairline border-gold/30 text-fg data-player:bg-gold-surface data-player:text-gold-hi data-player:border-gold data-dnf:text-fg-muted data-dsq:text-fg-muted data-judgement-perfect:text-gold-hi data-judgement-great:text-accent-ink data-judgement-good:text-success data-judgement-bad:text-warn data-judgement-miss:opacity-quiet"
            ),
            (_, MaterialKind::Pixel) => format!(
                "min-h-row p-sm {c} rounded-control bg-layer-2 border-hairline border-border-strong text-fg data-player:bg-accent-surface data-player:text-fg data-player:border-accent data-dnf:text-fg-muted data-dsq:text-fg-muted data-judgement-perfect:text-gold data-judgement-great:text-accent data-judgement-good:text-success data-judgement-bad:text-warn data-judgement-miss:opacity-quiet"
            ),
            _ => format!(
                "min-h-row p-sm {c} rounded-card bg-layer-2 text-fg data-player:bg-hud-accent data-player:text-hud-accent-fg data-dnf:text-fg-muted data-dsq:text-fg-muted data-judgement-perfect:text-gold data-judgement-great:text-hud-accent-ink data-judgement-good:text-boon-ink data-judgement-bad:text-warn data-judgement-miss:opacity-quiet"
            ),
        },
    );

    // Theme-harmonized badges (replaces raw neon-green pills on walnut fantasy
    // and flat brown gold badges on light themes).
    match (look.frame, look.material) {
        (_, MaterialKind::Wood) => {
            set(
                "Badge.frame.success",
                "nine-none bg-linear-to-b from-success-hi to-success-lo surface-bevel text-success-fill-fg border-hairline border-gold/45 inset-ring-0".into(),
            );
            set(
                "Badge.frame.accent",
                "nine-none bg-linear-to-b from-accent-hi to-accent-lo surface-bevel text-accent-fill-fg border-hairline border-gold/55 inset-ring-0".into(),
            );
            set(
                "Badge.frame.gold",
                "nine-none bg-linear-to-b from-gold-hi to-gold surface-bevel text-gold-fg border-hairline border-gold-hi/65 inset-ring-0".into(),
            );
            set(
                "Badge.frame.legendary",
                "nine-none bg-linear-to-b from-gold-fill to-legendary-fill surface-bevel text-gold-fill-fg border-hairline border-gold-hi/60 inset-ring-0".into(),
            );
            set(
                "Badge.frame.danger",
                "nine-none bg-linear-to-b from-danger-hi to-danger-lo surface-bevel text-danger-fill-fg border-hairline border-gold/40 inset-ring-0".into(),
            );
        }
        (_, MaterialKind::Pixel) => {
            set(
                "Badge.frame.neutral",
                format!(
                    "nine-none {c} rounded-control bg-layer-3 text-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.accent",
                format!(
                    "nine-none {c} rounded-control bg-accent-hi text-accent-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.success",
                format!(
                    "nine-none {c} rounded-control bg-accent-hi text-accent-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.gold",
                format!(
                    "nine-none {c} rounded-control bg-gold-fill text-gold-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.legendary",
                format!(
                    "nine-none {c} rounded-control bg-legendary-fill text-legendary-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.danger",
                format!(
                    "nine-none {c} rounded-control bg-boss-hi text-boss-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.warn",
                format!(
                    "nine-none {c} rounded-control bg-warn-hi text-warn-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.info",
                format!(
                    "nine-none {c} rounded-control bg-info-hi text-info-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
        }
        (FrameKind::Lipped, MaterialKind::Flat) => {
            set(
                "Badge.frame.gold",
                format!(
                    "nine-none {c} {chip_radius} bg-gold-fill text-gold-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.legendary",
                format!(
                    "nine-none {c} {chip_radius} bg-legendary-fill text-legendary-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.accent",
                format!(
                    "nine-none {c} {chip_radius} bg-accent-hi text-accent-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
            set(
                "Badge.frame.danger",
                format!(
                    "nine-none {c} {chip_radius} bg-danger-hi text-danger-fill-fg border-hairline border-border-strong inset-ring-0"
                ),
            );
        }
        (FrameKind::Edge, _) => {
            set(
                "Badge.frame.accent",
                "nine-none corner-cut4 rounded-control bg-accent-hi text-accent-fill-fg font-mono tracking-label inset-ring-0".into(),
            );
            set(
                "Badge.frame.gold",
                "nine-none corner-cut4 rounded-control bg-gold-fill text-gold-fill-fg font-mono tracking-label inset-ring-0".into(),
            );
        }
        _ => {}
    }
}

fn meta_and_rpg(look: &Look, set: &mut impl FnMut(&str, String)) {
    let Look { c, chip_radius, .. } = look;

    let header_rule = match (look.frame, look.material) {
        (_, MaterialKind::Wood) | (FrameKind::Gilt, _) => "border-b border-gold/35",
        (_, MaterialKind::Pixel) => "border-b-2 border-border-strong",
        (FrameKind::Line, _) => "border-b border-accent/45",
        (FrameKind::Lipped, MaterialKind::Flat) => "border-b-2 border-border-strong",
        _ => "border-b border-border-muted",
    };
    set("Shop.header", header_rule.into());
    set("PassTrack.header", header_rule.into());
    set("DailyRewards.header", header_rule.into());
    set("Reveal.header", header_rule.into());

    let meta_title = if look.heavy_display {
        "font-rounded text-base font-bold leading-tight text-fg"
    } else {
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => {
                "font-display text-base font-bold leading-tight tracking-wide text-gold"
            }
            (FrameKind::Edge, _) => {
                "font-display text-base font-bold leading-tight uppercase tracking-label text-fg"
            }
            (FrameKind::Line, _) => {
                "font-display text-base font-bold leading-tight uppercase tracking-label text-accent-ink"
            }
            (FrameKind::Gilt, _) => {
                "font-display italic text-base font-bold leading-tight tracking-wide text-fg"
            }
            _ => "font-display text-base font-bold leading-tight text-fg",
        }
    };
    set("Shop.title", meta_title.into());
    set("PassTrack.title", meta_title.into());
    set("DailyRewards.title", meta_title.into());
    set("Reveal.title", meta_title.into());

    // PassTrack level emblem & lane labels.
    set(
        "PassTrack.level",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => format!(
                "text-title font-display font-bold text-gold-fg bg-linear-to-b from-gold-hi to-gold border-hairline border-gold-hi/70 {c} rounded-card shadow-raise"
            ),
            (_, MaterialKind::Pixel) => format!(
                "text-title font-display font-bold text-accent-fill-fg bg-accent-hi border-regular border-border-strong {c} rounded-control"
            ),
            (FrameKind::Edge, _) => format!(
                "text-title font-display font-bold text-accent-fill-fg bg-accent-hi {c} rounded-control"
            ),
            (FrameKind::Gilt, _) => format!(
                "text-title font-display italic font-bold text-gold-fg bg-linear-to-br from-gold-hi to-gold {c} rounded-control shadow-glow-sm shadow-gold/45"
            ),
            (FrameKind::Lipped, MaterialKind::Flat) => format!(
                "text-title font-rounded font-bold text-accent-fill-fg bg-accent-hi surface-lip border-regular border-border-strong {c} {chip_radius} shadow-raise"
            ),
            (FrameKind::Lipped, _) => format!(
                "text-title font-rounded font-bold text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-lip surface-rim {c} {chip_radius} shadow-raise"
            ),
            _ => format!(
                "text-title font-bold text-accent-fg bg-accent {c} rounded-card shadow-glow-sm"
            ),
        },
    );
    set(
        "PassTrack.premium",
        if look.heavy_display {
            "font-rounded font-bold text-gold border-s-thick border-gold-fill"
        } else {
            "font-display font-bold text-gold border-s-thick border-gold-fill"
        }
        .into(),
    );

    // Shop offer art well & selection ring.
    set("Shop.offer-art", format!("text-fg-muted {c} rounded-card"));
    set(
        "Shop.selected-ring",
        match (look.frame, look.material) {
            (FrameKind::Edge, _) => {
                format!("{c} rounded-card inset-ring-regular inset-ring-accent-hi surface-brackets")
            }
            (_, MaterialKind::Wood) | (FrameKind::Gilt, _) => {
                format!("{c} rounded-card inset-ring-regular inset-ring-gold")
            }
            (_, MaterialKind::Pixel) => {
                format!("{c} rounded-card border-thick border-accent")
            }
            _ => format!("{c} rounded-card inset-ring-regular inset-ring-accent"),
        },
    );
    if look.is_pixel {
        set("Shop.offer-glow", "hidden".into());
    }

    // DailyRewards & Reveal: pure pixel treatment without Gaussian glow + vivid gold fills.
    if look.is_pixel {
        set(
            "DailyRewards.cell-state",
            "data-milestone:inset-ring-thick data-milestone:inset-ring-epic data-state-today:inset-ring-thick data-state-today:inset-ring-gold-fill data-claimable:hover:bg-surface-hover".into(),
        );
        set(
            "DailyRewards.stamp",
            format!(
                "{c} rounded-control bg-accent-hi text-accent-fill-fg border-regular border-border-strong shadow-plate"
            ),
        );
        set(
            "Reveal.emblem",
            format!("{c} rounded-card bg-surface border-thick border-gold-fill"),
        );
        set(
            "Reveal.new-dot",
            format!("{c} rounded-control bg-accent-hi border-hairline border-border-strong"),
        );
    } else {
        set(
            "DailyRewards.cell-state",
            "data-milestone:inset-ring-regular data-milestone:inset-ring-epic data-state-today:inset-ring-regular data-state-today:inset-ring-gold-fill data-claimable:hover:bg-surface-hover data-claimable:active:scale-press".into(),
        );
    }

    // RpgParty portrait wells & selection treatment.
    set(
        "RpgParty.portrait",
        match (look.frame, look.material) {
            (_, MaterialKind::Wood) => {
                format!("{c} rounded-card bg-well surface-bevel border-hairline border-gold/55")
            }
            (_, MaterialKind::Pixel) => {
                format!("{c} rounded-control bg-tile border-regular border-border-strong")
            }
            (FrameKind::Edge, _) => format!(
                "{c} rounded-control bg-well surface-brackets inset-ring-hairline inset-ring-border-strong"
            ),
            (FrameKind::Gilt, _) => {
                format!("{c} rounded-card bg-well inset-ring-hairline inset-ring-gold/45")
            }
            (FrameKind::Lipped, MaterialKind::Flat) => {
                format!("{c} rounded-card bg-tile border-regular border-border-strong")
            }
            _ => format!(
                "{c} rounded-card bg-linear-to-b from-well to-surface inset-ring-hairline inset-ring-border"
            ),
        },
    );
    set(
        "RpgParty.member",
        if look.is_pixel {
            "transition duration-0 data-selected:inset-ring-thick data-selected:inset-ring-gold-fill data-down:inset-ring-border-muted".into()
        } else if look.material == MaterialKind::Wood || look.frame == FrameKind::Gilt {
            "transition duration-control data-selected:inset-ring-regular data-selected:inset-ring-gold data-selected:shadow-glow-sm data-selected:shadow-gold/45 data-down:inset-ring-border-muted".into()
        } else {
            "transition duration-control data-selected:inset-ring-regular data-selected:inset-ring-hud-accent data-selected:shadow-glow-sm data-down:inset-ring-border-muted".into()
        },
    );
}
