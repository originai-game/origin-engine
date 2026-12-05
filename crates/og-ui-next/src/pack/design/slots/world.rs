//! World markers and maps: nameplates, overhead bars, waypoints, compasses, minimaps, loot labels and speech bubbles.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Compass.heading",
        "the heading's tag in degrees over a compass strip",
        "@Type.figure @Type.stage text-xl",
    ),
    (
        "Compass.ground",
        "a compass strip's band: smoke fading out to nothing at both ends, lit edges above and below",
        "bg-linear-to-r from-transparent via-stage-surface/30 to-transparent",
    ),
    (
        "Compass.horizon",
        "the line along a compass strip under its ticks",
        "@Surface.rule",
    ),
    (
        "Compass.cardinal",
        "a cardinal letter on a compass strip (N, E, S, W): big, outlined over the scene",
        "@Type.label @Type.stage text-3xl font-black",
    ),
    (
        "Compass.cardinal.north",
        "north's letter, in the HUD's accent",
        "text-hud-accent",
    ),
    (
        "Compass.intercardinal",
        "an intercardinal letter on a compass strip (NE, SE, SW, NW)",
        "@Type.label @Type.stage text-lg text-stage-muted text-stroke-2",
    ),
    (
        "Compass.tick",
        "a compass strip's small tick, each 15 degrees",
        "bg-stage-fg/70 shadow-edge",
    ),
    (
        "Compass.tick-major",
        "a compass strip's tall tick, each 45 degrees",
        "bg-stage-fg shadow-edge",
    ),
    (
        "Compass.needle",
        "the line down from the heading through a compass strip",
        "bg-linear-to-b from-accent to-transparent",
    ),
    (
        "Compass.caret",
        "the diamond under a compass strip's ticks that marks the heading",
        "@Surface.mark",
    ),
    (
        "Compass.pip",
        "a compass point of interest drawn without an icon",
        "@Surface.mark bg-stage-fg",
    ),
    ("Compass.pip.objective", "an objective's pip", "bg-accent"),
    ("Compass.pip.ping", "a ping's pip", "bg-accent-hi"),
    ("Compass.pip.enemy", "an enemy's pip", "bg-foe"),
    ("Compass.pip.ally", "an ally's pip", "bg-ally"),
    ("Compass.pip.loot", "loot's pip", "bg-epic"),
    (
        "Compass.icon",
        "a compass point of interest's icon, outlined over the band",
        "text-fg text-shadow-lift",
    ),
    (
        "Compass.icon.objective",
        "an objective's icon",
        "text-accent-ink",
    ),
    ("Compass.icon.ping", "a ping's icon", "text-accent-hi"),
    ("Compass.icon.enemy", "an enemy's icon", "text-foe-ink"),
    ("Compass.icon.ally", "an ally's icon", "text-ally-ink"),
    ("Compass.icon.loot", "loot's icon", "text-epic"),
    (
        "Compass.above",
        "the chevron over a compass point that is above the player",
        "rotate-45 border-l-regular border-t-regular border-stage-fg",
    ),
    (
        "Compass.below",
        "the chevron under a compass point that is below the player",
        "rotate-45 border-r-regular border-b-regular border-stage-fg",
    ),
    (
        "Compass.distance",
        "a compass point's distance tag",
        "@Type.figure @Type.stage text-sm text-stroke-2",
    ),
    (
        "InteractionPrompt.root",
        "how a world interaction prompt appears",
        "animate-pop",
    ),
    (
        "LootLabel.chip",
        "a loot label's chip: big readable type, the tier's ink and how it lifts when aimed at",
        "text-base leading-tight animate-pop rounded-control bg-linear-to-r from-stage-surface/60 via-stage-surface/35 to-stage-surface/0 hover:scale-lift data-hovered:scale-lift data-hovered:from-stage-surface/85",
    ),
    (
        "LootLabel.strip",
        "the tier's bar down a loot chip's leading edge",
        "bg-fg-subtle shadow-edge group-data-uncommon:bg-uncommon group-data-rare:bg-rare group-data-epic:bg-epic group-data-legendary:bg-gold group-data-mythic:bg-mythic",
    ),
    (
        "LootLabel.key",
        "the pick-up key on an aimed-at loot chip",
        "text-xl leading-none",
    ),
    (
        "LootLabel.count",
        "a loot chip's stack count, or a folded chip's +n",
        "@Type.figure @Type.stage text-lg",
    ),
    (
        "LootLabel.tier",
        "a folded loot chip's dot for one item's tier",
        "@Surface.mark bg-fg-subtle data-rarity-uncommon:bg-uncommon data-rarity-rare:bg-rare data-rarity-epic:bg-epic data-rarity-legendary:bg-gold data-rarity-mythic:bg-mythic",
    ),
    (
        "LootLabel.name",
        "an item's name on its loot chip: large, in its tier's ink, in its own case",
        "@Type.label @Type.stage text-xl text-stage-fg group-data-uncommon:text-stage-uncommon group-data-rare:text-stage-rare group-data-epic:text-stage-epic group-data-legendary:text-stage-gold group-data-mythic:text-stage-mythic",
    ),
    (
        "LootLabel.shimmer",
        "the shimmer across a legendary or mythic loot chip",
        "bg-linear-to-r from-transparent via-gold-hi/20 to-transparent animate-shimmer",
    ),
    (
        "LootLabel.beam",
        "the beam under an epic, legendary or mythic item",
        "bg-linear-to-t from-fx-rare/45 via-fx-rare/12 to-transparent group-data-epic:from-fx-epic/50 group-data-epic:via-fx-epic/15 group-data-legendary:from-fx-legendary/60 group-data-legendary:via-fx-legendary/18 group-data-mythic:from-fx-mythic/60 group-data-mythic:via-fx-mythic/18",
    ),
    (
        "Map.bezel",
        "the ring around a bezelled minimap",
        "bg-linear-to-b from-rim-strong via-rim-soft to-rim shadow-edge",
    ),
    ("Map.shape", "a square map's corners", "rounded-card"),
    ("Map.shape.round", "a round map's shape", "rounded-full"),
    (
        "Map.glass",
        "a map's ground under its art and markers",
        "bg-well shadow-sunk",
    ),
    ("Map.grid", "a line of a map's grid", "bg-rim-soft/55"),
    (
        "Map.track-edge",
        "the dark edge under a racing map's track",
        "stroke-well stroke-14",
    ),
    (
        "Map.track",
        "a racing map's track",
        "stroke-rim-strong stroke-4",
    ),
    (
        "Map.driven",
        "the part of a racing map's track already driven",
        "stroke-accent stroke-4",
    ),
    (
        "Map.pin",
        "a map marker's holder; data-edge: is a marker pinned to the rim",
        "data-edge:opacity-soft",
    ),
    (
        "Map.glyph",
        "a map marker by its kind (data-ally:, data-foe:, data-objective:, data-ping:, data-arrow: …)",
        "rounded-full bg-stage-fg ring-regular ring-outline data-ally:bg-ally-ink data-own:bg-accent data-foe:rounded-none data-foe:rotate-45 data-foe:bg-foe data-boss:rounded-none data-boss:rotate-45 data-boss:bg-foe data-boss:shadow-glow-sm data-boss:shadow-foe data-objective:rounded-none data-objective:rotate-45 data-objective:bg-accent data-loot:rounded-none data-loot:rotate-45 data-loot:bg-epic data-poi:bg-ally-ink data-neutral:rounded-none data-neutral:rotate-45 data-neutral:bg-warn data-base:rounded-control data-player:rounded-none data-player:rotate-45 data-player:bg-accent data-ping:bg-transparent data-ping:ring-0 data-ping:inset-ring-regular data-ping:inset-ring-warn data-ping:animate-ping data-alert:bg-transparent data-alert:ring-0 data-alert:inset-ring-regular data-alert:inset-ring-foe data-alert:animate-ping data-car:bg-sheen data-arrow:rounded-none data-arrow:bg-transparent data-arrow:ring-0 data-arrow:border-x-pointer-side data-arrow:border-b-pointer data-arrow:border-x-transparent data-arrow:border-b-accent data-start:rounded-none data-start:ring-0",
    ),
    (
        "Map.bearing",
        "the tick on a rim-pinned map marker pointing its way",
        "rounded-capsule bg-stage-fg shadow-edge",
    ),
    (
        "Map.elevation",
        "the chevron by a map marker above or below the player",
        "stroke-stage-fg stroke-2",
    ),
    (
        "Map.sweep",
        "a radar map's sweep",
        "-bg-conic-32 from-sheen to-transparent to-18%",
    ),
    (
        "Map.range",
        "a radar map's range ring",
        "rounded-full border border-rim",
    ),
    (
        "Map.cone",
        "the player's view cone on a map",
        "-bg-conic-30 from-accent to-transparent to-17%",
    ),
    (
        "Map.player",
        "the player's arrow at a map's centre",
        "stroke-accent stroke-2",
    ),
    (
        "Map.vignette",
        "the shade toward a round map's rim",
        "rounded-full bg-radial from-transparent from-50% to-shade-deep to-72%",
    ),
    (
        "Map.glare",
        "the glass glare over a map",
        "bg-linear-to-b from-sheen to-transparent to-30% inset-ring-hairline inset-ring-outline",
    ),
    (
        "Map.north-badge",
        "a map's north letter; data-bezel: is on a bezelled minimap",
        "@Type.label @Type.stage text-base text-stroke-2 text-hud-accent",
    ),
    (
        "Map.zone",
        "the zone's name under a map",
        "@Type.label @Type.stage text-sm text-stroke-2 @sm/map:text-base",
    ),
    (
        "Map.detail",
        "the detail chip under a map",
        "@Type.figure @Type.stage text-sm text-stroke-2 text-stage-muted",
    ),
    ("Minimap.dot", "a minimap marker's dot", "bg-fg"),
    ("Minimap.dot.info", "an info marker's dot", "bg-info"),
    (
        "Minimap.dot.success",
        "a success marker's dot",
        "bg-success",
    ),
    ("Minimap.dot.warn", "a warning marker's dot", "bg-warn"),
    ("Minimap.dot.danger", "a danger marker's dot", "bg-foe"),
    ("Minimap.dot.accent", "an accent marker's dot", "bg-accent"),
    (
        "Nameplate.root",
        "a nameplate's line spacing over the scene",
        "leading-tight",
    ),
    (
        "Nameplate.level",
        "a nameplate's level chip",
        "@Type.figure @Type.stage text-lg text-stroke-2 group-data-elite:text-hud-accent group-data-dead:text-stage-muted",
    ),
    (
        "Nameplate.name",
        "a nameplate's name in its reaction's ink: large condensed type in a dark outline that reads over any scene",
        "@Type.label @Type.stage text-2xl text-stage-warn group-data-reaction-hostile:text-foe group-data-reaction-friendly:text-ally group-data-reaction-player:text-hud-accent group-data-boss:text-3xl group-data-boss:font-black group-data-targeted:text-stage-fg group-data-dead:text-stage-muted",
    ),
    (
        "Nameplate.title",
        "a nameplate's title (a role, a guild), outlined over the scene",
        "@Type.stage text-base font-semibold leading-tight text-stage-muted text-stroke-2",
    ),
    (
        "Nameplate.lootable",
        "the Lootable word under a dead unit's name",
        "@Type.stage @Type.kicker text-base text-stroke-2 animate-pulse text-hud-accent",
    ),
    ("Nameplate.health", "a nameplate's health bar", ""),
    (
        "Nameplate.health.elite",
        "an elite's health bar",
        "ring-regular ring-accent-border",
    ),
    (
        "Nameplate.health.targeted",
        "the target's health bar",
        "ring-regular ring-stage-fg shadow-edge",
    ),
    (
        "Nameplate.health.targeted-elite",
        "a targeted elite's health bar",
        "ring-regular ring-accent shadow-slot-selected",
    ),
    (
        "Nameplate.low",
        "the warning rim over a nameplate's health when it runs low",
        "rounded-control shadow-glow shadow-foe ring ring-foe animate-pulse",
    ),
    (
        "Nameplate.percent",
        "a nameplate's health percent",
        "@Type.figure @Type.stage text-base italic text-stroke-2 group-data-low:text-stage-danger",
    ),
    (
        "Nameplate.cast",
        "a nameplate's cast line: the spell, locked or interrupted",
        "@Type.label @Type.stage text-base leading-tight text-stroke-2 text-stage-warn group-data-state-locked/cast:text-stage-muted group-data-state-interrupted/cast:text-stage-fg",
    ),
    (
        "Nameplate.cast-time",
        "a cast's time left on a nameplate",
        "@Type.figure text-stage-fg",
    ),
    (
        "Nameplate.cast-track",
        "a nameplate's cast bar track",
        "@Surface.track.framed group-data-state-interrupted/cast:ring-foe group-data-state-interrupted/cast:shadow-glow group-data-state-interrupted/cast:shadow-foe",
    ),
    (
        "Nameplate.cast-fill",
        "a nameplate's cast bar fill",
        "rounded-none bg-linear-to-b from-warn to-warn/70 group-data-state-locked/cast:from-stage-fg group-data-state-locked/cast:to-stage-muted group-data-state-interrupted/cast:bg-none group-data-state-interrupted/cast:bg-danger",
    ),
    (
        "OverheadBars.track",
        "an overhead health or resource bar's well, dark-rimmed so it reads over any scene",
        "@Surface.track.framed",
    ),
    (
        "OverheadBars.trail",
        "an overhead bar's draining trail",
        "rounded-none",
    ),
    (
        "OverheadBars.health",
        "an overhead health fill in its side's colour, lit along its top",
        "rounded-none bg-linear-to-b from-sheen to-transparent to-45% bg-success data-ally:bg-info data-enemy:bg-danger data-neutral:bg-warn",
    ),
    (
        "OverheadBars.resource",
        "an overhead resource line's fill",
        "rounded-none bg-mana",
    ),
    (
        "Prompt.ink",
        "a prompt's ink, dimmed when it is disabled",
        "text-stage-fg data-disabled:opacity-dim",
    ),
    (
        "Prompt.hold-track",
        "the ground under a prompt's hold ring",
        "rounded-full bg-outline/70",
    ),
    (
        "Prompt.hold-fill",
        "a prompt's hold ring as it fills",
        "corner-round rounded-full border-thick border-accent transition-layout duration-fast ease-out",
    ),
    (
        "Prompt.verb",
        "a prompt's verb: the headline of the prompt, large display type",
        "@Type.label @Type.stage text-xl @sm/prompt:text-2xl group-data-pressed/prompt:text-hud-accent",
    ),
    (
        "Prompt.reason",
        "why a prompt is disabled",
        "@Type.stage text-xs font-semibold text-stage-danger text-stroke-2",
    ),
    (
        "SpeechBubble.root",
        "how a speech bubble appears, and its ink",
        "animate-pop",
    ),
    (
        "SpeechBubble.plate",
        "a speech bubble's line type; group-data-shout: for a shout",
        "@Surface.plate text-reading leading-snug group-data-shout:ring-regular group-data-shout:ring-warn",
    ),
    (
        "SpeechBubble.speaker",
        "the speaker's name in their reaction's ink",
        "@Type.label text-sm text-ally-ink group-data-reaction-hostile:text-foe-ink group-data-reaction-neutral:text-warn group-data-reaction-player:text-accent-ink",
    ),
    (
        "SpeechBubble.line",
        "the spoken line",
        "group-data-shout:font-bold",
    ),
    (
        "SpeechBubble.timer",
        "the track of a speech bubble's time left",
        "@Surface.track",
    ),
    (
        "SpeechBubble.timer-fill",
        "a speech bubble's time left",
        "@Surface.fill",
    ),
    (
        "SpeechBubble.tail",
        "the tail under a speech bubble",
        "rotate-45 bg-plate-lo border-r-regular border-b-regular border-outline shadow-edge group-data-shout:border-warn",
    ),
    (
        "Waypoint.above",
        "the chevron over a waypoint above the player",
        "rotate-45 border-l-thick border-t-thick border-stage-fg",
    ),
    (
        "Waypoint.below",
        "the chevron under a waypoint below the player",
        "rotate-45 border-r-thick border-b-thick border-stage-fg",
    ),
    (
        "Waypoint.chevron-left",
        "the chevron toward a waypoint off the left of the screen",
        "rotate-45 border-l-thick border-b-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.chevron-up",
        "the chevron toward a waypoint off the top of the screen",
        "rotate-45 border-l-thick border-t-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.chevron-down",
        "the chevron toward a waypoint off the bottom of the screen",
        "rotate-45 border-r-thick border-b-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.chevron-right",
        "the chevron toward a waypoint off the right of the screen",
        "rotate-45 border-r-thick border-t-thick border-accent group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-info",
    ),
    (
        "Waypoint.ripple",
        "the ripple around a ping waypoint's medallion",
        "rotate-45 rounded-control bg-info opacity-soft animate-ping scale-75",
    ),
    (
        "Waypoint.marker",
        "a waypoint's medallion: a lit disc in its kind's colour round its icon, glowing; brighter when near",
        "@Surface.mark rounded-control bg-linear-to-b from-accent-hi to-accent-lo group-data-danger:from-danger-hi group-data-danger:to-danger-lo group-data-ally:from-success-hi group-data-ally:to-success group-data-loot:from-epic-hi group-data-loot:to-epic group-data-ping:from-info-hi group-data-ping:to-info group-data-near:shadow-glow-sm scale-75",
    ),
    (
        "Waypoint.core",
        "the medallion's dark inner disc, so any icon (coloured or ink) reads on it",
        "rounded-control bg-well shadow-sunk",
    ),
    (
        "Waypoint.icon",
        "a waypoint's icon on its dark disc",
        "text-stage-fg text-shadow-lift",
    ),
    (
        "Waypoint.tip",
        "the point under a waypoint's medallion, toward the place",
        "@Surface.mark group-data-danger:bg-danger group-data-ally:bg-success group-data-loot:bg-epic group-data-ping:bg-info",
    ),
    (
        "Waypoint.label",
        "a waypoint's name, outlined over the scene",
        "@Type.label @Type.stage text-lg",
    ),
    (
        "Waypoint.figure",
        "a waypoint's distance figure: big, tabular",
        "@Type.figure @Type.stage text-2xl",
    ),
    (
        "Waypoint.units",
        "a waypoint distance's unit",
        "@Type.label @Type.stage text-sm text-stage-muted",
    ),
    (
        "LockOn.reticle",
        "the lock-on reticle, popping in when the lock lands",
        "animate-pop",
    ),
    (
        "LockOn.bracket",
        "a stroke of a corner bracket round the target",
        "rounded-capsule bg-accent shadow-edge",
    ),
    (
        "LockOn.ring",
        "the thin ring inside the brackets",
        "rounded-full border-regular border-accent/70",
    ),
    (
        "LockOn.core",
        "the diamond at the reticle's centre",
        "@Surface.mark animate-pulse",
    ),
    (
        "LockOn.level",
        "the target's level or rank",
        "@Type.label @Type.stage text-sm text-foe text-stroke-2",
    ),
    (
        "LockOn.name",
        "the target's name",
        "@Type.label @Type.stage text-xl",
    ),
    (
        "LockOn.track",
        "the target's health track",
        "@Surface.track rounded-control",
    ),
    (
        "LockOn.fill",
        "the target's health fill",
        "bg-linear-to-b from-danger-hi to-foe",
    ),
    (
        "WorldMap.legend-player",
        "the player's mark in the legend",
        "rounded-full bg-accent shadow-edge",
    ),
    (
        "WorldMap.legend-quest",
        "a quest's mark in the legend",
        "@Surface.mark",
    ),
    (
        "WorldMap.legend-danger",
        "a danger's mark in the legend",
        "stroke-danger",
    ),
    (
        "WorldMap.legend-waypoint",
        "a waypoint's mark in the legend",
        "rounded-full border-thick border-info shadow-edge",
    ),
    ("WorldMap.frame", "the map's ink", "text-fg"),
    (
        "WorldMap.marker",
        "a marker's button; stays opaque when disabled",
        "disabled:opacity-100 disabled:shadow-none",
    ),
    (
        "WorldMap.selection",
        "the glow ring round the selected marker",
        "rounded-full ring-regular ring-accent shadow-slot-selected",
    ),
    (
        "WorldMap.player",
        "the player's marker disc",
        "rounded-full bg-linear-to-b from-accent-hi to-accent-lo shadow-edge ring-regular ring-outline",
    ),
    (
        "WorldMap.player-arrow",
        "the player's heading arrow",
        "rotate-35 stroke-accent-fill-fg",
    ),
    (
        "WorldMap.quest",
        "a quest marker's diamond",
        "@Surface.mark bg-linear-to-b from-accent-hi to-accent-lo",
    ),
    (
        "WorldMap.quest-bang",
        "the stroke of a quest marker's exclamation",
        "bg-accent-fill-fg",
    ),
    (
        "WorldMap.quest-dot",
        "the dot of a quest marker's exclamation",
        "bg-accent-fill-fg",
    ),
    (
        "WorldMap.danger",
        "a danger marker's triangle",
        "stroke-3 stroke-danger",
    ),
    (
        "WorldMap.danger-bang",
        "the stroke of a danger marker's exclamation",
        "bg-foe-fg",
    ),
    (
        "WorldMap.danger-dot",
        "the dot of a danger marker's exclamation",
        "bg-foe-fg",
    ),
    (
        "WorldMap.waypoint",
        "a waypoint marker's disc",
        "rounded-full bg-info shadow-edge",
    ),
    (
        "WorldMap.waypoint-core",
        "a waypoint marker's centre",
        "rounded-full bg-well",
    ),
    (
        "WorldMap.label",
        "a marker's name, larger when selected",
        "@Type.label @Type.stage text-base text-stroke-2 group-data-selected/marker:text-xl group-data-selected/marker:text-hud-accent",
    ),
    (
        "WorldMap.here-mark",
        "the you-are-here mark",
        "rounded-full bg-accent shadow-edge",
    ),
    (
        "WorldMap.here",
        "the you-are-here name",
        "@Type.label @Type.stage text-base text-stroke-2",
    ),
    (
        "WorldMap.legend",
        "the legend's type",
        "@Type.label text-sm",
    ),
    (
        "WorldMap.legend-label",
        "a legend entry's name",
        "@Type.label text-sm @max-reflow/world-map-body:text-xs",
    ),
    (
        "TacticalMap.bezel",
        "the rim round the minimap, outside the map so its bounds stay the map's",
        "rounded-card overflow-hidden bg-linear-to-b from-rim-strong via-rim-soft to-rim shadow-edge",
    ),
    (
        "Prompt.name",
        "the object's name under the verb",
        "@Type.label @Type.stage text-sm text-stage-muted text-stroke-2",
    ),
    (
        "Prompt.key-lit",
        "a wide key cap while held: lit in the accent",
        "bg-none bg-accent text-accent-fill-fg shadow-glow",
    ),
    (
        "Prompt.key-off",
        "a wide key cap that cannot be pressed now",
        "grayscale brightness-75",
    ),
    (
        "LockOn.caption",
        "the level, name and health under the reticle, straight on the scene",
        "px-1",
    ),
    (
        "LootLabel.crest",
        "the tier's diamond before the icon and atop the beam",
        "@Surface.mark bg-fx-common group-data-uncommon:bg-fx-uncommon group-data-rare:bg-fx-rare group-data-epic:bg-fx-epic group-data-legendary:bg-fx-legendary group-data-mythic:bg-fx-mythic group-data-legendary:shadow-glow-sm group-data-mythic:shadow-glow-sm",
    ),
    (
        "LootLabel.icon",
        "the item's icon, in its tier's ink",
        "text-stage-fg text-shadow-lift group-data-uncommon:text-uncommon group-data-rare:text-rare group-data-epic:text-epic group-data-legendary:text-gold group-data-mythic:text-mythic",
    ),
    (
        "LootLabel.beam-core",
        "the beam's bright core",
        "bg-linear-to-t from-fx-spark via-fx-rare/75 to-transparent group-data-epic:via-fx-epic/80 group-data-legendary:via-fx-legendary/85 group-data-mythic:via-fx-mythic/85",
    ),
    (
        "LootLabel.ground",
        "the flare on the ground under the beam",
        "rounded-full border-hairline border-fx-rare/70 bg-fx-rare/18 group-data-epic:border-fx-epic/75 group-data-epic:bg-fx-epic/20 group-data-epic:shadow-glow-sm group-data-epic:shadow-xp group-data-legendary:border-fx-legendary/80 group-data-legendary:bg-fx-legendary/25 group-data-legendary:shadow-glow-sm group-data-legendary:shadow-gold group-data-mythic:border-fx-mythic/80 group-data-mythic:bg-fx-mythic/25 group-data-mythic:shadow-glow-sm group-data-mythic:shadow-mythic",
    ),
    (
        "LootLabel.spark",
        "the hot line at the flare's centre",
        "rounded-full bg-fx-spark/90",
    ),
    (
        "Nameplate.boss",
        "the skull that stands for a boss's level",
        "text-accent-ink text-shadow-lift",
    ),
    (
        "Nameplate.icon",
        "the unit's class or faction icon before its name",
        "text-stage-fg text-shadow-lift",
    ),
    (
        "Map.ground",
        "the sunk ground of a map drawn without a texture",
        "bg-well/80",
    ),
    (
        "Map.axis",
        "the two centre lines across a map drawn without a texture",
        "bg-rim/65",
    ),
    (
        "Map.cone-beam",
        "the player's view cone, a wash fading forward",
        "rounded-t-capsule bg-linear-to-t from-accent/20 via-accent/8 to-transparent",
    ),
    (
        "Map.cone-edge",
        "the two edges of the player's view cone",
        "text-accent/55",
    ),
];
