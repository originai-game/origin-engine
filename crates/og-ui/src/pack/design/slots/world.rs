//! World markers and maps: nameplates, overhead bars, waypoints, compasses, minimaps, loot labels and speech bubbles.

pub const SLOTS: &[(&str, &str)] = &[
    (
        "Compass.heading",
        "@Type.figure @Type.stage text-base text-stroke-2",
    ),
    (
        "Compass.ground",
        "bg-linear-to-r from-transparent via-stage-surface/55 to-transparent",
    ),
    (
        "Compass.cardinal",
        "@Type.label @Type.stage text-lg font-black text-stroke-2",
    ),
    ("Compass.cardinal.north", "text-accent"),
    (
        "Compass.intercardinal",
        "@Type.label @Type.stage text-xs text-stage-muted text-stroke-2",
    ),
    ("Compass.tick", "bg-stage-fg/70 shadow-edge"),
    ("Compass.tick-major", "bg-stage-fg shadow-edge"),
    (
        "Compass.needle",
        "bg-linear-to-b from-accent to-transparent",
    ),
    ("Compass.pip", "@Surface.mark bg-stage-fg"),
    ("Compass.pip.objective", "bg-accent"),
    ("Compass.pip.ping", "bg-accent-hi"),
    ("Compass.pip.enemy", "bg-foe"),
    ("Compass.pip.ally", "bg-ally"),
    ("Compass.pip.loot", "bg-epic"),
    ("Compass.icon", "text-stage-fg text-shadow-lift"),
    ("Compass.icon.objective", "text-accent-ink"),
    ("Compass.icon.ping", "text-accent-hi"),
    ("Compass.icon.enemy", "text-foe-ink"),
    ("Compass.icon.ally", "text-ally-ink"),
    ("Compass.icon.loot", "text-epic"),
    (
        "Compass.above",
        "rotate-45 border-l-regular border-t-regular border-stage-fg",
    ),
    (
        "Compass.below",
        "rotate-45 border-r-regular border-b-regular border-stage-fg",
    ),
    (
        "Compass.distance",
        "@Type.figure @Type.stage text-xs text-stroke-2",
    ),
    ("InteractionPrompt.root", "animate-pop"),
    (
        "LootLabel.chip",
        "text-base leading-tight animate-pop rounded-control bg-linear-to-r from-stage-surface/60 via-stage-surface/35 to-stage-surface/0 hover:scale-lift data-hovered:scale-lift data-hovered:from-stage-surface/85",
    ),
    (
        "LootLabel.strip",
        "bg-fg-subtle shadow-edge group-data-uncommon:bg-uncommon group-data-rare:bg-rare group-data-epic:bg-epic group-data-legendary:bg-gold group-data-mythic:bg-mythic",
    ),
    ("LootLabel.key", "text-xl leading-none"),
    ("LootLabel.count", "@Type.figure @Type.stage text-lg"),
    (
        "LootLabel.tier",
        "@Surface.mark bg-fg-subtle data-rarity-uncommon:bg-uncommon data-rarity-rare:bg-rare data-rarity-epic:bg-epic data-rarity-legendary:bg-gold data-rarity-mythic:bg-mythic",
    ),
    (
        "LootLabel.name",
        "@Type.label @Type.stage text-xl text-stage-fg group-data-uncommon:text-stage-uncommon group-data-rare:text-stage-rare group-data-epic:text-stage-epic group-data-legendary:text-stage-gold group-data-mythic:text-stage-mythic",
    ),
    (
        "LootLabel.shimmer",
        "bg-linear-to-r from-transparent via-gold-hi/20 to-transparent animate-shimmer",
    ),
    (
        "LootLabel.beam",
        "bg-linear-to-t from-fx-rare/45 via-fx-rare/12 to-transparent group-data-epic:from-fx-epic/50 group-data-epic:via-fx-epic/15 group-data-legendary:from-fx-legendary/60 group-data-legendary:via-fx-legendary/18 group-data-mythic:from-fx-mythic/60 group-data-mythic:via-fx-mythic/18",
    ),
    (
        "Map.bezel",
        "@Surface.plate @Frame.card p-1.25 shadow-plate",
    ),
    (
        "Map.bezel.round",
        "@Surface.ring @Frame.ring p-1.25 rounded-full shadow-plate",
    ),
    ("Map.shape", "rounded-card"),
    ("Map.shape.round", "rounded-full"),
    ("Map.glass", "@Surface.well"),
    ("Map.grid", "bg-border-muted/55"),
    ("Map.track-edge", "stroke-well stroke-14"),
    ("Map.track", "stroke-border-strong stroke-4"),
    ("Map.driven", "stroke-accent stroke-4"),
    ("Map.pin", "data-edge:opacity-soft"),
    (
        "Map.glyph",
        "rounded-full bg-stage-fg ring-regular ring-shadow data-ally:bg-ally-ink data-own:bg-accent data-foe:rounded-none data-foe:rotate-45 data-foe:bg-foe data-boss:rounded-none data-boss:rotate-45 data-boss:bg-foe data-boss:shadow-glow-sm data-boss:shadow-foe data-objective:rounded-none data-objective:rotate-45 data-objective:bg-accent data-loot:rounded-none data-loot:rotate-45 data-loot:bg-epic data-poi:bg-ally-ink data-neutral:rounded-none data-neutral:rotate-45 data-neutral:bg-warn data-base:rounded-control data-player:rounded-none data-player:rotate-45 data-player:bg-accent data-ping:bg-transparent data-ping:ring-0 data-ping:inset-ring-regular data-ping:inset-ring-warn data-ping:animate-ping data-alert:bg-transparent data-alert:ring-0 data-alert:inset-ring-regular data-alert:inset-ring-foe data-alert:animate-ping data-car:bg-material-control data-arrow:rounded-none data-arrow:bg-transparent data-arrow:ring-0 data-arrow:border-x-pointer-side data-arrow:border-b-pointer data-arrow:border-x-transparent data-arrow:border-b-accent data-start:rounded-none data-start:ring-0",
    ),
    ("Map.bearing", "rounded-capsule bg-stage-fg shadow-edge"),
    ("Map.elevation", "stroke-stage-fg stroke-2"),
    (
        "Map.sweep",
        "-bg-conic-32 from-material-control to-transparent to-18%",
    ),
    ("Map.range", "rounded-full border border-border"),
    ("Map.cone", "-bg-conic-30 from-accent to-transparent to-17%"),
    ("Map.player", "stroke-accent stroke-2"),
    (
        "Map.vignette",
        "rounded-full bg-radial from-transparent from-50% to-scrim to-72%",
    ),
    (
        "Map.glare",
        "bg-linear-to-b from-material-control to-transparent to-30% inset-ring-hairline inset-ring-shadow",
    ),
    (
        "Map.north-badge",
        "@Type.label @Type.stage text-base text-stroke-2 text-accent",
    ),
    (
        "Map.zone",
        "@Type.label @Type.stage text-sm text-stroke-2 @sm/map:text-base",
    ),
    (
        "Map.detail",
        "@Type.figure @Type.stage text-sm text-stroke-2 text-stage-muted",
    ),
    ("Minimap.dot", "bg-fg"),
    ("Minimap.dot.info", "bg-info"),
    ("Minimap.dot.success", "bg-success"),
    ("Minimap.dot.warn", "bg-warn"),
    ("Minimap.dot.danger", "bg-foe"),
    ("Minimap.dot.accent", "bg-accent"),
    ("Nameplate.root", "leading-tight"),
    (
        "Nameplate.level",
        "@Type.figure @Type.stage text-lg text-stroke-2 group-data-elite:text-accent group-data-dead:text-stage-muted",
    ),
    (
        "Nameplate.name",
        "@Type.label @Type.stage text-2xl text-stage-warn group-data-reaction-hostile:text-foe group-data-reaction-friendly:text-ally group-data-reaction-player:text-accent group-data-boss:text-3xl group-data-boss:font-black group-data-targeted:text-stage-fg group-data-dead:text-stage-muted",
    ),
    (
        "Nameplate.title",
        "@Type.stage text-base font-semibold leading-tight text-stage-muted text-stroke-2",
    ),
    (
        "Nameplate.lootable",
        "@Type.stage @Type.kicker text-base text-stroke-2 animate-pulse text-accent",
    ),
    ("Nameplate.health", ""),
    ("Nameplate.health.elite", "ring-regular ring-accent-border"),
    (
        "Nameplate.health.targeted",
        "ring-regular ring-stage-fg shadow-edge",
    ),
    (
        "Nameplate.health.targeted-elite",
        "ring-regular ring-accent shadow-slot-selected",
    ),
    (
        "Nameplate.low",
        "rounded-control shadow-accent-surface shadow-foe ring ring-foe animate-pulse",
    ),
    (
        "Nameplate.percent",
        "@Type.figure @Type.stage text-base italic text-stroke-2 group-data-low:text-stage-danger",
    ),
    (
        "Nameplate.cast",
        "@Type.label @Type.stage text-base leading-tight text-stroke-2 text-stage-warn group-data-state-locked/cast:text-stage-muted group-data-state-interrupted/cast:text-stage-fg",
    ),
    ("Nameplate.cast-time", "@Type.figure text-stage-fg"),
    (
        "Nameplate.cast-track",
        "@Surface.meter rounded-control ring-regular ring-thumb group-data-state-interrupted/cast:ring-foe group-data-state-interrupted/cast:shadow-accent-surface group-data-state-interrupted/cast:shadow-foe",
    ),
    (
        "Nameplate.cast-fill",
        "rounded-none bg-linear-to-b from-warn to-warn/70 group-data-state-locked/cast:from-stage-fg group-data-state-locked/cast:to-stage-muted group-data-state-interrupted/cast:bg-none group-data-state-interrupted/cast:bg-danger",
    ),
    ("OverheadBars.trail", "rounded-none"),
    (
        "OverheadBars.health",
        "rounded-none bg-linear-to-b from-material-control to-transparent to-45% bg-success data-ally:bg-info data-enemy:bg-danger data-neutral:bg-warn",
    ),
    ("OverheadBars.resource", "rounded-none bg-mana"),
    ("Prompt.ink", "text-stage-fg data-disabled:opacity-dim"),
    ("Prompt.hold-track", "rounded-full bg-shadow/70"),
    (
        "Prompt.hold-fill",
        "corner-round rounded-full border-thick border-accent transition-layout duration-fast ease-out",
    ),
    (
        "Prompt.verb",
        "@Type.label @Type.stage text-xl @sm/prompt:text-2xl group-data-pressed/prompt:text-accent",
    ),
    (
        "Prompt.reason",
        "@Type.stage text-xs font-semibold text-stage-danger text-stroke-2",
    ),
    ("SpeechBubble.root", "animate-pop"),
    (
        "SpeechBubble.plate",
        "@Surface.plate text-reading leading-snug group-data-shout:ring-regular group-data-shout:ring-warn",
    ),
    (
        "SpeechBubble.speaker",
        "@Type.label text-sm text-ally-ink group-data-reaction-hostile:text-foe-ink group-data-reaction-neutral:text-warn group-data-reaction-player:text-accent-ink",
    ),
    ("SpeechBubble.line", "group-data-shout:font-bold"),
    (
        "SpeechBubble.tail",
        "rotate-45 bg-layer-2 border-r-regular border-b-regular border-shadow shadow-edge group-data-shout:border-warn",
    ),
    (
        "Waypoint.above",
        "rotate-45 border-l-thick border-t-thick border-stage-fg",
    ),
    (
        "Waypoint.below",
        "rotate-45 border-r-thick border-b-thick border-stage-fg",
    ),
    (
        "Waypoint.chevron-left",
        "rotate-45 border-l-thick border-b-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.chevron-up",
        "rotate-45 border-l-thick border-t-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.chevron-down",
        "rotate-45 border-r-thick border-b-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.chevron-right",
        "rotate-45 border-r-thick border-t-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.ripple",
        "rotate-45 rounded-control bg-info opacity-soft animate-ping scale-75",
    ),
    (
        "Waypoint.marker",
        "@Surface.mark rounded-control bg-linear-to-b from-accent-hi to-accent-lo group-data-danger:from-danger-hi group-data-danger:to-danger-lo group-data-ally:from-success-hi group-data-ally:to-success group-data-loot:from-epic-hi group-data-loot:to-epic group-data-ping:from-info-hi group-data-ping:to-info group-data-near:shadow-glow-sm scale-75",
    ),
    ("Waypoint.core", "@Surface.well rounded-control"),
    ("Waypoint.icon", "text-stage-fg text-shadow-lift"),
    (
        "Waypoint.tip",
        "@Surface.mark group-data-danger:bg-danger group-data-ally:bg-success group-data-loot:bg-epic group-data-ping:bg-info",
    ),
    ("Waypoint.label", "@Type.label @Type.stage text-lg"),
    ("Waypoint.figure", "@Type.figure @Type.stage text-2xl"),
    (
        "Waypoint.units",
        "@Type.label @Type.stage text-sm text-stage-muted",
    ),
    ("LockOn.reticle", "animate-pop"),
    ("LockOn.bracket", "rounded-capsule bg-accent shadow-edge"),
    (
        "LockOn.ring",
        "rounded-full border-regular border-accent/70",
    ),
    ("LockOn.core", "@Surface.mark animate-pulse"),
    (
        "LockOn.level",
        "@Type.label @Type.stage text-sm text-foe text-stroke-2",
    ),
    ("LockOn.name", "@Type.label @Type.stage text-xl"),
    ("LockOn.track", "@Surface.meter rounded-control"),
    ("LockOn.fill", "bg-linear-to-b from-danger-hi to-foe"),
    (
        "WorldMap.legend-player",
        "rounded-full bg-accent shadow-edge",
    ),
    ("WorldMap.legend-danger", "stroke-danger"),
    (
        "WorldMap.legend-waypoint",
        "rounded-full border-thick border-info shadow-edge",
    ),
    (
        "WorldMap.marker",
        "disabled:opacity-100 disabled:shadow-none",
    ),
    (
        "WorldMap.selection",
        "rounded-full ring-regular ring-accent shadow-slot-selected",
    ),
    (
        "WorldMap.player",
        "rounded-full bg-linear-to-b from-accent-hi to-accent-lo shadow-edge ring-regular ring-shadow",
    ),
    ("WorldMap.player-arrow", "rotate-35 stroke-accent-fg"),
    (
        "WorldMap.quest",
        "@Surface.mark bg-linear-to-b from-accent-hi to-accent-lo",
    ),
    ("WorldMap.quest-bang", "bg-accent-fg"),
    ("WorldMap.quest-dot", "bg-accent-fg"),
    ("WorldMap.danger", "stroke-3 stroke-danger"),
    ("WorldMap.danger-bang", "bg-foe-fg"),
    ("WorldMap.danger-dot", "bg-foe-fg"),
    ("WorldMap.waypoint", "rounded-full bg-info shadow-edge"),
    (
        "WorldMap.waypoint-core",
        "@Surface.well rounded-full shadow-none",
    ),
    (
        "WorldMap.label",
        "@Type.label @Type.stage text-base text-stroke-2 group-data-selected/marker:text-xl group-data-selected/marker:text-accent",
    ),
    ("WorldMap.here-mark", "rounded-full bg-accent shadow-edge"),
    (
        "WorldMap.here",
        "@Type.label @Type.stage text-base text-stroke-2",
    ),
    ("WorldMap.legend", "@Type.label text-sm"),
    (
        "WorldMap.legend-label",
        "@Type.label text-sm @max-reflow/world-map-body:text-xs",
    ),
    (
        "TacticalMap.bezel",
        "rounded-card overflow-hidden bg-linear-to-b from-border-strong via-border-muted to-border shadow-edge",
    ),
    (
        "Prompt.name",
        "@Type.label @Type.stage text-sm text-stage-muted text-stroke-2",
    ),
    (
        "Prompt.key-lit",
        "bg-none bg-accent text-accent-fg shadow-accent-surface",
    ),
    ("Prompt.key-off", "grayscale brightness-75"),
    ("LockOn.caption", "px-1"),
    (
        "LootLabel.crest",
        "@Surface.mark bg-fx-common group-data-uncommon:bg-fx-uncommon group-data-rare:bg-fx-rare group-data-epic:bg-fx-epic group-data-legendary:bg-fx-legendary group-data-mythic:bg-fx-mythic group-data-legendary:shadow-glow-sm group-data-mythic:shadow-glow-sm",
    ),
    (
        "LootLabel.icon",
        "text-stage-fg text-shadow-lift group-data-uncommon:text-uncommon group-data-rare:text-rare group-data-epic:text-epic group-data-legendary:text-gold group-data-mythic:text-mythic",
    ),
    (
        "LootLabel.beam-core",
        "bg-linear-to-t from-fx-spark via-fx-rare/75 to-transparent group-data-epic:via-fx-epic/80 group-data-legendary:via-fx-legendary/85 group-data-mythic:via-fx-mythic/85",
    ),
    (
        "LootLabel.ground",
        "rounded-full border-hairline border-fx-rare/70 bg-fx-rare/18 group-data-epic:border-fx-epic/75 group-data-epic:bg-fx-epic/20 group-data-epic:shadow-glow-sm group-data-epic:shadow-xp group-data-legendary:border-fx-legendary/80 group-data-legendary:bg-fx-legendary/25 group-data-legendary:shadow-glow-sm group-data-legendary:shadow-gold group-data-mythic:border-fx-mythic/80 group-data-mythic:bg-fx-mythic/25 group-data-mythic:shadow-glow-sm group-data-mythic:shadow-mythic",
    ),
    ("LootLabel.spark", "rounded-full bg-fx-spark/90"),
    ("Nameplate.boss", "text-accent-ink text-shadow-lift"),
    ("Nameplate.icon", "text-stage-fg text-shadow-lift"),
    (
        "Map.ground",
        "@Surface.well rounded-none shadow-none bg-well/80",
    ),
    ("Map.axis", "bg-border/65"),
    (
        "Map.cone-beam",
        "rounded-t-capsule bg-linear-to-t from-accent/20 via-accent/8 to-transparent",
    ),
    ("Map.cone-edge", "text-accent/55"),
];
