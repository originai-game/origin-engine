//! The HUD's widgets: action buttons, bars, meters, feeds, prompts, timers and the touch controls.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "ActionHints.hint",
        "a hint's key-and-action button",
        "rounded-control transition duration-control active:translate-y-0.5",
    ),
    (
        "ActionHints.glyph",
        "a hint's input glyph",
        "text-xl leading-none",
    ),
    (
        "ActionHints.label",
        "a hint's action label",
        "@Type.label @Type.stage text-sm",
    ),
    (
        "ActionHints.hold",
        "a hint's hold progress line",
        "@Surface.fill",
    ),
    ("AmmoCounter.root", "the ammo readout's ink", ""),
    (
        "AmmoCounter.secondary",
        "the reserve weapon's name on its tag",
        "@Type.stage text-stroke-2 text-sm font-semibold text-stage-muted",
    ),
    (
        "AmmoCounter.secondary-ammo",
        "the reserve weapon's rounds",
        "@Type.figure @Type.stage text-stroke-2 text-base @max-xs/ammo:text-caption group-data-compact/ammo:text-caption",
    ),
    (
        "AmmoCounter.mode-pip",
        "a fire-mode pip; data-lit: is a lit one",
        "@Surface.mark size-1.5 bg-track data-lit:bg-accent",
    ),
    (
        "AmmoCounter.weapon",
        "the weapon's name",
        "@Type.stage text-stroke-2 @Type.kicker text-sm text-hud-accent",
    ),
    (
        "AmmoCounter.magazine",
        "the magazine count; turns with low and empty",
        "text-8xl group-data-low/ammo:text-stage-warn group-data-empty/ammo:text-stage-danger @max-xs/ammo:text-5xl group-data-compact/ammo:text-5xl",
    ),
    (
        "AmmoCounter.divider",
        "the slash between magazine and reserve",
        "rotate-12",
    ),
    (
        "AmmoCounter.reserve",
        "the reserve rounds",
        "text-3xl text-stage-muted @max-xs/ammo:text-base group-data-compact/ammo:text-base",
    ),
    (
        "AmmoCounter.tick",
        "a round's tick under the count; data-on: is a loaded round",
        "rounded-control bg-track shadow-edge data-on:bg-stage-fg group-data-low/ammo:data-on:bg-warn",
    ),
    (
        "AmmoCounter.strip",
        "the continuous rounds strip's track",
        "@Surface.track",
    ),
    (
        "AmmoCounter.strip-fill",
        "the continuous rounds strip's fill",
        "@Surface.fill group-data-low/ammo:from-warn-hi group-data-low/ammo:to-warn-lo transition-layout duration-fast ease-out",
    ),
    (
        "AmmoCounter.reload-track",
        "the reload progress track",
        "@Surface.track",
    ),
    (
        "AmmoCounter.reload-fill",
        "the reload progress fill",
        "@Surface.fill transition-layout duration-fast ease-out",
    ),
    (
        "AmmoCounter.empty",
        "the empty-magazine warning",
        "text-stage-danger animate-pulse",
    ),
    (
        "BossBar.root",
        "the boss readout's entrance",
        "transition duration-base ease-out starting:opacity-0 starting:-translate-y-sm",
    ),
    (
        "BossBar.mark",
        "the diamond before the boss's name",
        "@Surface.mark size-2.5",
    ),
    (
        "BossBar.name",
        "the boss's name",
        "@Type.title @Type.stage text-3xl tracking-label",
    ),
    (
        "BossBar.name-small",
        "the boss's name at small size",
        "@max-sm/boss:text-xl group-data-compact/boss:text-xl",
    ),
    (
        "BossBar.epithet",
        "the boss's epithet under its name",
        "@Type.label @Type.stage text-stroke-2 text-xs tracking-kicker text-stage-muted",
    ),
    (
        "BossBar.icon-frame",
        "the frame round a boss's icon",
        "@Surface.slot rounded-control",
    ),
    (
        "BossBar.icon",
        "a boss's icon glyph",
        "text-accent-ink group-data-fire/weak:text-danger group-data-frost/weak:text-info group-data-shock/weak:text-gold group-data-poison/weak:text-success group-data-dark/weak:text-epic",
    ),
    ("BossBar.image", "a boss's picture", "rounded-control"),
    (
        "CastBar.icon",
        "the cast's icon glyph",
        "text-stage-fg text-shadow-lift",
    ),
    ("CastBar.image", "the cast's picture", "rounded-control"),
    (
        "CastBar.name",
        "the cast's name",
        "@Type.stage text-stroke-2 @Type.label text-sm",
    ),
    (
        "CastBar.clock",
        "the clock glyph by the time",
        "text-stage-muted",
    ),
    (
        "CastBar.time",
        "a cast's time left",
        "@Type.figure @Type.stage text-stroke-2 text-sm",
    ),
    (
        "CastBar.interrupted",
        "the interrupted word",
        "@Type.stage text-stroke-2 @Type.label text-sm text-stage-danger",
    ),
    (
        "Celebration.ink.gold",
        "a gold firework or spark",
        "text-gold",
    ),
    (
        "Celebration.ink.accent",
        "an accent firework or spark",
        "text-hud-accent-ink",
    ),
    ("Celebration.ink.danger", "a red firework", "text-danger"),
    (
        "Celebration.ink.success",
        "a green firework or confetti",
        "text-success",
    ),
    (
        "Celebration.ink.info",
        "a blue firework or confetti",
        "text-info",
    ),
    (
        "Celebration.value",
        "the figure a celebration shows",
        "tabular-nums",
    ),
    ("Celebration.ink.fg", "a plain spark", "text-fg"),
    (
        "CombatLog.tone.damage",
        "a damage line's ink",
        "text-stage-danger",
    ),
    (
        "CombatLog.tone.heal",
        "a heal line's ink",
        "text-stage-success",
    ),
    (
        "CombatLog.tone.crit",
        "a critical line's ink",
        "text-stage-warn",
    ),
    (
        "CombatLog.tone.plain",
        "a plain line's ink",
        "text-stage-muted",
    ),
    (
        "CombatLog.title",
        "the combat feed's small heading",
        "@Type.stage text-stroke-2 @Type.kicker text-hud-accent",
    ),
    (
        "CombatLog.text",
        "a feed line over the scene, inked by its tone",
        "@Type.stage text-stroke-2 text-sm font-semibold leading-snug group-data-tone-damage/line:text-stage-danger group-data-tone-heal/line:text-stage-success group-data-tone-crit/line:text-stage-warn group-data-tone-crit/line:font-bold",
    ),
    (
        "CombatLog.detail",
        "a feed line's figure (42), large and in its tone",
        "@Type.figure @Type.stage text-stroke-2 text-lg group-data-tone-damage/line:text-stage-danger group-data-tone-heal/line:text-stage-success group-data-tone-crit/line:text-stage-warn",
    ),
    (
        "CombatLog.fade",
        "a feed line's ground: a shade fading into the scene, solid at its start",
        "@Surface.scrim",
    ),
    (
        "CombatLog.line",
        "a feed line: how it slides in and fades out",
        "transition duration-base ease-out starting:-translate-x-4 exit:opacity-0",
    ),
    (
        "Combo.label",
        "the combo's caption; turns when broken",
        "group-data-broken/combo:text-stage-danger",
    ),
    (
        "Combo.broken",
        "the combo-broken caption",
        "text-stage-danger animate-shake",
    ),
    (
        "Cooldown.button",
        "a cooldown's button; data-ready: is ready to use",
        "data-ready:animate-nudge",
    ),
    (
        "Crosshair.tick",
        "a hit tick; data-headshot:, data-kill: and data-shieldbreak: by the hit",
        "rounded-capsule bg-stage-fg shadow-edge data-headshot:bg-critical data-headshot:shadow-glow-sm data-headshot:shadow-foe data-kill:bg-critical data-kill:shadow-glow-sm data-kill:shadow-foe data-shieldbreak:bg-ally data-shieldbreak:shadow-glow-sm data-shieldbreak:shadow-ally animate-pop",
    ),
    (
        "Crosshair.arm",
        "a reticle arm; data-aimed: rests on an enemy",
        "rounded-capsule bg-stage-fg shadow-edge data-aimed:bg-foe",
    ),
    (
        "Crosshair.circle",
        "the reticle's ring shape",
        "rounded-full border-regular border-stage-fg shadow-edge data-aimed:border-foe",
    ),
    (
        "Crosshair.reload-track",
        "the reload ring's track",
        "corner-round rounded-full border-thick border-track opacity-muted",
    ),
    (
        "Crosshair.reload-fill",
        "the reload ring's fill",
        "corner-round rounded-full border-thick border-hud-accent",
    ),
    (
        "Crosshair.dot",
        "the reticle's centre dot",
        "rounded-full bg-stage-fg shadow-edge data-aimed:bg-foe",
    ),
    (
        "Flourish.flight",
        "the icon flying to its counter",
        "transition-transform ease-exit",
    ),
    (
        "Flourish.flight-pop",
        "the flying icon's swell as it sets off",
        "starting:scale-swell",
    ),
    (
        "Flourish.flight-icon",
        "the flying icon, fading as it lands",
        "transition-opacity duration-instant starting:opacity-100 opacity-0",
    ),
    (
        "Flourish.counter",
        "the counter a flourish flies to",
        "@Surface.slot",
    ),
    (
        "HeroButton.key",
        "the keycap before a hero button's words",
        "shrink-0",
    ),
    (
        "HeroButton.detail",
        "the short line under a hero button's words (2 actions left)",
        "@Type.label text-xs opacity-quiet",
    ),
    (
        "HeroButton.sheen",
        "the light sweeping a ready hero button",
        "w-1/3 bg-linear-to-r from-transparent via-fx-sheen/45 to-transparent animate-shimmer pointer-events-none",
    ),
    (
        "HeroButton.charge-fill",
        "a hero button's charge fill: how it eases to a new value",
        "h-full @Surface.fill transition-layout duration-base ease-out",
    ),
    (
        "HoldButton.glyph",
        "a hold button's input glyph",
        "text-2xl leading-none",
    ),
    (
        "HoldButton.face",
        "a hold button's face: a big icon disc the hold fills round, above its words",
        "@Surface.well size-xxl rounded-full items-center justify-center",
    ),
    (
        "HoldButton.ring",
        "the hold's track round the icon",
        "corner-round rounded-full border-thick border-outline/70",
    ),
    (
        "HoldButton.ring-fill",
        "the hold filling round the icon, clockwise from the top",
        "corner-round rounded-full border-thick border-accent transition-layout duration-instant ease-out",
    ),
    (
        "HoldButton.wash",
        "the face filling from the bottom as the hold runs",
        "absolute inset-x-0 bottom-0 bg-accent opacity-veil pointer-events-none",
    ),
    (
        "HoldButton.icon",
        "a hold button's big icon",
        "size-icon-xxl text-fg text-shadow-lift",
    ),
    (
        "HoldButton.label",
        "a hold button's words",
        "@Type.label text-xl",
    ),
    (
        "HoldButton.flash",
        "the ring of light that bursts when a hold confirms",
        "rounded-full inset-ring-regular inset-ring-accent animate-ping pointer-events-none",
    ),
    (
        "HoldButton.hint",
        "the line under a hold button saying what holding does: large display type, outlined so it reads over any scene",
        "@Type.label @Type.stage text-base",
    ),
    (
        "HudTimer.root",
        "the timer; data-paused: is paused",
        "data-paused:opacity-muted",
    ),
    (
        "HudTimer.ring-track",
        "the timer ring's track",
        "corner-round rounded-full border-regular border-track",
    ),
    (
        "HudTimer.ring-fill",
        "the timer ring's fill by warning",
        "corner-round rounded-full border-regular border-accent group-data-warn/hudtimer:border-warn group-data-critical/hudtimer:border-danger transition-layout duration-fast ease-out",
    ),
    (
        "HudTimer.time",
        "the timer's figure: warning and critical inks, beating in its last seconds",
        "text-display-md data-warn:text-stage-warn data-critical:text-stage-danger data-paused:animate-pulse",
    ),
    (
        "HudTimer.label",
        "the timer's caption (Round 2), as large as a couch reads it",
        "text-base text-stage-fg",
    ),
    ("Killfeed.root", "the killfeed's ink", ""),
    (
        "Killfeed.ink.self",
        "the player's own name in a kill",
        "text-hud-accent",
    ),
    ("Killfeed.ink.ally", "an ally's name in a kill", "text-ally"),
    ("Killfeed.ink.foe", "an enemy's name in a kill", "text-foe"),
    (
        "Killfeed.ink.neutral",
        "a killer's name with no team",
        "text-stage-fg",
    ),
    (
        "Killfeed.ink.victim",
        "a victim's name with no team",
        "text-stage-muted",
    ),
    (
        "Killfeed.weapon",
        "the weapon or kind glyph in a kill",
        "text-stage-muted",
    ),
    (
        "Killfeed.headshot",
        "a kill's headshot mark",
        "@Type.label @Type.stage text-stroke-2 text-xs text-stage-danger",
    ),
    (
        "ObjectiveList.title",
        "the quest's name",
        "@Type.stage text-stroke-2 font-display text-2xl font-bold leading-tight",
    ),
    (
        "ObjectiveList.distance",
        "the distance badge",
        "@Type.figure @Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "ObjectiveList.text",
        "an objective's line",
        "@Type.stage text-stroke-2 text-base font-semibold leading-snug text-stage-muted group-data-current/objective:text-stage-fg group-data-done/objective:line-through",
    ),
    (
        "ObjectiveList.tag",
        "an objective's tag",
        "@Type.figure @Type.stage text-stroke-2 text-sm text-hud-accent",
    ),
    (
        "OrbMeter.sheen",
        "the orb's top sheen",
        "rounded-full bg-linear-to-b from-sheen to-transparent to-45%",
    ),
    (
        "OrbMeter.shade",
        "the orb's bottom shade",
        "rounded-full bg-linear-to-t from-shade-deep to-transparent to-45%",
    ),
    (
        "OrbMeter.well",
        "the orb's empty well",
        "rounded-full bg-surface",
    ),
    (
        "OrbMeter.depth",
        "the shade over the orb's fill",
        "bg-linear-to-b from-transparent from-35% to-shade-deep",
    ),
    (
        "OrbMeter.rim",
        "the orb's inner rim",
        "rounded-full inset-ring-hairline inset-ring-border",
    ),
    (
        "PickupFeed.item",
        "a pickup line's entrance: it slides in from the side (a transform only, no subtree fade, so a busy feed adds no offscreen layers)",
        "transition-transform duration-base ease-out starting:translate-x-lg",
    ),
    ("PickupFeed.icon", "a pickup's icon glyph", "text-stage-fg"),
    (
        "PickupFeed.name",
        "a pickup's name",
        "@Type.stage text-stroke-2 text-base font-semibold",
    ),
    (
        "PickupFeed.detail",
        "a pickup's detail",
        "@Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "PickupFeed.quantity",
        "a pickup's amount, large; data-down: is a loss",
        "@Type.figure @Type.stage text-stroke-2 text-xl text-stage-success data-down:text-stage-danger",
    ),
    (
        "PickupFeed.note",
        "the feed's empty or loading note",
        "@Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "ProgressRing.fill",
        "a progress ring's arc by tone",
        "border-t-accent group-data-tone-success/ring:border-t-success group-data-tone-warn/ring:border-t-warn group-data-tone-danger/ring:border-t-danger group-data-tone-info/ring:border-t-info",
    ),
    (
        "QtePrompt.state.success",
        "a quick-time prompt's ink once passed",
        "text-stage-success",
    ),
    (
        "QtePrompt.state.failed",
        "a quick-time prompt's ink once failed",
        "text-stage-danger",
    ),
    (
        "QtePrompt.state.waiting",
        "a quick-time prompt's ink while waiting",
        "text-stage-muted",
    ),
    (
        "QtePrompt.root",
        "a quick-time prompt's entrance and its pass and fail beats",
        "transition duration-fast ease-out starting:opacity-0 starting:scale-95 data-state-failed:animate-shake data-state-success:animate-beat",
    ),
    (
        "QtePrompt.label",
        "the prompt's words",
        "@Type.label @Type.stage text-xl",
    ),
    (
        "QtePrompt.key-glyph",
        "the key's glyph on its cap",
        "text-2xl",
    ),
    (
        "QtePrompt.key",
        "the key's words on its cap",
        "@Type.label text-lg font-black",
    ),
    (
        "QtePrompt.mode",
        "how to press it (Hold, Mash)",
        "@Type.kicker text-sm text-stroke-2 text-stroke-outline text-shadow-lift text-hud-accent",
    ),
    (
        "QtePrompt.remaining",
        "the presses left",
        "text-caption font-semibold tabular-nums text-fg-muted",
    ),
    (
        "QtePrompt.result",
        "the pass or fail caption",
        "@Type.label @Type.stage text-base",
    ),
    ("RadialMenu.root", "the radial menu's disc", "rounded-full"),
    ("RadialMenu.clip", "the radial menu's ring", "rounded-full"),
    ("RadialMenu.slice-seat", "a slice's seat", "rounded-full"),
    (
        "RadialMenu.slice",
        "a slice",
        "nine-disc transition duration-instant",
    ),
    ("RadialMenu.slice-shape", "a slice's shape", "rounded-full"),
    (
        "RadialMenu.slice-chosen",
        "the chosen slice's lift",
        "scale-lift",
    ),
    (
        "RadialMenu.item",
        "an item's button; data-chosen: is the chosen one",
        "rounded-full transition duration-instant data-chosen:scale-lift",
    ),
    (
        "RadialMenu.icon",
        "an item's icon",
        "text-fg group-data-chosen/radialitem:text-accent-fill-fg group-data-disabled/radialitem:opacity-dim",
    ),
    (
        "RadialMenu.label",
        "an item's label",
        "@Type.label text-caption @max-xs/radial-menu:text-xs text-fg group-data-chosen/radialitem:text-accent-fill-fg group-data-disabled/radialitem:opacity-dim",
    ),
    (
        "RadialMenu.cost-icon",
        "an item's cost glyph",
        "text-fg group-data-chosen/radialitem:text-accent-fg",
    ),
    ("RadialMenu.cost", "an item's cost", "@Type.figure text-xs"),
    (
        "RadialMenu.cost-ink.short",
        "a cost the player cannot pay",
        "text-danger",
    ),
    (
        "RadialMenu.cost-ink.affordable",
        "a cost the player can pay",
        "text-warn group-data-chosen/radialitem:text-accent-fg",
    ),
    (
        "RadialMenu.hub",
        "the hub in the menu's centre",
        "rounded-full",
    ),
    (
        "RadialMenu.hub-label",
        "the chosen item's name in the hub",
        "@Type.label text-caption @max-xs/radial-menu:text-xs text-fg",
    ),
    (
        "RadialMenu.hub-detail",
        "the chosen item's detail in the hub",
        "text-caption @max-xs/radial-menu:text-xs text-fg-muted",
    ),
    (
        "RadialMeter.root",
        "a radial meter; data-gone: is hidden",
        "data-gone:opacity-0",
    ),
    (
        "StarBar.label",
        "a star bar's label",
        "@Type.stage text-stroke-2 @Type.label text-xs tracking-label text-stage-muted",
    ),
    (
        "StarBar.value",
        "a star bar's figure",
        "@Type.figure @Type.stage text-display-sm group-data-compact/starbar:text-xl",
    ),
    (
        "StarBar.track",
        "the track joining the stars",
        "@Surface.track",
    ),
    (
        "StarBar.fill",
        "the fill along the track",
        "@Surface.fill rounded-none",
    ),
    (
        "StarBar.star",
        "a star's disc",
        "@Surface.slot rounded-full",
    ),
    (
        "StarBar.star.lit",
        "a reached star's edge",
        "@Surface.slot.selected data-lit:animate-beat",
    ),
    (
        "StarBar.star-icon.lit",
        "a reached star's glyph",
        "text-accent",
    ),
    (
        "StarBar.star-icon.unlit",
        "an unreached star's glyph",
        "text-track",
    ),
    ("StatBar.root", "a stat bar's ink", ""),
    (
        "StatusGrid.edge.magic",
        "a magic debuff's edge",
        "inset-ring-regular inset-ring-info",
    ),
    (
        "StatusGrid.edge.curse",
        "a curse's edge",
        "inset-ring-regular inset-ring-epic",
    ),
    (
        "StatusGrid.edge.poison",
        "a poison's edge",
        "inset-ring-regular inset-ring-success",
    ),
    (
        "StatusGrid.edge.disease",
        "a disease's edge",
        "inset-ring-regular inset-ring-warn",
    ),
    (
        "StatusGrid.edge.bleed",
        "a bleed's edge",
        "inset-ring-regular inset-ring-danger",
    ),
    (
        "StatusGrid.edge.debuff",
        "a debuff's edge of no named type",
        "inset-ring-regular inset-ring-danger",
    ),
    ("StatusGrid.edge.buff", "a buff's edge", ""),
    (
        "StatusGrid.tile",
        "an effect tile",
        "@Surface.slot rounded-control bg-radial from-raised-lo to-tile",
    ),
    (
        "StatusGrid.icon",
        "an effect's glyph; pulses while expiring",
        "text-shadow-lift group-data-expiring/statusgrid:animate-pulse",
    ),
    (
        "StatusGrid.sweep",
        "the shade sweeping an effect's time away",
        "nine-tile bg-scrim-heavy",
    ),
    (
        "StatusGrid.more",
        "the tile counting effects not shown",
        "@Surface.slot rounded-control",
    ),
    (
        "StatusGrid.more-count",
        "the count of effects not shown",
        "@Type.figure text-sm",
    ),
    (
        "TouchControls.pad-arm",
        "a d-pad arm's shape",
        "nine-cross-arm bg-transparent",
    ),
    ("TouchControls.pad", "the d-pad's shape", "nine-cross"),
    (
        "TouchControls.pad-arm.up",
        "the up arm while pressed",
        "group-data-dir-up/pad:bg-accent",
    ),
    (
        "TouchControls.pad-arm.right",
        "the right arm while pressed",
        "group-data-dir-right/pad:bg-accent",
    ),
    (
        "TouchControls.pad-arm.down",
        "the down arm while pressed",
        "group-data-dir-down/pad:bg-accent",
    ),
    (
        "TouchControls.pad-arm.left",
        "the left arm while pressed",
        "group-data-dir-left/pad:bg-accent",
    ),
    (
        "TouchControls.pad-rim",
        "the d-pad's rim",
        "nine-cross-rim bg-outline",
    ),
    (
        "VitalsPanel.root",
        "the vitals' ink; data-down: is downed",
        "data-down:opacity-dim",
    ),
    ("VitalsPanel.portrait", "the portrait's ground", "bg-tile"),
    (
        "VitalsPanel.portrait-icon",
        "the portrait's fallback glyph",
        "text-stage-muted",
    ),
    (
        "VitalsPanel.level",
        "the level badge",
        "@Surface.tag @Type.figure text-xs text-accent-ink px-2 py-0.5 shadow-edge inset-ring-accent-border group-data-compact/vitals:text-2xs group-data-compact/vitals:px-1 group-data-compact/vitals:py-0",
    ),
    (
        "VitalsPanel.name",
        "the player's name",
        "@Type.title @Type.stage text-2xl tracking-wide",
    ),
    (
        "VitalsPanel.health",
        "the health figure; turns when low",
        "text-3xl group-data-low/vitals:text-stage-danger",
    ),
    (
        "VitalsPanel.health-max",
        "the health maximum",
        "@Type.figure @Type.stage text-stroke-2 text-base text-stage-muted",
    ),
    (
        "VitalsPanel.mana",
        "the mana figure",
        "@Type.figure @Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "QtePrompt.halo",
        "the ring that closes on the key as time runs out",
        "rounded-capsule border-thick border-accent/70",
    ),
    (
        "QtePrompt.disc",
        "the sunk dish the key sits in",
        "@Surface.well rounded-capsule min-w-24 min-h-24 p-3",
    ),
    (
        "QtePrompt.disc.resolved",
        "the dish once the prompt has its verdict or cannot be answered",
        "opacity-soft",
    ),
    (
        "QtePrompt.hold",
        "the share of a hold already held, swept round the dish",
        "rounded-capsule bg-accent/35",
    ),
    (
        "QtePrompt.ring-track",
        "the countdown ring's sunk track round the dish",
        "nine-capsule-ring bg-outline/80",
    ),
    (
        "QtePrompt.ring",
        "the countdown ring: the time left, gold",
        "nine-capsule-ring bg-accent transition-layout duration-fast ease-out",
    ),
    (
        "QtePrompt.ring.urgent",
        "the countdown ring when time is short",
        "bg-foe",
    ),
    (
        "QtePrompt.ring.success",
        "the ring once the prompt is answered",
        "bg-success",
    ),
    (
        "QtePrompt.ring.failed",
        "the ring once the prompt failed or ran out",
        "bg-danger",
    ),
];
