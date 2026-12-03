//! Idle games: resources, generators, purchases, offline earnings and prestige.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "IdleGenerators.frame",
        "the generators panel's ink",
        "text-fg",
    ),
    (
        "IdleGenerators.title",
        "the panel's heading",
        "font-display text-3xl leading-tight font-bold uppercase text-fg",
    ),
    (
        "IdleGenerators.chip",
        "a buy-amount chip; data-checked lights it gold",
        "rounded-capsule bg-plate-lo inset-ring-regular inset-ring-border text-base font-bold tabular-nums text-fg-muted transition duration-control hover:text-fg hover:inset-ring-rim-strong data-checked:bg-linear-to-b data-checked:from-gold-hi data-checked:to-gold data-checked:text-gold-fg data-checked:inset-ring-gold-border data-checked:shadow-glow-sm data-checked:shadow-gold/50",
    ),
    (
        "IdleGenerators.card",
        "a generator's card: lit when selected, greyed when locked",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:inset-ring-rim-strong hover:-translate-y-xxs data-selected:inset-ring-regular data-selected:inset-ring-hud-accent data-selected:shadow-glow data-selected:shadow-hud-accent/40 data-locked:grayscale",
    ),
    (
        "IdleGenerators.tile",
        "a generator's icon plate",
        "clip-octagon bg-radial from-hud-accent/40 via-plate-hi to-well surface-bevel shadow-plate",
    ),
    (
        "IdleGenerators.icon",
        "a generator's glyph",
        "text-fg group-data-locked/gen:text-fg-muted",
    ),
    (
        "IdleGenerators.level",
        "a generator's level crest under its plate",
        "px-2.5 py-0.5 rounded-capsule bg-linear-to-b from-hud-accent-hi to-hud-accent text-hud-accent-fg text-sm font-bold tabular-nums shadow-plate",
    ),
    (
        "IdleGenerators.name",
        "a generator's name",
        "font-display text-2xl leading-tight font-bold text-fg group-data-locked/gen:text-fg-muted",
    ),
    (
        "IdleGenerators.owned",
        "how many are owned",
        "font-display text-xl font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdleGenerators.rate",
        "a generator's yield (what unlocks it, when locked)",
        "font-display text-3xl leading-tight font-bold tabular-nums text-gold text-shadow-lift group-data-locked/gen:text-base group-data-locked/gen:font-sans group-data-locked/gen:text-fg-muted",
    ),
    (
        "IdleGenerators.track",
        "the cycle bar's track",
        "rounded-capsule bg-track inset-ring-hairline inset-ring-rim",
    ),
    (
        "IdleGenerators.fill",
        "the cycle bar's fill",
        "rounded-capsule bg-linear-to-r from-success to-success-hi shadow-glow-sm shadow-success/50",
    ),
    (
        "IdleGenerators.cycle",
        "the cycle's time left",
        "text-sm font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdleGenerators.boost",
        "a boost tag",
        "px-2 py-0.5 rounded-capsule bg-gold/20 inset-ring-hairline inset-ring-gold-border text-gold text-sm font-bold tabular-nums",
    ),
    (
        "IdleGenerators.auto",
        "the Auto tag",
        "px-2 py-0.5 rounded-capsule bg-success/15 inset-ring-hairline inset-ring-success-border text-success text-sm font-bold uppercase",
    ),
    (
        "IdleGenerators.next-track",
        "the track to the next milestone",
        "rounded-capsule bg-track",
    ),
    (
        "IdleGenerators.next-fill",
        "the fill to the next milestone",
        "rounded-capsule bg-linear-to-r from-gold to-gold-hi",
    ),
    (
        "IdleGenerators.next",
        "the next milestone's words",
        "text-xs font-semibold tabular-nums text-fg-muted",
    ),
    (
        "IdleGenerators.buy",
        "how many the buy plate buys",
        "text-base font-bold uppercase",
    ),
    (
        "IdleGenerators.cost",
        "the cost on the buy plate",
        "font-display text-xl font-bold tabular-nums",
    ),
    (
        "IdleGenerators.cost.affordable",
        "the cost when it can be paid",
        "text-current",
    ),
    (
        "IdleGenerators.cost.short",
        "the cost when it cannot be paid",
        "text-danger",
    ),
    (
        "IdleOffline.frame",
        "the reward popup's gold rim, over its panel",
        "inset-ring-regular inset-ring-gold-border shadow-glow-lg shadow-gold/30 animate-pop",
    ),
    (
        "IdleOffline.burst",
        "the gold light burst behind the heading",
        "bg-radial from-gold/35 via-gold/10 to-transparent",
    ),
    (
        "IdleOffline.title",
        "the popup's heading",
        "font-display text-5xl leading-tight font-bold uppercase text-gold text-shadow-lift",
    ),
    (
        "IdleOffline.away-chip",
        "how long the player was away, on a chip",
        "px-3 py-1 rounded-capsule bg-well/70 inset-ring-hairline inset-ring-well-rim text-base font-semibold text-fg-muted",
    ),
    (
        "IdleOffline.medallion",
        "the headline reward's glowing medallion",
        "rounded-full bg-radial from-gold-hi via-gold to-gold-fill surface-bevel shadow-glow-lg shadow-gold/60 inset-ring-thick inset-ring-gold-border animate-breathe",
    ),
    (
        "IdleOffline.medallion-icon",
        "the headline reward's glyph",
        "text-gold-fg",
    ),
    (
        "IdleOffline.lead-amount",
        "the headline reward's amount",
        "font-display text-7xl leading-flat font-bold tabular-nums text-fg text-shadow-lift",
    ),
    ("IdleOffline.tile", "another reward's tile", "corner-cut"),
    ("IdleOffline.icon", "another reward's glyph", "text-fg"),
    (
        "IdleOffline.amount",
        "another reward's amount",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "IdleOffline.name",
        "a reward's name",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "IdleOffline.action",
        "an action's word",
        "text-lg font-bold uppercase",
    ),
    (
        "IdleOffline.double",
        "what doubling asks, under its word",
        "text-xs",
    ),
    (
        "IdlePrestige.frame",
        "the prestige screen's purple rim, over its panel",
        "inset-ring-regular inset-ring-epic/60 shadow-glow-lg shadow-epic/30",
    ),
    (
        "IdlePrestige.burst",
        "the purple light burst behind the emblem",
        "bg-radial from-epic/40 via-epic/10 to-transparent",
    ),
    (
        "IdlePrestige.title",
        "the screen's heading",
        "font-display text-6xl leading-tight font-bold uppercase text-fg text-shadow-lift @max-reflow/prestige-body:text-4xl",
    ),
    (
        "IdlePrestige.halo",
        "the soft light behind the emblem",
        "bg-radial from-epic/50 via-epic/15 to-transparent to-70%",
    ),
    (
        "IdlePrestige.emblem",
        "the currency's huge emblem; breathes when a reset is ready",
        "clip-octagon bg-radial from-epic-hi via-epic to-plate-lo surface-bevel group-data-met/frame:animate-breathe",
    ),
    (
        "IdlePrestige.icon",
        "the currency's glyph",
        "text-fg text-shadow-lift",
    ),
    (
        "IdlePrestige.caption",
        "the words over held and gain",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "IdlePrestige.held",
        "how much the player holds",
        "font-display text-5xl leading-tight font-bold tabular-nums text-fg",
    ),
    (
        "IdlePrestige.gain",
        "what a reset would give",
        "font-display text-6xl leading-tight font-bold tabular-nums text-epic-hi text-shadow-lift @max-reflow/prestige-body:text-5xl",
    ),
    (
        "IdlePrestige.row",
        "a changed bonus's card",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border",
    ),
    ("IdlePrestige.row-icon", "a bonus's glyph", "text-epic-hi"),
    (
        "IdlePrestige.row-label",
        "a bonus's name",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "IdlePrestige.row-now",
        "a bonus before the reset",
        "font-display text-xl font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdlePrestige.row-arrow",
        "the arrow between before and after",
        "text-fg-muted",
    ),
    (
        "IdlePrestige.row-after",
        "a bonus after the reset",
        "font-display text-2xl font-bold tabular-nums text-epic-hi",
    ),
    (
        "IdlePrestige.requirement",
        "what a reset needs",
        "text-base font-semibold text-fg",
    ),
    (
        "IdlePrestige.status",
        "Ready or Not yet; green once met",
        "px-2.5 py-0.5 rounded-capsule bg-plate-lo text-sm font-bold uppercase text-fg-muted group-data-met/frame:bg-success/20 group-data-met/frame:text-success",
    ),
    (
        "IdlePrestige.track",
        "the requirement bar's track",
        "rounded-capsule bg-track inset-ring-hairline inset-ring-rim",
    ),
    (
        "IdlePrestige.fill",
        "the requirement bar's fill; green once met",
        "rounded-capsule bg-linear-to-r from-epic to-epic-hi shadow-glow-sm shadow-epic/60 group-data-met/frame:from-success group-data-met/frame:to-success-hi group-data-met/frame:shadow-success/60",
    ),
    (
        "IdlePrestige.progress",
        "the requirement's figures",
        "font-display text-lg font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdlePrestige.action",
        "an action's word",
        "text-lg font-bold uppercase",
    ),
    (
        "IdlePrestige.confirm",
        "the inline confirmation, in a warning frame",
        "rounded-card corner-cut bg-warn/10 shadow-glow-lg shadow-warn inset-ring-regular inset-ring-warn",
    ),
    (
        "IdlePrestige.confirm-text",
        "the confirmation's question",
        "font-display text-2xl font-bold text-fg",
    ),
    ("IdlePurchases.frame", "the shop panel's ink", "text-fg"),
    (
        "IdlePurchases.title",
        "the shop's heading",
        "font-display text-3xl leading-tight font-bold uppercase text-fg",
    ),
    (
        "IdlePurchases.chip",
        "a buy-amount chip; data-checked lights it gold",
        "rounded-capsule bg-plate-lo inset-ring-regular inset-ring-border text-base font-bold tabular-nums text-fg-muted transition duration-control hover:text-fg hover:inset-ring-rim-strong data-checked:bg-linear-to-b data-checked:from-gold-hi data-checked:to-gold data-checked:text-gold-fg data-checked:inset-ring-gold-border data-checked:shadow-glow-sm data-checked:shadow-gold/50",
    ),
    (
        "IdlePurchases.card",
        "an upgrade's card: lit when affordable, gold-rimmed when maxed, greyed when locked",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:inset-ring-rim-strong data-affordable:inset-ring-regular data-affordable:inset-ring-gold-border/70 data-maxed:inset-ring-regular data-maxed:inset-ring-gold data-locked:grayscale",
    ),
    (
        "IdlePurchases.tile",
        "an upgrade's octagon icon plate",
        "clip-octagon bg-radial from-hud-accent/40 via-plate-hi to-well surface-bevel shadow-plate group-data-maxed/up:from-gold/50",
    ),
    (
        "IdlePurchases.icon",
        "an upgrade's glyph",
        "text-fg group-data-locked/up:text-fg-muted",
    ),
    (
        "IdlePurchases.level",
        "an upgrade's level crest",
        "px-2.5 py-0.5 rounded-capsule bg-linear-to-b from-hud-accent-hi to-hud-accent text-hud-accent-fg text-sm font-bold tabular-nums shadow-plate",
    ),
    (
        "IdlePurchases.name",
        "an upgrade's name",
        "font-display text-2xl leading-tight font-bold text-fg group-data-locked/up:text-fg-muted",
    ),
    (
        "IdlePurchases.effect",
        "what an upgrade does",
        "font-display text-xl leading-tight font-bold text-gold group-data-locked/up:font-sans group-data-locked/up:text-base group-data-locked/up:text-fg-muted",
    ),
    (
        "IdlePurchases.buy",
        "how many the buy plate buys",
        "text-base font-bold uppercase",
    ),
    (
        "IdlePurchases.cost",
        "the cost on the buy plate",
        "font-display text-xl font-bold tabular-nums",
    ),
    (
        "IdlePurchases.cost.affordable",
        "the cost when it can be paid",
        "text-current",
    ),
    (
        "IdlePurchases.cost.short",
        "the cost when it cannot be paid",
        "text-danger",
    ),
    (
        "IdlePurchases.maxed",
        "the Maxed crest",
        "rounded-control bg-gold/20 inset-ring-hairline inset-ring-gold-border text-gold text-base font-bold uppercase",
    ),
    (
        "IdlePurchases.locked",
        "the Locked plate",
        "rounded-control bg-well/70 inset-ring-hairline inset-ring-well-rim text-fg-muted text-base font-bold uppercase",
    ),
    (
        "IdleResources.frame",
        "the resource bar's ink",
        "text-fg disabled:text-fg-subtle text-shadow-tag",
    ),
    (
        "IdleResources.item",
        "a resource: its motion",
        "text-fg transition duration-control",
    ),
    (
        "IdleResources.icon",
        "a resource's glyph",
        "text-shadow-tag",
    ),
    (
        "IdleResources.loading",
        "the placeholder while a resource loads",
        "bg-tile",
    ),
    (
        "IdleResources.counter",
        "a resource's rolling amount",
        "text-fg text-4xl font-display font-bold tabular-nums text-shadow-tag",
    ),
    (
        "IdleResources.value",
        "a resource's amount as text",
        "text-4xl font-display font-bold",
    ),
    (
        "IdleResources.full",
        "the Full tag on a capped resource",
        "text-shadow-tag bg-gold rounded-control text-sm font-bold uppercase text-gold-fg",
    ),
    (
        "IdleResources.rate",
        "a resource's rate; data-trend-up or data-trend-down colour it",
        "text-fg-muted text-sm font-bold tabular-nums text-shadow-tag data-trend-up:text-success data-trend-down:text-warn",
    ),
];
