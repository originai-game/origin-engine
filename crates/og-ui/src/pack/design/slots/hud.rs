//! The in-play HUD: readout grounds, bars, abilities, meters, prompts and feeds.

pub const SLOTS: &[(&str, &str)] = &[
    ("Bar.fill", ""),
    ("Bar.trail", ""),
    (
        "Progress.track",
        "@Surface.meter w-full h-2 overflow-hidden",
    ),
    ("Progress.track.sm", "h-1.5"),
    ("Progress.track.md", "h-2.5"),
    ("Progress.track.lg", "h-4"),
    ("Progress.fill", "@Surface.fill"),
    (
        "Progress.indeterminate",
        "w-2/5 bg-linear-to-r from-transparent via-accent-hi to-transparent animate-shimmer",
    ),
    (
        "TacticalMap.viewport",
        "rounded-control ring-regular ring-stage-fg inset-ring-regular inset-ring-shadow",
    ),
    ("TacticalMap.marker", "ring-hairline ring-shadow"),
    ("Hud.text", "@Type.stage text-stroke-2"),
    ("Hud.plate", "gap-1 px-4 py-2 text-stage-fg"),
    ("Hud.plate.minimal", "px-3 py-1.5"),
    (
        "Hud.plate.tactical",
        "ps-5 pe-10 py-2.5 data-end:ps-10 data-end:pe-5 data-center:px-4",
    ),
    (
        "Hud.plate.ribbon",
        "w-fit gap-x-3 gap-y-0.5 ps-3 pe-10 py-1.5 data-end:ps-10 data-end:pe-3 data-center:px-3",
    ),
    ("Hud.plate.emblem", "gap-x-3 ps-1 pe-2 py-1.5"),
    ("Hud.plate.compact", "gap-0.5 py-1"),
    ("Hud.ground", ""),
    ("Hud.ground.minimal", ""),
    (
        "Hud.ground.tactical",
        "bg-linear-to-r from-stage-surface/70 via-stage-surface/35 to-transparent data-end:bg-linear-to-l data-center:bg-none",
    ),
    (
        "Hud.ground.ribbon",
        "bg-linear-to-r from-stage-surface/70 via-stage-surface/35 to-transparent data-end:bg-linear-to-l data-center:bg-none",
    ),
    ("Hud.ground.emblem", ""),
    ("Hud.accent", "bg-current shadow-edge"),
    (
        "Hud.accent.start",
        "inset-y-0 start-0 w-0.5 group-data-end/hud-plate:start-auto group-data-end/hud-plate:end-0",
    ),
    ("Hud.accent.end", "inset-y-0 end-0 w-0.5"),
    ("Hud.accent.top", "inset-x-6 top-0 h-0.5"),
    (
        "Hud.accent.glow",
        "inset-y-0 start-0 w-0.5 shadow-accent-surface shadow-current group-data-end/hud-plate:start-auto group-data-end/hud-plate:end-0",
    ),
    ("Hud.tone.accent", "text-accent"),
    ("Hud.tone.danger", "text-foe"),
    ("Hud.tone.foe", "text-foe"),
    ("Hud.tone.ally", "text-ally"),
    ("Hud.tone.warn", "text-late"),
    ("Hud.tone.gold", "text-stage-gold"),
    (
        "Hud.tray",
        "flex-row items-end gap-2 w-fit max-w-full px-5 pt-3 pb-2",
    ),
    (
        "Hud.counter",
        "@Type.figure @Type.stage text-display-sm tracking-tight",
    ),
    (
        "Hud.label",
        "@Type.label @Type.stage text-stroke-2 text-sm tracking-label text-stage-muted",
    ),
    (
        "Hud.divider",
        "@Surface.hairline self-stretch h-auto w-px my-0.5 bg-linear-to-b",
    ),
    ("Ability.box", "size-ability"),
    ("Ability.box.ultimate", "size-ultimate"),
    (
        "Ability.frame",
        "@Surface.slot @Frame.slot transition duration-control",
    ),
    (
        "Ability.frame.ultimate",
        "nine-none bg-tex-none @Surface.ring @Frame.ring transition duration-control",
    ),
    ("Ability.frame.ready", "@State.selected"),
    ("Ability.frame.disabled", "grayscale"),
    (
        "Ability.face",
        "inset-0 rounded-block overflow-hidden bg-radial from-layer-2 to-tile inset-shadow-sunk",
    ),
    (
        "Ability.face.ultimate",
        "inset-1/8 rounded-full shadow-edge",
    ),
    ("Ability.ring", "@Surface.meter corner-round rounded-full"),
    (
        "Ability.ring.ready",
        "shadow-accent-surface animate-breathe",
    ),
    (
        "Ability.ring.fill",
        "corner-round rounded-full bg-linear-to-b from-accent-hi to-accent-lo",
    ),
    ("Ability.sweep", "nine-tile bg-scrim-heavy"),
    ("Ability.sweep.ultimate", "corner-round rounded-full"),
    (
        "Ability.count",
        "@Type.figure @Type.stage text-3xl phone:text-xl",
    ),
    (
        "Ability.chip.ult",
        "@Type.figure @Type.stage text-stroke-2 text-sm",
    ),
    (
        "Ability.chip.ready",
        "@Type.label @Type.stage text-stroke-2 text-xs text-accent",
    ),
    (
        "Ability.chip.key",
        "rounded-control bg-well/90 text-fg shadow-edge inset-ring-hairline inset-ring-border font-mono font-bold py-0 px-1.5 text-xs leading-normal text-center",
    ),
    ("Ability.icon", "size-3/5 text-shadow-lift"),
    ("Ability.icon.disabled", "opacity-dim"),
    (
        "Ability.tint",
        "bg-linear-to-t from-danger/60 to-transparent",
    ),
    (
        "Ability.slash",
        "w-11/10 h-1.25 bg-danger rounded-capsule -rotate-45",
    ),
    ("Ability.pip", "@Surface.mark size-1.5 bg-track"),
    ("Ability.pip.on", "bg-accent"),
    (
        "Ability.chip.cost",
        "@Type.figure @Type.stage text-stroke-2 text-xs",
    ),
    (
        "Ability.chip.short",
        "@Type.figure @Type.stage text-stroke-2 text-xs text-stage-danger",
    ),
    (
        "Ability.chip.count",
        "@Type.figure @Type.stage text-stroke-2 text-base",
    ),
    ("Bar.frame", "@Surface.meter @Frame.bar h-4 overflow-hidden"),
    ("Bar.frame.thick", "h-6 data-compact:h-5"),
    (
        "Bar.frame.low",
        "ring-critical shadow-accent-surface shadow-critical animate-pulse",
    ),
    (
        "Bar.tone",
        "bg-linear-to-b from-material-control to-transparent to-45% bg-health",
    ),
    ("Bar.tone.mana", "bg-mana"),
    ("Bar.tone.stamina", "bg-gold-fill"),
    ("Bar.tone.shield", "bg-ally"),
    ("Bar.tone.xp", "bg-xp"),
    (
        "Bar.tone.boss",
        "bg-linear-to-b from-material-control to-transparent to-45% bg-critical",
    ),
    ("Bar.tone.low", "bg-critical"),
    ("Bar.tone.invulnerable", "bg-none bg-fg-subtle"),
    ("Bar.ghost", "bg-stage-fg"),
    ("Bar.tick", "w-0.5 bg-shadow/70"),
    (
        "Bar.value",
        "@Type.figure @Type.stage text-stroke-2 text-xs px-1.5",
    ),
    ("Bar.size", "w-full max-w-pane-sm"),
    ("Ring.box", "size-20"),
    ("Ring.track", "@Surface.well rounded-full"),
    (
        "Ring.rest",
        "corner-round rounded-full border-thick border-fg-subtle opacity-muted",
    ),
    (
        "Ring.fill",
        "corner-round rounded-full border-thick border-accent transition-layout duration-slow ease-out",
    ),
    ("Ring.fill.success", "border-success"),
    ("Ring.fill.warn", "border-warn"),
    ("Ring.fill.danger", "border-danger"),
    ("Ring.fill.info", "border-info"),
    (
        "Ring.spin",
        "rounded-full border-thick border-border animate-spin",
    ),
    (
        "Ring.label",
        "@Type.figure @Type.stage text-stroke-2 text-lg",
    ),
    ("Orb.box", "size-28"),
    (
        "Orb.rim",
        "rounded-full bg-linear-to-b from-edge-hi via-thumb to-edge-lo shadow-plate",
    ),
    (
        "Orb.well",
        "inset-2.25 rounded-full overflow-hidden bg-boon-fg inset-shadow-sunk",
    ),
    ("Orb.well.mana", "bg-layer-1"),
    ("Orb.fill", "border-t border-t-boon bg-health"),
    ("Orb.fill.mana", "border-t-mana bg-mana"),
    ("Orb.glass", "rounded-full bg-material-control"),
    ("Orb.value", "@Type.figure @Type.stage text-display-sm"),
    (
        "Orb.label",
        "@Type.stage text-stroke-2 @Type.label text-xs tracking-label",
    ),
    ("Radial.box", "size-16"),
    (
        "Radial.track",
        "rounded-full border border-border ring ring-scrim bg-track",
    ),
    (
        "Radial.fill",
        "corner-round rounded-full border-thick border-success transition-layout duration-fast ease-out",
    ),
    ("Radial.fill.exhausted", "border-foe"),
    (
        "Radial.sheen",
        "rounded-full bg-linear-to-b from-material-control to-transparent to-42%",
    ),
    ("Radial.disc", "@Surface.plate rounded-full"),
    (
        "Radial.slice",
        "@Surface.ring corner-round transition duration-instant hover:brightness-125",
    ),
    ("Radial.slice.active", "bg-accent text-accent-fg"),
    ("Radial.center", "@Surface.well rounded-full"),
    (
        "Boss.phase",
        "@Surface.mark size-dot-lg bg-stage-fg data-passed:bg-track",
    ),
    (
        "Boss.status",
        "@Type.label @Type.stage text-stroke-2 text-xs tracking-label text-stage-muted",
    ),
    (
        "Boss.figure",
        "@Type.figure @Type.stage text-stroke-2 text-lg phone:text-base",
    ),
    (
        "Damage.number",
        "@Type.figure @Type.stage text-6xl text-stroke-4 data-heavy:text-8xl",
    ),
    (
        "Damage.number.crit",
        "text-display-2xl text-stroke-5 -rotate-6 data-heavy:text-display-2xl",
    ),
    ("Damage.number.heal", "text-5xl"),
    ("Damage.number.shield", "text-5xl"),
    ("Damage.number.weak", "text-7xl"),
    ("Damage.number.miss", "text-4xl text-stage-muted"),
    (
        "Damage.fill",
        "bg-clip-text bg-linear-to-b from-white from-35% to-stage-muted",
    ),
    (
        "Damage.fill.crit",
        "from-gold-hi from-25% via-stage-gold to-stage-warn",
    ),
    (
        "Damage.fill.heal",
        "from-success-hi from-25% to-stage-success",
    ),
    ("Damage.fill.shield", "from-info-hi from-25% to-stage-info"),
    ("Damage.fill.weak", "from-warn-hi from-25% to-stage-danger"),
    ("Damage.fill.miss", "bg-none"),
    ("Damage.throw", ""),
    ("Damage.throw.up", "animate-toss"),
    ("Damage.throw.left", "animate-toss-left"),
    ("Damage.throw.right", "animate-toss-right"),
    ("Damage.throw.crit", "animate-[toss_1400ms]"),
    ("Damage.throw.miss", "animate-float"),
    ("Damage.burst", "size-0"),
    ("Damage.burst.normal", "text-stage-fg effect-hit-normal"),
    ("Damage.burst.crit", "text-stage-gold effect-hit-crit"),
    ("Damage.burst.heal", "text-stage-success effect-hit-heal"),
    ("Damage.burst.shield", "text-stage-info effect-hit-shield"),
    ("Damage.burst.weak", "text-stage-warn effect-hit-weak"),
    (
        "Collect.token",
        "@Type.figure @Type.stage text-2xl text-stroke-2 text-stage-gold animate-pop",
    ),
    ("Collect.icon", "size-icon-xl"),
    ("Collect.trail", "size-0 text-stage-gold effect-trail"),
    (
        "Collect.land",
        "size-0 text-stage-gold effect-flourish-glints",
    ),
    ("Hit.ring", "size-7xl phone:size-5xl"),
    (
        "Hit.arc",
        "corner-round rounded-full border-arc border-foe transition duration-arc exit:opacity-0",
    ),
    ("Hit.arc.shield", "border-ally"),
    ("Hit.arc.critical", "border-arc-lg border-critical"),
    (
        "Hit.vignette",
        "bg-radial from-transparent from-45% to-danger/70 opacity-0 transition-opacity duration-hit ease-out starting:opacity-flash",
    ),
    (
        "Hit.vignette.critical",
        "bg-radial from-transparent from-40% via-danger/20 via-70% to-danger/75",
    ),
    ("Combo.plate", "gap-y-1"),
    (
        "Combo.count",
        "@Type.figure @Type.stage italic text-display-xl group-data-compact/hud-plate:text-display-sm group-data-active/combo:text-accent group-data-broken/combo:text-stage-danger group-data-idle/combo:text-stage-muted",
    ),
    (
        "Combo.multiplier",
        "@Type.figure @Type.stage text-stroke-2 italic text-2xl text-accent group-data-broken/combo:text-stage-muted group-data-idle/combo:text-stage-muted",
    ),
    (
        "Feed.row",
        "gap-x-2 transition duration-base ease-out starting:translate-x-4 exit:opacity-0",
    ),
    ("Feed.name", "@Type.stage text-stroke-2 text-base font-bold"),
    (
        "Feed.weapon",
        "shrink-[4] @Type.stage text-stroke-2 text-sm font-semibold text-stage-muted",
    ),
    ("Feed.plate", "gap-y-1.5"),
    ("Touch.zone", "w-1/2 h-4/5"),
    (
        "Touch.rest",
        "left-xl bottom-lg phone-portrait:left-md phone-portrait:bottom-xxl",
    ),
    (
        "Touch.ring",
        "size-touch-stick phone-portrait:size-touch-stick-sm @Surface.well rounded-full opacity-muted transition duration-fast group-active/stick:opacity-100 group-disabled/stick:opacity-faint",
    ),
    (
        "Touch.ring.look",
        "opacity-0 group-active/stick:opacity-100",
    ),
    (
        "Touch.dead",
        "rounded-full inset-ring-hairline inset-ring-border",
    ),
    (
        "Touch.knob",
        "size-touch-knob phone-portrait:size-touch-knob-sm @Surface.control rounded-full transition duration-fast group-active/stick:scale-lift group-active/stick:@Surface.control.accent",
    ),
    (
        "Touch.pad",
        "size-touch-stick phone-portrait:size-touch-stick-sm bg-layer-2 opacity-quiet active:opacity-100 active:scale-press disabled:opacity-faint",
    ),
    ("Touch.look", "w-1/2 h-full"),
    (
        "Touch.cluster",
        "right-0 bottom-0 pr-xl pb-lg phone-portrait:pr-md phone-portrait:pb-xxl",
    ),
    (
        "Touch.cluster.left-handed",
        "right-auto left-0 pr-0 pl-xl phone-portrait:pl-md",
    ),
    (
        "Touch.hub",
        "size-touch-primary phone-portrait:size-touch-primary-sm",
    ),
    (
        "Touch.arc",
        "orbit-[180,-40] gap-touch-arc phone-portrait:gap-touch-arc-sm",
    ),
    ("Touch.arc.left-handed", "orbit-[0,40]"),
    (
        "Touch.arc-quick",
        "orbit-[160,-42] gap-touch-arc-quick phone-portrait:gap-touch-arc-quick-sm",
    ),
    ("Touch.arc-quick.left-handed", "orbit-[20,42]"),
    (
        "Touch.arc-cancel",
        "orbit-[90,0] gap-touch-arc-cancel phone-portrait:gap-touch-arc-cancel-sm",
    ),
    (
        "Touch.button",
        "size-touch-skill phone-portrait:size-touch-skill-sm rounded-full",
    ),
    (
        "Touch.button.primary",
        "size-touch-primary phone-portrait:size-touch-primary-sm",
    ),
    (
        "Touch.button.quick",
        "size-touch-quick phone-portrait:size-touch-quick-sm",
    ),
    (
        "Touch.face",
        "absolute inset-0 rounded-full transition duration-fast group-active/disc:scale-press group-disabled/disc:opacity-dim",
    ),
    (
        "Touch.art",
        "@Surface.control rounded-full group-active/disc:bg-none group-active/disc:bg-layer-1 group-active/disc:shadow-held",
    ),
    (
        "Touch.art.primary",
        "@State.selected @Surface.control rounded-full",
    ),
    (
        "Touch.icon",
        "size-1/2 text-fg text-shadow-lift group-active/disc:text-accent-ink",
    ),
    ("Touch.icon.cooling", "opacity-dim"),
    ("Touch.sweep", "nine-disc bg-shadow opacity-sweep"),
    (
        "Touch.count",
        "@Type.figure @Type.stage text-title data-compact:text-base",
    ),
    (
        "Touch.charges",
        "@Surface.tag @Type.figure min-w-5 px-1 py-0.5 text-xs text-accent-ink rounded-capsule",
    ),
    (
        "Touch.charge",
        "corner-round rounded-full border-thick border-accent",
    ),
    (
        "Touch.charge.track",
        "corner-round rounded-full border-thick border-shadow/80",
    ),
    (
        "Touch.charge.ready",
        "shadow-accent-surface animate-breathe rounded-full",
    ),
    (
        "Touch.aim",
        "size-touch-aim phone-portrait:size-touch-aim-sm rounded-full bg-accent/10 inset-ring-thin inset-ring-accent/60 opacity-0 transition-opacity duration-fast group-data-aiming/disc:opacity-100 group-data-cancel/disc:bg-danger/10 group-data-cancel/disc:inset-ring-danger/70",
    ),
    (
        "Touch.aim-knob",
        "size-touch-knob-sm @Surface.control @Surface.control.accent rounded-full group-data-cancel/disc:@Surface.control.danger",
    ),
    (
        "Touch.cancel",
        "size-touch-cancel @Surface.control rounded-full text-danger opacity-0 transition duration-fast group-data-aiming/cancel:opacity-100 group-data-cancel/cancel:@Surface.control.danger group-data-cancel/cancel:scale-lift",
    ),
    ("Pips.units", "gap-0.5"),
    ("Pips.pip", "size-6 text-fg-subtle"),
    ("Pips.fill", "text-accent transition-layout duration-base"),
    ("Pips.fill.success", "text-success"),
    ("Pips.fill.warn", "text-warn"),
    ("Pips.fill.info", "text-info"),
    ("Pips.fill.primary", "text-accent"),
    ("Pips.label", "@Type.label text-xs text-fg-muted"),
    ("Hold.button", "min-w-5xl px-8 py-4 gap-y-2.5 active:py-4"),
    (
        "Hold.track",
        "@Surface.meter w-full h-2 shrink-0 overflow-hidden pointer-events-none",
    ),
    ("Hold.fill", "@Surface.fill h-full"),
    (
        "Qte.key",
        "@Surface.key relative shrink-0 min-w-14 h-14 px-4 items-center justify-center",
    ),
    ("Qte.key.urgent", "bg-none bg-warn text-warn-fg"),
    ("Qte.key.success", "bg-none bg-success text-success-fg"),
    ("Qte.key.failure", "bg-none bg-danger text-danger-fg"),
    (
        "Qte.key.expired",
        "bg-none bg-transparent text-danger border-regular border-danger shadow-none",
    ),
    ("Qte.key.waiting", "bg-none bg-info text-info-fg"),
    (
        "Qte.key.disabled",
        "bg-none bg-fill text-fg-muted shadow-none",
    ),
    (
        "Qte.key-track",
        "absolute inset-0 nine-capsule-ring bg-current opacity-veil pointer-events-none",
    ),
    (
        "Qte.key-fill",
        "absolute inset-0 nine-capsule-ring bg-current transition-layout duration-fast ease-out pointer-events-none",
    ),
    ("Ability.chip.charges", "gap-0.5 p-0.5"),
    ("CastBar.frame", "flex-col gap-1.5"),
    (
        "CastBar.track",
        "@Surface.meter @Frame.bar relative h-meter-lg overflow-hidden",
    ),
    (
        "CastBar.fill",
        "@Surface.fill absolute inset-y-0 left-0 rounded-none data-locked:from-stage-fg data-locked:to-stage-muted data-interrupted:from-danger-hi data-interrupted:to-danger-lo",
    ),
    (
        "Hud.touch-band",
        "shrink-0 w-full pointer-coarse:h-touch-clearance",
    ),
    ("Hud.stage", ""),
    ("Hud.zone", ""),
    ("Hud.frame", ""),
    ("Hud.body", ""),
    ("Hud.band", ""),
    ("Hud.dock", ""),
    ("Bar.recoverable", "bg-fg-muted opacity-muted"),
    ("Bar.heal", "bg-success opacity-soft"),
    ("Bar.shield", "h-full bg-info/85"),
    ("Bar.tone.warn", "bg-warn"),
    ("Bar.tone.objective", "bg-gold"),
    ("StatBar.frame", "w-fit max-w-full"),
    ("StatBar.body", "gap-x-2.5"),
    (
        "StatBar.label",
        "@Type.stage text-stroke-2 @Type.label text-sm whitespace-nowrap",
    ),
    (
        "StatBar.value",
        "@Type.figure @Type.stage text-stroke-2 text-2xl @max-sm/stat-bar:text-lg group-data-compact/stat:text-lg group-data-critical/stat:text-stage-danger",
    ),
    ("Vitals.frame", "w-hud-vitals max-w-full"),
    ("Vitals.frame.rpg", ""),
    ("Vitals.frame.shooter", ""),
    (
        "Vitals.portrait",
        "@Surface.ring @Frame.ring @State.selected shadow-plate",
    ),
    ("Vitals.portrait.rpg", "rounded-full"),
    ("Vitals.portrait.shooter", ""),
    ("Vitals.face", ""),
    ("Vitals.face.rpg", "rounded-full"),
    ("Vitals.face.shooter", "rounded-block"),
    (
        "Vitals.bar",
        "@max-sm/vitals:h-meter-lg group-data-compact/vitals:h-meter-lg",
    ),
    (
        "Vitals.figure",
        "@max-sm/vitals:text-base group-data-compact/vitals:text-base",
    ),
    ("Objectives.frame", "w-hud-objectives max-w-full"),
    ("Objectives.frame.quest", ""),
    ("Objectives.frame.shooter", ""),
    ("Objectives.frame.progress", ""),
    ("Objectives.row", ""),
    (
        "Objectives.marker",
        "@Surface.mark size-objective-marker mx-0.5 bg-transparent inset-ring-hairline inset-ring-stage-muted group-data-current/objective:bg-accent group-data-current/objective:inset-ring-0 group-data-done/objective:bg-stage-muted group-data-done/objective:inset-ring-0",
    ),
    ("Objectives.progress", "ms-5 w-auto"),
    (
        "Map.hit",
        "absolute inset-0 min-h-0 p-0 nine-none bg-transparent hover:bg-transparent active:bg-transparent active:scale-100",
    ),
    ("Prompt.root", ""),
    ("Prompt.body", "ps-0.5"),
    (
        "Prompt.hit",
        "absolute inset-0 min-h-0 p-0 nine-none bg-transparent hover:bg-transparent active:bg-transparent active:scale-100",
    ),
    ("RoundHud.bar", "rounded-capsule shadow-edge"),
    ("RoundHud.bar-a", "bg-stage-team1 shadow-stage-team1"),
    ("RoundHud.bar-b", "bg-stage-team2 shadow-stage-team2"),
    (
        "RoundHud.detail",
        "@Type.label @Type.stage text-sm tracking-kicker",
    ),
    (
        "RoundHud.name",
        "@Type.label @Type.stage text-lg group-data-compact/round-hud:text-sm",
    ),
    (
        "RoundHud.outcome",
        "@Type.stage font-display text-8xl @max-reflow/round-hud-body:text-5xl leading-none font-black italic uppercase tracking-xs text-stage-gold bg-linear-to-b from-gold-hi to-stage-gold bg-clip-text data-lost:text-stage-danger data-lost:from-danger-hi data-lost:to-stage-danger data-draw:text-stage-fg data-draw:from-stage-fg data-draw:to-stage-muted",
    ),
    ("RoundHud.outcome-plate", "animate-stamp"),
    (
        "RoundHud.round",
        "@Type.label @Type.stage text-2xl group-data-compact/round-hud:text-base",
    ),
    ("RoundHud.root", "text-stage-fg"),
    (
        "RoundHud.score",
        "@Type.figure @Type.stage text-display-2xl italic @max-reflow/round-hud-body:text-display-sm group-data-compact/round-hud:text-display-sm",
    ),
    ("RoundHud.score-a", "text-stage-team1"),
    ("RoundHud.score-b", "text-stage-team2"),
    (
        "RoundHud.you",
        "@Type.stage @Type.kicker text-sm text-stroke-2 text-accent",
    ),
    (
        "LapHud.best",
        "@Type.figure @Type.stage text-lg text-stage-epic",
    ),
    (
        "LapHud.caption",
        "@Type.label @Type.stage text-xs text-stage-muted text-stroke-2",
    ),
    ("LapHud.current", "@Type.figure @Type.stage text-3xl"),
    (
        "LapHud.gained",
        "@Type.label @Type.stage text-sm text-stage-success text-stroke-2 group-data-trend-down/gained:text-stage-danger",
    ),
    (
        "LapHud.lap",
        "@Type.figure @Type.stage text-xl italic group-data-final/lap:text-accent",
    ),
    ("LapHud.lap-label", "group-data-final/lap:text-accent"),
    (
        "LapHud.laps",
        "@Type.figure @Type.stage text-base text-stage-muted",
    ),
    ("LapHud.last", "@Type.figure @Type.stage text-lg"),
    (
        "LapHud.new-best",
        "@Type.label @Type.stage text-xs text-stage-epic text-stroke-2 animate-pop",
    ),
    (
        "LapHud.position",
        "@Type.figure @Type.stage text-8xl italic group-data-compact/lap-hud:text-5xl",
    ),
    (
        "LapHud.racers",
        "@Type.figure @Type.stage text-xl italic text-stage-muted",
    ),
    ("LapHud.root", "text-stage-fg"),
    ("LapHud.split", "@Type.figure @Type.stage text-lg"),
    (
        "LapHud.trend",
        "rotate-45 border-l-regular border-t-regular border-success group-data-trend-down/gained:border-b-regular group-data-trend-down/gained:border-r-regular group-data-trend-down/gained:border-l-0 group-data-trend-down/gained:border-t-0 group-data-trend-down/gained:border-danger",
    ),
    (
        "VehicleTelemetry.gear",
        "@Surface.slot @Frame.slot @Type.figure text-display-sm group-data-shift/tel:text-danger group-data-shift/tel:border-danger",
    ),
    (
        "VehicleTelemetry.light",
        "rounded-full bg-track shadow-edge group-data-shift/tel:animate-pulse",
    ),
    (
        "VehicleTelemetry.light.amber",
        "data-lit:bg-gold data-lit:shadow-glow-sm data-lit:shadow-gold",
    ),
    (
        "VehicleTelemetry.light.green",
        "data-lit:bg-boon data-lit:shadow-glow-sm data-lit:shadow-boon",
    ),
    (
        "VehicleTelemetry.light.red",
        "data-lit:bg-foe data-lit:shadow-glow-sm data-lit:shadow-foe",
    ),
    (
        "VehicleTelemetry.rev-bar",
        "@Surface.meter rounded-control p-0.5 -skew-x-22",
    ),
    ("VehicleTelemetry.rev.lit", "@Surface.fill rounded-none"),
    (
        "VehicleTelemetry.rev.lit-red",
        "bg-foe shadow-glow-sm shadow-foe",
    ),
    ("VehicleTelemetry.rev.off", "bg-transparent"),
    ("VehicleTelemetry.rev.red", "bg-foe/25"),
    ("VehicleTelemetry.root", "text-stage-fg"),
    (
        "VehicleTelemetry.scale-label",
        "@Type.figure @Type.stage text-xs text-stroke-2 data-red:text-stage-danger",
    ),
    (
        "VehicleTelemetry.scale-tick",
        "bg-stage-fg shadow-edge data-red:bg-foe",
    ),
    (
        "VehicleTelemetry.shift",
        "@Type.label @Type.stage text-base text-stage-danger animate-pulse",
    ),
    (
        "VehicleTelemetry.speed",
        "@Type.figure @Type.stage text-8xl italic group-data-compact/tel:text-5xl",
    ),
    (
        "Judgement.combo",
        "@Type.figure @Type.stage italic text-8xl @max-reflow/judgement-body:text-7xl group-data-compact/judgement:text-7xl leading-flat animate-beat",
    ),
    (
        "Judgement.combo-label",
        "@Type.stage text-stroke-2 @Type.label text-sm tracking-kicker @max-reflow/judgement-body:tracking-label data-broken:text-stage-danger data-broken:tracking-label",
    ),
    ("Judgement.stamp", "animate-stamp"),
    (
        "Judgement.verdict",
        "@Type.stage font-display text-8xl @max-reflow/judgement-body:text-5xl group-data-compact/judgement:text-5xl leading-flat font-bold italic tracking-wide uppercase text-stage-gold bg-linear-to-b from-gold-hi via-stage-gold to-stage-warn bg-clip-text",
    ),
    (
        "Judgement.verdict-grade",
        "data-judgement-great:text-accent data-judgement-great:from-accent-edge-hi data-judgement-great:via-accent data-judgement-great:to-accent data-judgement-good:text-boon data-judgement-good:from-success-hi data-judgement-good:via-boon data-judgement-good:to-boon data-judgement-bad:text-stage-warn data-judgement-bad:from-warn-hi data-judgement-bad:via-stage-warn data-judgement-bad:to-warn-lo data-judgement-miss:text-stage-danger data-judgement-miss:from-stage-fg data-judgement-miss:via-stage-muted data-judgement-miss:to-stage-danger",
    ),
    (
        "Judgement.timing",
        "@Type.stage text-stroke-2 @Type.label text-xs tracking-label data-timing-early:text-stage-info data-timing-late:text-stage-warn",
    ),
    (
        "Judgement.offset",
        "@Type.figure @Type.stage text-stroke-2 text-sm",
    ),
    (
        "LaneKeys.key",
        "@Surface.key rounded-card transition duration-fast data-held:@Surface.control.accent data-held:rounded-card data-held:translate-y-xxs data-held:shadow-slot-selected",
    ),
    (
        "LaneKeys.glyph",
        "@Type.label text-4xl @max-reflow/lane-keys-body:text-2xl group-data-compact/lane-keys:text-2xl leading-flat text-key-fg data-held:text-accent-fg",
    ),
    (
        "LaneKeys.beam",
        "bg-linear-to-t from-accent/60 via-accent/15 to-transparent opacity-0 transition duration-fast group-data-held/lane:opacity-100",
    ),
    (
        "BattleCommands.command",
        "@Surface.slot @Frame.slot transition duration-instant hover:brightness-115 data-selected:@State.selected disabled:opacity-dim",
    ),
    (
        "BattleCommands.icon",
        "text-fg text-shadow-lift group-disabled/cmd:text-fg-subtle",
    ),
    (
        "BattleCommands.label",
        "@Type.label text-lg text-fg text-shadow-lift group-data-selected/cmd:text-accent-ink",
    ),
    (
        "TargetFrame.portrait",
        "@Surface.ring @Frame.ring inset-ring-regular inset-ring-foe",
    ),
    ("TargetFrame.name", "@Type.title @Type.stage text-xl"),
    (
        "TargetFrame.level",
        "@Type.stage text-stroke-2 @Type.kicker text-foe",
    ),
    (
        "TargetFrame.effect-icon",
        "group-data-harm/tone:text-danger group-data-boon/tone:text-success group-data-weak/tone:text-warn group-data-strong/tone:text-info",
    ),
    (
        "TargetFrame.effect-label",
        "@Type.stage text-stroke-2 text-xs font-semibold group-data-harm/tone:text-stage-danger group-data-boon/tone:text-stage-success group-data-weak/tone:text-stage-warn group-data-strong/tone:text-stage-info",
    ),
    ("PartyFrames.frame", ""),
    (
        "PartyFrames.empty",
        "@Type.stage text-stroke-2 text-sm text-stage-muted",
    ),
    (
        "PartyFrames.member",
        "transition duration-control data-selected:@Surface.row.selected data-down:opacity-soft",
    ),
    (
        "PartyFrames.portrait",
        "@Surface.ring @Frame.ring group-data-selected/member:@State.selected",
    ),
    (
        "PartyFrames.portrait-glow",
        "bg-radial from-layer-2 to-tile group-data-down/member:grayscale",
    ),
    (
        "PartyFrames.portrait-icon",
        "text-stage-muted group-data-down/member:text-stage-danger",
    ),
    (
        "PartyFrames.portrait-art",
        "group-data-down/member:opacity-dim group-data-down/member:grayscale",
    ),
    (
        "PartyFrames.level",
        "@Surface.tag @Type.figure text-2xs px-1 py-0.5 shadow-edge group-data-down/member:text-stage-danger",
    ),
    (
        "PartyFrames.name",
        "@Type.stage text-stroke-2 font-display text-lg font-bold leading-none group-data-down/member:text-stage-muted",
    ),
    (
        "PlaceCard.frame",
        "@Surface.window @Frame.window animate-pop",
    ),
    (
        "PlaceCard.band",
        "bg-radial from-layer-3 to-tile border-b border-shadow",
    ),
    ("PlaceCard.band-icon", "opacity-soft"),
    (
        "PlaceCard.picture-shade",
        "bg-linear-to-t from-shadow/70 to-transparent",
    ),
    (
        "PlaceCard.region",
        "@Type.label @Type.stage text-sm text-stroke-2",
    ),
    (
        "PlaceCard.marker",
        "@Surface.control @Surface.control.accent rounded-none rounded-b-card",
    ),
    ("PlaceCard.name", "@Type.title text-4xl leading-tight"),
    ("PlaceCard.level", "@Type.label text-sm text-danger"),
    ("PlaceCard.about", "text-base leading-normal text-fg-muted"),
    (
        "PlaceCard.mark",
        "data-marked:text-accent-ink data-marked:inset-ring-regular data-marked:inset-ring-accent-border",
    ),
    ("PlaceCard.travel", "@Type.label text-base"),
    ("PlaceCard.cost", "ms-1 @Type.figure text-sm text-accent-fg"),
    ("TurnOrder.frame", "text-stage-fg"),
    (
        "TurnOrder.turn",
        "transition duration-fast data-acting:scale-lift data-down:opacity-dim data-down:grayscale",
    ),
    (
        "TurnOrder.portrait-frame",
        "@Surface.ring @Frame.ring border-thick size-xl group-data-acting/turn:@State.selected group-data-acting/turn:rounded-full group-data-acting/turn:size-xxl",
    ),
    ("TurnOrder.portrait", "rounded-full"),
    (
        "TurnOrder.rule",
        "bg-linear-to-r from-transparent to-border-strong",
    ),
    ("TurnOrder.round", "@Type.label @Type.stage text-xl"),
    (
        "TurnOrder.rule-end",
        "bg-linear-to-l from-transparent to-border-strong",
    ),
    ("CommandCard.name", "@Type.label text-base text-fg"),
    (
        "CommandCard.detail",
        "text-caption leading-snug text-fg-muted",
    ),
    ("CommandCard.cost", "@Type.figure text-base"),
    ("CommandCard.cost.affordable", "text-fg"),
    ("CommandCard.cost.unaffordable", "text-danger"),
    (
        "CommandCard.reason",
        "text-caption leading-snug font-semibold text-danger",
    ),
    (
        "ProductionQueue.item",
        "@Surface.slot @Frame.slot transition duration-instant hover:brightness-115 data-state-blocked:border-danger",
    ),
    ("ProductionQueue.tile", "rounded-control"),
    ("ProductionQueue.shade", "bg-danger/20"),
    ("ProductionQueue.progress", "nine-tile bg-shadow/70"),
    ("ProductionQueue.time", "@Type.figure @Type.stage text-sm"),
    ("ProductionQueue.count", "@Type.figure @Type.stage text-xs"),
    ("ProductionQueue.blocked", "text-sm text-danger"),
    ("ProductionQueue.empty", "text-sm text-fg-muted"),
    ("UnitSelection.empty", "@Type.label text-base text-fg-muted"),
    (
        "UnitSelection.portrait-frame",
        "@State.selected rounded-card",
    ),
    (
        "UnitSelection.portrait",
        "rounded-control bg-radial from-layer-3 to-tile",
    ),
    ("UnitSelection.portrait-icon", "text-fg text-shadow-lift"),
    ("UnitSelection.health", "@Surface.meter rounded-control"),
    (
        "UnitSelection.health-fill",
        "bg-success bg-linear-to-b from-material-control to-transparent to-50% group-data-hurt/health:bg-gold group-data-low/health:bg-danger",
    ),
    (
        "UnitSelection.health-value",
        "@Type.figure @Type.stage text-sm",
    ),
    (
        "UnitSelection.health-max",
        "@Type.figure @Type.stage text-sm text-stage-muted",
    ),
    (
        "UnitSelection.name",
        "@Type.title @Type.stage text-3xl leading-tight group-data-compact/dock-strategy-selection:text-xl",
    ),
    (
        "UnitSelection.count",
        "@Type.figure @Type.stage text-xl text-stage-muted group-data-compact/dock-strategy-selection:text-base",
    ),
    (
        "UnitSelection.line",
        "@Type.stage text-sm font-semibold text-stage-muted group-data-compact/dock-strategy-selection:text-xs",
    ),
    (
        "UnitSelection.status",
        "@Type.label @Type.stage text-stroke-2 text-sm text-accent",
    ),
    (
        "UnitSelection.stat",
        "@Type.label @Type.stage text-xs text-stage-muted",
    ),
    (
        "UnitSelection.unit-count",
        "@Type.figure @Type.stage text-xs",
    ),
    ("UnitSelection.unit-health", "@Surface.meter rounded-none"),
    (
        "UnitSelection.unit-health-fill",
        "bg-success group-data-hurt/meter:bg-gold group-data-low/meter:bg-danger",
    ),
    (
        "UnitSelection.more",
        "@Type.figure @Type.stage text-sm text-stage-muted",
    ),
    (
        "Ability.charge",
        "@Surface.mark size-1.5 bg-track data-on:bg-accent",
    ),
    (
        "BossBar.phase-label",
        "@Type.stage text-stroke-2 @Type.kicker text-stage-danger",
    ),
    ("BossBar.meter", "ring-accent-active"),
    ("BossBar.cap", "@Surface.mark.gilt size-4"),
    (
        "BossBar.stagger",
        "@Type.stage text-stroke-2 @Type.kicker text-accent",
    ),
    (
        "BossBar.debuff",
        "@Surface.slot @Frame.slot rounded-control",
    ),
    ("BossBar.debuff-icon", "text-danger"),
    (
        "BossBar.debuff-stacks",
        "@Type.figure @Type.stage text-stroke-2 text-xs",
    ),
    (
        "BossBar.debuff-time",
        "@Type.figure @Type.stage text-stroke-2 text-xs",
    ),
    (
        "ObjectiveList.heading",
        "@Type.stage text-stroke-2 @Type.kicker text-accent",
    ),
    ("ObjectiveList.rule", "@Frame.ornament via-accent"),
    (
        "StatusGrid.stacks",
        "@Type.figure @Type.stage text-stroke-2 text-xs",
    ),
    (
        "StatusGrid.time",
        "@Type.figure @Type.stage text-stroke-2 text-xs data-expiring:text-accent",
    ),
    ("CombatLog.edge", "w-0.5 bg-current shadow-edge"),
    ("TargetFrame.portrait-icon", "text-stage-danger"),
    (
        "TargetFrame.figure",
        "@Type.figure @Type.stage text-stroke-2 text-base",
    ),
    (
        "PartyFrames.buff",
        "@Surface.slot @Frame.slot rounded-control",
    ),
    (
        "PartyFrames.buff-stacks",
        "@Type.figure @Type.stage text-stroke-2 text-xs",
    ),
    (
        "PartyFrames.ult",
        "@Surface.ring data-ready:@State.selected",
    ),
    (
        "PartyFrames.ult-fill",
        "bg-accent/35 data-ready:bg-accent/50",
    ),
    ("PartyFrames.ult-icon", "data-ready:text-accent"),
    ("StatBar.icon", "text-stage-fg text-shadow-lift"),
    ("ProductionQueue.icon", "text-fg text-shadow-lift"),
    ("ProductionQueue.capacity", "@Type.figure text-base"),
    ("ProductionQueue.capacity.open", "text-fg"),
    (
        "ProductionQueue.capacity.full",
        "@Type.label text-sm text-accent-ink",
    ),
    ("ProductionQueue.state", "@Type.label text-sm"),
    ("ProductionQueue.state.paused", "text-accent-ink"),
    ("ProductionQueue.state.blocked", "text-danger"),
    (
        "ProductionQueue.meter",
        "@Surface.meter h-1.5 w-full overflow-hidden",
    ),
    (
        "ProductionQueue.meter-fill",
        "@Surface.fill h-full transition-layout duration-base ease-out",
    ),
    ("ProductionQueue.meter-fill.blocked", "bg-none bg-danger"),
    (
        "ProductionQueue.free",
        "@Surface.slot @Frame.slot opacity-muted",
    ),
    ("CommandCard.info", "@Surface.well p-3"),
    ("CommandCard.timing", "@Type.label text-xs text-fg-muted"),
    ("CommandCard.timing.ready", "text-accent-ink"),
    (
        "Judgement.mark",
        "@Type.stage text-stroke-2 @Type.kicker text-sm text-accent",
    ),
    ("Judgement.diamond", "@Surface.mark size-2"),
    (
        "UnitSelection.stat-value",
        "@Type.figure @Type.stage text-base",
    ),
    (
        "UnitSelection.unit",
        "@Surface.slot @Frame.slot transition duration-instant hover:brightness-115",
    ),
    ("UnitSelection.unit.focused", "@State.selected"),
    ("UnitSelection.unit-icon", "text-fg text-shadow-lift"),
    ("LapHud.split.ahead", "text-stage-success"),
    ("LapHud.split.behind", "text-stage-danger"),
    ("LapHud.split.even", "text-stage-fg"),
    (
        "TurnOrder.portrait-well",
        "rounded-full bg-radial from-layer-3 to-tile group-data-foe/turn:from-danger-surface group-data-ally/turn:from-info-surface",
    ),
    (
        "TurnOrder.icon",
        "text-fg group-data-foe/turn:text-foe-ink group-data-ally/turn:text-ally-ink",
    ),
    (
        "TurnOrder.av",
        "@Type.figure @Type.stage text-sm group-data-acting/turn:text-accent",
    ),
    (
        "TurnOrder.next",
        "@Type.stage @Type.kicker text-xs text-stroke-2 text-accent",
    ),
    ("TurnOrder.next-line", "bg-border-strong"),
];
