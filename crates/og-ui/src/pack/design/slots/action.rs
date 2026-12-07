//! The HUD's widgets: action buttons, bars, meters, feeds, prompts, timers and the touch controls.

pub const SLOTS: &[(&str, &str)] = &[
    (
        "ActionHints.hint",
        "rounded-control transition duration-control active:translate-y-0.5",
    ),
    ("ActionHints.glyph", "text-xl leading-none"),
    ("ActionHints.label", "@Type.label @Type.stage text-sm"),
    ("AmmoCounter.root", ""),
    (
        "AmmoCounter.secondary",
        "@Type.stage text-stroke-2 text-sm font-semibold text-stage-muted",
    ),
    (
        "AmmoCounter.secondary-ammo",
        "@Type.figure @Type.stage text-stroke-2 text-base @max-xs/ammo:text-caption group-data-compact/ammo:text-caption",
    ),
    (
        "AmmoCounter.mode-pip",
        "@Surface.mark size-1.5 bg-track data-lit:bg-accent",
    ),
    (
        "AmmoCounter.weapon",
        "@Type.stage text-stroke-2 @Type.kicker text-sm text-accent",
    ),
    (
        "AmmoCounter.magazine",
        "text-8xl group-data-low/ammo:text-stage-warn group-data-empty/ammo:text-stage-danger @max-xs/ammo:text-5xl group-data-compact/ammo:text-5xl",
    ),
    ("AmmoCounter.divider", "rotate-12"),
    (
        "AmmoCounter.reserve",
        "text-3xl text-stage-muted @max-xs/ammo:text-base group-data-compact/ammo:text-base",
    ),
    (
        "AmmoCounter.tick",
        "rounded-control bg-track shadow-edge data-on:bg-stage-fg group-data-low/ammo:data-on:bg-warn",
    ),
    (
        "AmmoCounter.strip-fill",
        "@Surface.fill group-data-low/ammo:from-warn-hi group-data-low/ammo:to-warn-lo transition-layout duration-fast ease-out",
    ),
    (
        "AmmoCounter.reload-fill",
        "@Surface.fill transition-layout duration-fast ease-out",
    ),
    ("AmmoCounter.empty", "text-stage-danger animate-pulse"),
    (
        "BossBar.root",
        "transition duration-base ease-out starting:opacity-0 starting:-translate-y-sm",
    ),
    ("BossBar.mark", "@Surface.mark size-2.5"),
    (
        "BossBar.name",
        "@Type.title @Type.stage text-3xl tracking-label",
    ),
    (
        "BossBar.name-small",
        "@max-sm/boss:text-xl group-data-compact/boss:text-xl",
    ),
    (
        "BossBar.epithet",
        "@Type.label @Type.stage text-stroke-2 text-xs tracking-kicker text-stage-muted",
    ),
    (
        "BossBar.icon-frame",
        "@Surface.slot @Frame.slot rounded-control",
    ),
    (
        "BossBar.icon",
        "text-accent-ink group-data-fire/weak:text-danger group-data-frost/weak:text-info group-data-shock/weak:text-gold group-data-poison/weak:text-success group-data-dark/weak:text-epic",
    ),
    ("BossBar.image", "rounded-control"),
    ("CastBar.icon", "text-stage-fg text-shadow-lift"),
    ("CastBar.image", "rounded-control"),
    (
        "CastBar.name",
        "@Type.stage text-stroke-2 @Type.label text-sm",
    ),
    ("CastBar.clock", "text-stage-muted"),
    (
        "CastBar.time",
        "@Type.figure @Type.stage text-stroke-2 text-sm",
    ),
    (
        "CastBar.interrupted",
        "@Type.stage text-stroke-2 @Type.label text-sm text-stage-danger",
    ),
    ("Celebration.ink.gold", "text-gold"),
    ("Celebration.ink.accent", "text-accent-ink"),
    ("Celebration.ink.danger", "text-danger"),
    ("Celebration.ink.success", "text-success"),
    ("Celebration.ink.info", "text-info"),
    ("Celebration.value", "tabular-nums"),
    ("Celebration.ink.fg", "text-fg"),
    ("CombatLog.tone.damage", "text-stage-danger"),
    ("CombatLog.tone.heal", "text-stage-success"),
    ("CombatLog.tone.crit", "text-stage-warn"),
    ("CombatLog.tone.plain", "text-stage-muted"),
    (
        "CombatLog.title",
        "@Type.stage text-stroke-2 @Type.kicker text-accent",
    ),
    (
        "CombatLog.text",
        "@Type.stage text-stroke-2 text-sm font-semibold leading-snug group-data-tone-damage/line:text-stage-danger group-data-tone-heal/line:text-stage-success group-data-tone-crit/line:text-stage-warn group-data-tone-crit/line:font-bold",
    ),
    (
        "CombatLog.detail",
        "@Type.figure @Type.stage text-stroke-2 text-lg group-data-tone-damage/line:text-stage-danger group-data-tone-heal/line:text-stage-success group-data-tone-crit/line:text-stage-warn",
    ),
    (
        "CombatLog.line",
        "transition duration-base ease-out starting:-translate-x-4 exit:opacity-0",
    ),
    ("Combo.label", "group-data-broken/combo:text-stage-danger"),
    ("Combo.broken", "text-stage-danger animate-shake"),
    ("Cooldown.button", "data-ready:animate-nudge"),
    (
        "Crosshair.tick",
        "rounded-capsule bg-stage-fg shadow-edge data-headshot:bg-critical data-headshot:shadow-glow-sm data-headshot:shadow-foe data-kill:bg-critical data-kill:shadow-glow-sm data-kill:shadow-foe data-shieldbreak:bg-ally data-shieldbreak:shadow-glow-sm data-shieldbreak:shadow-ally animate-pop",
    ),
    (
        "Crosshair.arm",
        "rounded-capsule bg-stage-fg shadow-edge data-aimed:bg-foe",
    ),
    (
        "Crosshair.circle",
        "rounded-full border-regular border-stage-fg shadow-edge data-aimed:border-foe",
    ),
    (
        "Crosshair.reload-track",
        "corner-round rounded-full border-thick border-track opacity-muted",
    ),
    (
        "Crosshair.reload-fill",
        "corner-round rounded-full border-thick border-accent",
    ),
    (
        "Crosshair.dot",
        "rounded-full bg-stage-fg shadow-edge data-aimed:bg-foe",
    ),
    ("Flourish.flight", "transition-transform ease-exit"),
    ("Flourish.flight-pop", "starting:scale-swell"),
    (
        "Flourish.flight-icon",
        "transition-opacity duration-instant starting:opacity-100 opacity-0",
    ),
    ("HeroButton.detail", "@Type.label text-xs opacity-quiet"),
    (
        "HeroButton.sheen",
        "w-1/3 bg-linear-to-r from-transparent via-fx-sheen/45 to-transparent animate-shimmer pointer-events-none",
    ),
    (
        "HeroButton.charge-fill",
        "h-full @Surface.fill transition-layout duration-base ease-out",
    ),
    ("HoldButton.glyph", "text-2xl leading-none"),
    (
        "HoldButton.face",
        "@Surface.well size-xxl rounded-full items-center justify-center",
    ),
    (
        "HoldButton.ring",
        "corner-round rounded-full border-thick border-shadow/70",
    ),
    (
        "HoldButton.ring-fill",
        "corner-round rounded-full border-thick border-accent transition-layout duration-instant ease-out",
    ),
    (
        "HoldButton.wash",
        "absolute inset-x-0 bottom-0 bg-accent opacity-veil pointer-events-none",
    ),
    ("HoldButton.icon", "size-icon-xxl text-fg text-shadow-lift"),
    ("HoldButton.label", "@Type.label text-xl"),
    (
        "HoldButton.flash",
        "rounded-full inset-ring-regular inset-ring-accent animate-ping pointer-events-none",
    ),
    ("HoldButton.hint", "@Type.label @Type.stage text-base"),
    ("HudTimer.root", "data-paused:opacity-muted"),
    (
        "HudTimer.ring-track",
        "corner-round rounded-full border-regular border-track",
    ),
    (
        "HudTimer.ring-fill",
        "corner-round rounded-full border-regular border-accent group-data-warn/hudtimer:border-warn group-data-critical/hudtimer:border-danger transition-layout duration-fast ease-out",
    ),
    (
        "HudTimer.time",
        "text-display-md data-warn:text-stage-warn data-critical:text-stage-danger data-paused:animate-pulse",
    ),
    ("HudTimer.label", "text-base text-stage-fg"),
    ("Killfeed.root", ""),
    ("Killfeed.ink.self", "text-accent"),
    ("Killfeed.ink.ally", "text-ally"),
    ("Killfeed.ink.foe", "text-foe"),
    ("Killfeed.ink.neutral", "text-stage-fg"),
    ("Killfeed.ink.victim", "text-stage-muted"),
    ("Killfeed.weapon", "text-stage-muted"),
    (
        "Killfeed.headshot",
        "@Type.label @Type.stage text-stroke-2 text-xs text-stage-danger",
    ),
    (
        "ObjectiveList.title",
        "@Type.stage text-stroke-2 font-display text-2xl font-bold leading-tight",
    ),
    (
        "ObjectiveList.distance",
        "@Type.figure @Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "ObjectiveList.text",
        "@Type.stage text-stroke-2 text-base font-semibold leading-snug text-stage-muted group-data-current/objective:text-stage-fg group-data-done/objective:line-through",
    ),
    (
        "ObjectiveList.tag",
        "@Type.figure @Type.stage text-stroke-2 text-sm text-accent",
    ),
    (
        "OrbMeter.sheen",
        "rounded-full bg-linear-to-b from-material-control/90 via-material-control/20 to-transparent to-50%",
    ),
    (
        "OrbMeter.shade",
        "rounded-full bg-linear-to-t from-scrim to-transparent to-45%",
    ),
    ("OrbMeter.well", "@Surface.well rounded-full"),
    (
        "OrbMeter.depth",
        "bg-linear-to-b from-transparent from-35% to-scrim",
    ),
    (
        "OrbMeter.rim",
        "rounded-full inset-ring-regular inset-ring-border-strong shadow-edge",
    ),
    (
        "PickupFeed.item",
        "transition-transform duration-base ease-out starting:translate-x-lg",
    ),
    ("PickupFeed.icon", "text-stage-fg"),
    (
        "PickupFeed.name",
        "@Type.stage text-stroke-2 text-base font-semibold",
    ),
    (
        "PickupFeed.detail",
        "@Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "PickupFeed.quantity",
        "@Type.figure @Type.stage text-stroke-2 text-xl text-stage-success data-down:text-stage-danger",
    ),
    (
        "PickupFeed.note",
        "@Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "ProgressRing.fill",
        "border-t-accent group-data-tone-success/ring:border-t-success group-data-tone-warn/ring:border-t-warn group-data-tone-danger/ring:border-t-danger group-data-tone-info/ring:border-t-info",
    ),
    ("QtePrompt.state.success", "text-stage-success"),
    ("QtePrompt.state.failed", "text-stage-danger"),
    ("QtePrompt.state.waiting", "text-stage-muted"),
    (
        "QtePrompt.root",
        "transition duration-fast ease-out starting:opacity-0 starting:scale-95 data-state-failed:animate-shake data-state-success:animate-beat",
    ),
    ("QtePrompt.label", "@Type.label @Type.stage text-xl"),
    ("QtePrompt.key-glyph", "text-2xl"),
    ("QtePrompt.key", "@Type.label text-lg font-black"),
    (
        "QtePrompt.mode",
        "@Type.kicker text-sm text-stroke-2 text-stroke-shadow text-shadow-lift text-accent",
    ),
    ("QtePrompt.result", "@Type.label @Type.stage text-base"),
    ("RadialMenu.root", "rounded-full"),
    ("RadialMenu.clip", "rounded-full"),
    ("RadialMenu.slice-seat", "rounded-full"),
    ("RadialMenu.slice", "nine-disc transition duration-instant"),
    ("RadialMenu.slice-shape", "rounded-full"),
    ("RadialMenu.slice-chosen", "scale-lift"),
    (
        "RadialMenu.item",
        "rounded-full transition duration-instant data-chosen:scale-lift",
    ),
    (
        "RadialMenu.icon",
        "text-fg group-data-chosen/radialitem:text-accent-fg group-data-disabled/radialitem:opacity-dim",
    ),
    (
        "RadialMenu.label",
        "@Type.label text-caption @max-xs/radial-menu:text-xs text-fg group-data-chosen/radialitem:text-accent-fg group-data-disabled/radialitem:opacity-dim",
    ),
    (
        "RadialMenu.cost-icon",
        "text-fg group-data-chosen/radialitem:text-accent-fg",
    ),
    ("RadialMenu.cost", "@Type.figure text-xs"),
    ("RadialMenu.cost-ink.short", "text-danger"),
    (
        "RadialMenu.cost-ink.affordable",
        "text-warn group-data-chosen/radialitem:text-accent-fg",
    ),
    ("RadialMenu.hub", "rounded-full"),
    (
        "RadialMenu.hub-label",
        "@Type.label text-caption @max-xs/radial-menu:text-xs text-fg",
    ),
    (
        "RadialMenu.hub-detail",
        "text-caption @max-xs/radial-menu:text-xs text-fg-muted",
    ),
    ("RadialMeter.root", "data-gone:opacity-0"),
    (
        "StarBar.label",
        "@Type.stage text-stroke-2 @Type.label text-xs tracking-label text-stage-muted",
    ),
    (
        "StarBar.value",
        "@Type.figure @Type.stage text-display-sm group-data-compact/starbar:text-xl",
    ),
    ("StarBar.fill", "@Surface.fill rounded-none"),
    ("StarBar.star", "@Surface.ring"),
    ("StarBar.star.lit", "@State.selected data-lit:animate-beat"),
    ("StarBar.star-icon.lit", "text-accent"),
    ("StarBar.star-icon.unlit", "text-track"),
    ("StatBar.root", ""),
    (
        "StatusGrid.edge.magic",
        "inset-ring-regular inset-ring-info",
    ),
    (
        "StatusGrid.edge.curse",
        "inset-ring-regular inset-ring-epic",
    ),
    (
        "StatusGrid.edge.poison",
        "inset-ring-regular inset-ring-success",
    ),
    (
        "StatusGrid.edge.disease",
        "inset-ring-regular inset-ring-warn",
    ),
    (
        "StatusGrid.edge.bleed",
        "inset-ring-regular inset-ring-danger",
    ),
    (
        "StatusGrid.edge.debuff",
        "inset-ring-regular inset-ring-danger",
    ),
    ("StatusGrid.edge.buff", ""),
    (
        "StatusGrid.tile",
        "@Surface.slot @Frame.slot rounded-control bg-radial from-layer-2 to-tile",
    ),
    (
        "StatusGrid.icon",
        "text-shadow-lift group-data-expiring/statusgrid:animate-pulse",
    ),
    ("StatusGrid.sweep", "nine-tile bg-scrim-heavy"),
    (
        "StatusGrid.more",
        "@Surface.slot @Frame.slot rounded-control",
    ),
    ("StatusGrid.more-count", "@Type.figure text-sm"),
    ("TouchControls.pad-arm", "nine-cross-arm bg-transparent"),
    ("TouchControls.pad", "nine-cross"),
    (
        "TouchControls.pad-arm.up",
        "group-data-dir-up/pad:bg-accent",
    ),
    (
        "TouchControls.pad-arm.right",
        "group-data-dir-right/pad:bg-accent",
    ),
    (
        "TouchControls.pad-arm.down",
        "group-data-dir-down/pad:bg-accent",
    ),
    (
        "TouchControls.pad-arm.left",
        "group-data-dir-left/pad:bg-accent",
    ),
    ("TouchControls.pad-rim", "nine-cross-rim bg-shadow"),
    ("VitalsPanel.root", "data-down:opacity-dim"),
    ("VitalsPanel.portrait", "@Surface.ring @Frame.ring"),
    ("VitalsPanel.portrait-icon", "text-stage-muted"),
    (
        "VitalsPanel.level",
        "@Surface.tag @Type.figure text-xs text-accent-ink px-2 py-0.5 shadow-edge inset-ring-accent-border group-data-compact/vitals:text-2xs group-data-compact/vitals:px-1 group-data-compact/vitals:py-0",
    ),
    (
        "VitalsPanel.name",
        "@Type.title @Type.stage text-2xl tracking-wide",
    ),
    (
        "VitalsPanel.health",
        "text-3xl group-data-low/vitals:text-stage-danger",
    ),
    (
        "VitalsPanel.health-max",
        "@Type.figure @Type.stage text-stroke-2 text-base text-stage-muted",
    ),
    (
        "VitalsPanel.mana",
        "@Type.figure @Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "QtePrompt.halo",
        "rounded-capsule border-thick border-accent/70",
    ),
    (
        "QtePrompt.disc",
        "@Surface.well rounded-capsule min-w-24 min-h-24 p-3",
    ),
    ("QtePrompt.disc.resolved", "opacity-soft"),
    ("QtePrompt.hold", "rounded-capsule bg-accent/35"),
    ("QtePrompt.ring-track", "nine-capsule-ring bg-shadow/80"),
    (
        "QtePrompt.ring",
        "nine-capsule-ring bg-accent transition-layout duration-fast ease-out",
    ),
    ("QtePrompt.ring.urgent", "bg-foe"),
    ("QtePrompt.ring.success", "bg-success"),
    ("QtePrompt.ring.failed", "bg-danger"),
];
