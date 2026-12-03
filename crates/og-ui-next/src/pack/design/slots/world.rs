//! World markers and maps: nameplates, overhead bars, waypoints, compasses, minimaps, loot labels and speech bubbles.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Compass.heading",
        "the heading's tag in degrees over a compass strip",
        "text-xs leading-snug font-bold tabular-nums text-hud-accent-fg bg-hud-accent rounded-control text-shadow-none shadow-glow-sm shadow-hud-accent",
    ),
    (
        "Compass.horizon",
        "the line along a compass strip",
        "bg-linear-to-r from-transparent via-rim to-transparent",
    ),
    (
        "Compass.cardinal",
        "a cardinal letter on a compass strip (N, E, S, W)",
        "font-display text-xl leading-none font-bold text-fg",
    ),
    (
        "Compass.intercardinal",
        "an intercardinal letter on a compass strip (NE, SE, SW, NW)",
        "text-base leading-tight font-semibold text-fg-muted",
    ),
    (
        "Compass.tick",
        "a compass strip's small tick, each 15 degrees",
        "bg-fg-subtle",
    ),
    (
        "Compass.tick-major",
        "a compass strip's tall tick, each 45 degrees",
        "bg-fg-muted",
    ),
    (
        "Compass.needle",
        "the line down from the heading through a compass strip",
        "bg-linear-to-b from-hud-accent to-transparent",
    ),
    (
        "Compass.caret",
        "the diamond under a compass strip's ticks that marks the heading",
        "rotate-45 bg-hud-accent shadow-glow-sm shadow-hud-accent",
    ),
    (
        "Compass.pip",
        "a compass point of interest drawn without an icon",
        "rotate-45 ring-regular ring-entry-hi bg-fg",
    ),
    ("Compass.pip.objective", "an objective's pip", "bg-gold"),
    ("Compass.pip.ping", "a ping's pip", "bg-hud-accent"),
    ("Compass.pip.enemy", "an enemy's pip", "bg-foe-ink"),
    ("Compass.pip.ally", "an ally's pip", "bg-ally-ink"),
    ("Compass.pip.loot", "loot's pip", "bg-epic"),
    (
        "Compass.icon",
        "a compass point of interest's icon",
        "text-fg",
    ),
    ("Compass.icon.objective", "an objective's icon", "text-gold"),
    ("Compass.icon.ping", "a ping's icon", "text-hud-accent"),
    ("Compass.icon.enemy", "an enemy's icon", "text-foe-ink"),
    ("Compass.icon.ally", "an ally's icon", "text-ally-ink"),
    ("Compass.icon.loot", "loot's icon", "text-epic"),
    (
        "Compass.above",
        "the chevron over a compass point that is above the player",
        "rotate-45 border-l-regular border-t-regular border-fg",
    ),
    (
        "Compass.below",
        "the chevron under a compass point that is below the player",
        "rotate-45 border-r-regular border-b-regular border-fg",
    ),
    (
        "Compass.distance",
        "a compass point's distance tag",
        "bg-stage/85 rounded-capsule text-stage-fg text-2xs leading-tight font-bold tabular-nums shadow-plate",
    ),
    (
        "InteractionPrompt.root",
        "how a world interaction prompt appears",
        "animate-pop",
    ),
    (
        "LootLabel.chip",
        "a loot label's chip: its type, the tier's ink and how it lifts when aimed at",
        "text-caption leading-tight font-semibold animate-pop hover:scale-lift hover:bg-tile group-data-uncommon:text-uncommon group-data-rare:text-rare group-data-epic:text-epic group-data-legendary:font-bold group-data-legendary:text-gold group-data-legendary:bg-tile group-data-mythic:font-bold group-data-mythic:text-mythic group-data-mythic:bg-tile data-hovered:scale-lift data-hovered:bg-tile",
    ),
    (
        "LootLabel.strip",
        "the tier's strip on a loot chip's leading edge",
        "bg-fg-subtle group-data-uncommon:bg-uncommon group-data-rare:bg-rare group-data-epic:bg-epic group-data-legendary:bg-gold group-data-mythic:bg-mythic",
    ),
    (
        "LootLabel.key",
        "the pick-up key on an aimed-at loot chip",
        "text-base leading-none text-fg",
    ),
    (
        "LootLabel.count",
        "a loot chip's stack count, or a folded chip's +n",
        "font-bold tabular-nums",
    ),
    (
        "LootLabel.tier",
        "a folded loot chip's dot for one item's tier",
        "rotate-45 bg-fg-subtle data-rarity-uncommon:bg-uncommon data-rarity-rare:bg-rare data-rarity-epic:bg-epic data-rarity-legendary:bg-gold data-rarity-mythic:bg-mythic",
    ),
    (
        "LootLabel.name",
        "an item's name on its loot chip, in its tier's ink",
        "group-data-uncommon:text-uncommon group-data-rare:text-rare group-data-epic:text-epic group-data-legendary:text-gold group-data-mythic:text-mythic",
    ),
    (
        "LootLabel.shimmer",
        "the shimmer across a legendary or mythic loot chip",
        "bg-linear-to-r from-transparent via-gold-hi/20 to-transparent animate-shimmer",
    ),
    (
        "LootLabel.beam",
        "the beam under an epic, legendary or mythic item",
        "bg-epic shadow-glow-lg shadow-xp group-data-legendary:bg-gold group-data-legendary:shadow-glow-lg group-data-legendary:shadow-gold group-data-mythic:bg-mythic group-data-mythic:shadow-glow-lg group-data-mythic:shadow-mythic opacity-quiet",
    ),
    ("Map.ink", "a map's ink", "text-fg"),
    (
        "Map.bezel",
        "the ring around a bezelled minimap",
        "bg-conic from-rim-strong via-rim-soft to-rim-strong shadow-float",
    ),
    ("Map.shape", "a square map's corners", "rounded-card"),
    ("Map.shape.round", "a round map's shape", "rounded-full"),
    (
        "Map.glass",
        "a map's ground under its art and markers",
        "bg-tile shadow-minimap",
    ),
    ("Map.grid", "a line of a map's grid", "bg-rim"),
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
        "stroke-hud-accent stroke-4",
    ),
    (
        "Map.pin",
        "a map marker's holder; data-edge: is a marker pinned to the rim",
        "data-edge:opacity-soft",
    ),
    (
        "Map.glyph",
        "a map marker by its kind (data-ally:, data-foe:, data-objective:, data-ping:, data-arrow: …)",
        "rounded-full bg-fg ring-regular ring-well data-ally:bg-ally-ink data-own:bg-hud-accent data-foe:rounded-none data-foe:rotate-45 data-foe:bg-danger data-foe:shadow-glow-sm data-foe:shadow-foe data-boss:rounded-none data-boss:rotate-45 data-boss:bg-danger data-objective:rounded-none data-objective:rotate-45 data-objective:bg-gold data-loot:rounded-none data-loot:bg-epic data-poi:bg-ally-ink data-neutral:rounded-none data-neutral:rotate-45 data-neutral:bg-gold data-base:rounded-control data-player:bg-hud-accent data-player:border-regular data-player:border-accent data-ping:bg-transparent data-ping:inset-ring-regular data-ping:inset-ring-warn data-ping:animate-ping data-alert:bg-transparent data-alert:inset-ring-regular data-alert:inset-ring-foe data-alert:animate-ping data-car:bg-sheen data-arrow:rounded-none data-arrow:bg-transparent data-arrow:ring-0 data-arrow:border-x-pointer-side data-arrow:border-b-pointer data-arrow:border-x-transparent data-arrow:border-b-fg data-start:rounded-none data-start:ring-0",
    ),
    (
        "Map.bearing",
        "the tick on a rim-pinned map marker pointing its way",
        "rounded-capsule bg-fg",
    ),
    (
        "Map.elevation",
        "the chevron by a map marker above or below the player",
        "stroke-fg stroke-[1.5]",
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
        "-bg-conic-30 from-hud-accent to-transparent to-17%",
    ),
    (
        "Map.player",
        "the player's arrow at a map's centre",
        "stroke-fg stroke-[1.5]",
    ),
    (
        "Map.vignette",
        "the shade toward a round map's rim",
        "rounded-full bg-radial from-transparent from-50% to-shade-deep to-72%",
    ),
    (
        "Map.glare",
        "the glass glare over a map",
        "bg-linear-to-b from-sheen to-transparent to-30% inset-ring-hairline inset-ring-border",
    ),
    (
        "Map.north-badge",
        "a map's north letter; data-bezel: is on a bezelled minimap",
        "text-xs font-bold data-bezel:rounded-full data-bezel:bg-foe data-bezel:text-foe-fg data-bezel:ring-regular data-bezel:ring-key-fg",
    ),
    (
        "Map.zone",
        "the zone's name under a map",
        "text-caption @sm/map:text-reading font-semibold",
    ),
    (
        "Map.detail",
        "the detail chip under a map",
        "text-xs font-bold tabular-nums",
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
    (
        "Minimap.dot.accent",
        "an accent marker's dot",
        "bg-hud-accent",
    ),
    (
        "Nameplate.root",
        "a nameplate's line spacing over the scene",
        "leading-tight",
    ),
    (
        "Nameplate.level",
        "a nameplate's level chip",
        "text-2xs tabular-nums group-data-dead:grayscale",
    ),
    (
        "Nameplate.name",
        "a nameplate's name in its reaction's ink, over the scene",
        "text-reading font-bold text-gold group-data-reaction-hostile:text-danger group-data-reaction-friendly:text-success group-data-reaction-player:text-hud-accent-ink group-data-boss:text-base group-data-boss:font-bold group-data-boss:tracking-md group-data-boss:uppercase group-data-targeted:text-fg group-data-dead:text-fg-muted",
    ),
    (
        "Nameplate.title",
        "a nameplate's title, over the scene",
        "text-2xs font-semibold tracking-wide uppercase text-fg-muted",
    ),
    (
        "Nameplate.lootable",
        "the Lootable word under a dead unit's name",
        "text-2xs font-bold tracking-wide uppercase text-gold",
    ),
    ("Nameplate.health", "a nameplate's health bar", ""),
    (
        "Nameplate.health.elite",
        "an elite's health bar",
        "shadow-plate ring ring-gold",
    ),
    (
        "Nameplate.health.targeted",
        "the target's health bar",
        "shadow-glow shadow-sheen ring-regular ring-knob",
    ),
    (
        "Nameplate.health.targeted-elite",
        "a targeted elite's health bar",
        "ring-regular ring-knob",
    ),
    (
        "Nameplate.low",
        "the warning rim over a nameplate's health when it runs low",
        "rounded-capsule shadow-glow shadow-foe ring ring-foe animate-pulse",
    ),
    (
        "Nameplate.percent",
        "a nameplate's health percent",
        "text-xs leading-none font-bold tabular-nums group-data-low:text-danger",
    ),
    (
        "Nameplate.cast",
        "a nameplate's cast line: the spell, locked or interrupted",
        "text-2xs leading-tight font-bold tracking-md uppercase text-warn group-data-state-locked/cast:text-fg-muted group-data-state-interrupted/cast:text-fg",
    ),
    (
        "Nameplate.cast-time",
        "a cast's time left on a nameplate",
        "tracking-normal tabular-nums text-fg",
    ),
    (
        "Nameplate.cast-track",
        "a nameplate's cast bar track",
        "rounded-capsule bg-track ring ring-warn group-data-state-locked/cast:ring group-data-state-locked/cast:ring-entry-grain group-data-state-interrupted/cast:shadow-glow group-data-state-interrupted/cast:shadow-foe group-data-state-interrupted/cast:ring group-data-state-interrupted/cast:ring-foe",
    ),
    (
        "Nameplate.cast-fill",
        "a nameplate's cast bar fill",
        "rounded-capsule bg-linear-to-r from-warn via-warn via-80% to-sheen shadow-glow-sm shadow-warn group-data-state-locked/cast:bg-linear-to-r group-data-state-locked/cast:from-fg-muted group-data-state-locked/cast:via-fg group-data-state-locked/cast:via-85% group-data-state-locked/cast:to-sheen group-data-state-locked/cast:shadow-none group-data-state-interrupted/cast:bg-danger group-data-state-interrupted/cast:shadow-none",
    ),
    (
        "OverheadBars.track",
        "an overhead health or resource bar's track",
        "rounded-capsule bg-track ring ring-rim",
    ),
    (
        "OverheadBars.trail",
        "an overhead bar's draining trail",
        "rounded-capsule",
    ),
    (
        "OverheadBars.health",
        "an overhead health fill in its side's colour",
        "rounded-capsule bg-success data-ally:bg-info data-enemy:bg-danger data-neutral:bg-gold",
    ),
    (
        "OverheadBars.resource",
        "an overhead resource line's fill",
        "rounded-capsule bg-mana",
    ),
    (
        "Prompt.ink",
        "a prompt's ink, dimmed when it is disabled",
        "text-fg data-disabled:opacity-dim",
    ),
    (
        "Prompt.hold-track",
        "the ground under a prompt's hold ring",
        "rounded-full bg-scrim",
    ),
    (
        "Prompt.hold-fill",
        "a prompt's hold ring as it fills",
        "corner-round rounded-full border-thick border-hud-accent transition-layout duration-fast ease-out",
    ),
    (
        "Prompt.verb",
        "a prompt's verb",
        "text-reading font-bold tracking-wide @sm/prompt:text-base group-data-world/prompt:uppercase group-data-pressed/prompt:text-hud-accent-ink",
    ),
    (
        "Prompt.reason",
        "why a prompt is disabled",
        "text-xs font-semibold text-danger",
    ),
    (
        "SpeechBubble.root",
        "how a speech bubble appears, and its ink",
        "animate-pop text-fg",
    ),
    (
        "SpeechBubble.plate",
        "a speech bubble's line type; group-data-shout: for a shout",
        "text-reading leading-snug group-data-shout:inset-ring-regular group-data-shout:inset-ring-warn",
    ),
    (
        "SpeechBubble.speaker",
        "the speaker's name in their reaction's ink",
        "text-success group-data-reaction-hostile:text-danger group-data-reaction-neutral:text-gold group-data-reaction-player:text-hud-accent-ink",
    ),
    (
        "SpeechBubble.line",
        "the spoken line",
        "group-data-shout:font-bold",
    ),
    (
        "SpeechBubble.timer",
        "the track of a speech bubble's time left",
        "rounded-capsule bg-track",
    ),
    (
        "SpeechBubble.timer-fill",
        "a speech bubble's time left",
        "rounded-capsule bg-sheen",
    ),
    (
        "SpeechBubble.tail",
        "the tail under a speech bubble",
        "rotate-45 bg-plate-lo border-r-regular border-b-regular border-border-strong shadow-plate",
    ),
    (
        "Waypoint.above",
        "the chevron over a waypoint above the player",
        "rotate-45 border-l-regular border-t-regular border-fg",
    ),
    (
        "Waypoint.below",
        "the chevron under a waypoint below the player",
        "rotate-45 border-r-regular border-b-regular border-fg",
    ),
    (
        "Waypoint.chevron-left",
        "the chevron toward a waypoint off the left of the screen",
        "rotate-45 border-l-regular border-b-regular border-gold group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-rare",
    ),
    (
        "Waypoint.chevron-up",
        "the chevron toward a waypoint off the top of the screen",
        "rotate-45 border-l-regular border-t-regular border-gold group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-rare",
    ),
    (
        "Waypoint.chevron-down",
        "the chevron toward a waypoint off the bottom of the screen",
        "rotate-45 border-r-regular border-b-regular border-gold group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-rare",
    ),
    (
        "Waypoint.chevron-right",
        "the chevron toward a waypoint off the right of the screen",
        "rotate-45 border-r-regular border-t-regular border-gold group-data-danger:border-danger group-data-ally:border-success group-data-loot:border-epic group-data-ping:border-rare",
    ),
    (
        "Waypoint.ripple",
        "the ripple around a ping waypoint",
        "rotate-45 bg-rare opacity-soft animate-ping",
    ),
    (
        "Waypoint.marker",
        "a waypoint's lit diamond in its kind's colour; group-data-near: when near",
        "rotate-45 bg-gold shadow-glow shadow-gold ring-regular ring-well group-data-danger:bg-danger group-data-danger:shadow-glow group-data-danger:shadow-foe group-data-danger:ring-regular group-data-danger:ring-well group-data-ally:bg-success group-data-ally:shadow-glow group-data-ally:shadow-boon group-data-ally:ring-regular group-data-ally:ring-well group-data-loot:bg-epic group-data-loot:shadow-glow group-data-loot:shadow-xp group-data-loot:ring-regular group-data-loot:ring-well group-data-ping:bg-rare group-data-ping:shadow-glow group-data-ping:shadow-info group-data-ping:ring-regular group-data-ping:ring-well group-data-near:shadow-glow-lg group-data-near:shadow-gold group-data-near:ring-regular group-data-near:ring-well",
    ),
    (
        "Waypoint.core",
        "the dark core of a waypoint's diamond",
        "bg-tile",
    ),
    (
        "Waypoint.icon",
        "a waypoint's icon in its diamond",
        "text-bg",
    ),
    (
        "Waypoint.label",
        "a waypoint's name on its tag, over the scene",
        "text-2xs leading-tight font-bold tracking-wide uppercase",
    ),
    (
        "Waypoint.distance",
        "a waypoint's distance tag",
        "rounded-control bg-raised-pressed",
    ),
    (
        "Waypoint.figure",
        "a waypoint's distance figure",
        "text-caption leading-tight font-bold tabular-nums text-fg",
    ),
    (
        "Waypoint.units",
        "a waypoint distance's unit",
        "text-2xs leading-tight text-fg-muted",
    ),
];
