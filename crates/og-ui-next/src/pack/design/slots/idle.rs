//! Idle games: resources, generators, purchases, offline earnings and prestige.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "IdleGenerators.frame",
        "the generator list's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "IdleGenerators.sheen",
        "the light along the panel's top edge",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "IdleGenerators.header",
        "the header and its rule",
        "border-b border-border-muted",
    ),
    (
        "IdleGenerators.kicker",
        "the line over the title",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "IdleGenerators.title",
        "the list's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "IdleGenerators.row",
        "a generator row: its ink and motion",
        "text-fg transition duration-control",
    ),
    (
        "IdleGenerators.tile",
        "a generator's tile; dimmed while locked",
        "group-data-locked/row:opacity-dim",
    ),
    ("IdleGenerators.icon", "a generator's glyph", "text-fg"),
    (
        "IdleGenerators.level",
        "a generator's level badge",
        "tabular-nums",
    ),
    (
        "IdleGenerators.name",
        "a generator's name",
        "text-lg font-semibold",
    ),
    (
        "IdleGenerators.name.locked",
        "a locked generator's name",
        "text-fg-muted",
    ),
    (
        "IdleGenerators.name.open",
        "an unlocked generator's name",
        "text-fg",
    ),
    (
        "IdleGenerators.owned",
        "how many of a generator are owned",
        "text-xs font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdleGenerators.rate",
        "a generator's output rate",
        "text-lg font-bold tabular-nums text-success",
    ),
    (
        "IdleGenerators.cycle",
        "a generator's cycle progress",
        "text-xs font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdleOffline.frame",
        "the offline earnings panel's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "IdleOffline.sheen",
        "the light along the panel's top edge",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "IdleOffline.header",
        "the header and its rule",
        "border-b border-border-muted",
    ),
    (
        "IdleOffline.kicker",
        "the line over the title",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "IdleOffline.title",
        "the panel's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "IdleOffline.away",
        "how long the player was away",
        "tabular-nums text-fg text-display-md font-bold",
    ),
    (
        "IdleOffline.away-label",
        "the caption under the time away",
        "tracking-xs text-fg-muted text-xs font-semibold",
    ),
    ("IdleOffline.icon", "an earned resource's glyph", "text-fg"),
    (
        "IdleOffline.amount",
        "an earned amount",
        "text-lg font-bold tabular-nums text-fg",
    ),
    (
        "IdleOffline.name",
        "an earned resource's name",
        "text-fg-muted text-xs font-semibold",
    ),
    (
        "IdleOffline.double",
        "the double-earnings offer's line",
        "text-xs",
    ),
    (
        "IdlePrestige.frame",
        "the prestige panel's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "IdlePrestige.sheen",
        "the light along the panel's top edge",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "IdlePrestige.header",
        "the header and its rule",
        "border-b border-border-muted",
    ),
    (
        "IdlePrestige.kicker",
        "the line over the title",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "IdlePrestige.title",
        "the panel's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "IdlePrestige.emblem",
        "the prestige currency's round tile",
        "rounded-full",
    ),
    (
        "IdlePrestige.icon",
        "the prestige currency's glyph",
        "text-fg",
    ),
    (
        "IdlePrestige.caption",
        "the caption over a figure (held, gained)",
        "tracking-xs text-fg-muted text-xs font-semibold",
    ),
    (
        "IdlePrestige.held",
        "the currency held",
        "tabular-nums text-fg text-display-md font-bold",
    ),
    (
        "IdlePrestige.gain",
        "the currency a reset would gain",
        "tabular-nums text-xp text-display-md font-bold",
    ),
    (
        "IdlePrestige.row",
        "a before-and-after row: its ink and motion",
        "text-fg transition duration-control",
    ),
    (
        "IdlePrestige.row-label",
        "a row's name",
        "text-fg font-semibold",
    ),
    (
        "IdlePrestige.row-now",
        "a row's value now",
        "font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdlePrestige.row-arrow",
        "the arrow from now to after",
        "text-fg-muted",
    ),
    (
        "IdlePrestige.row-after",
        "a row's value after the reset",
        "font-bold tabular-nums text-xp text-lg",
    ),
    (
        "IdlePrestige.requirement",
        "what a reset requires",
        "text-fg",
    ),
    (
        "IdlePrestige.progress",
        "the progress toward the requirement",
        "text-xs font-bold tabular-nums text-fg-muted",
    ),
    (
        "IdlePrestige.confirm",
        "the confirmation, lit in warning",
        "shadow-glow-lg shadow-warn inset-ring-regular inset-ring-warn",
    ),
    (
        "IdlePrestige.confirm-text",
        "the confirmation's question",
        "text-fg",
    ),
    (
        "IdlePurchases.frame",
        "the shop's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "IdlePurchases.sheen",
        "the light along the panel's top edge",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "IdlePurchases.header",
        "the header and its rule",
        "border-b border-border-muted",
    ),
    (
        "IdlePurchases.title",
        "the shop's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "IdlePurchases.amounts",
        "the buy-amount switch's track",
        "bg-tile inset-ring-hairline inset-ring-border rounded-control",
    ),
    (
        "IdlePurchases.amount",
        "a buy amount; data-checked is the chosen one",
        "text-fg-muted rounded-control data-checked:bg-surface-hover data-checked:text-fg data-checked:inset-shadow-lit",
    ),
    (
        "IdlePurchases.amount-indicator",
        "the mark under the chosen amount",
        "rounded-capsule bg-accent",
    ),
    (
        "IdlePurchases.row",
        "an upgrade row: its ink and motion",
        "text-fg transition duration-control",
    ),
    (
        "IdlePurchases.affordable",
        "the strip at an affordable upgrade's start",
        "bg-accent",
    ),
    (
        "IdlePurchases.tile",
        "an upgrade's tile; dimmed while locked",
        "group-data-locked/row:opacity-dim",
    ),
    ("IdlePurchases.icon", "an upgrade's glyph", "text-fg"),
    (
        "IdlePurchases.name",
        "an upgrade's name; faint while locked",
        "text-fg text-base font-semibold group-data-locked/row:text-fg-subtle",
    ),
    (
        "IdlePurchases.level",
        "an upgrade's level badge",
        "tabular-nums",
    ),
    (
        "IdlePurchases.effect",
        "an upgrade's effect; faint while locked",
        "text-caption text-fg-muted group-data-locked/row:text-fg-subtle",
    ),
    (
        "IdlePurchases.count",
        "how many a purchase buys",
        "tabular-nums text-current text-xs font-bold",
    ),
    (
        "IdlePurchases.cost",
        "an upgrade's cost",
        "text-current font-bold",
    ),
    (
        "IdlePurchases.cost-value",
        "the cost's figure",
        "tabular-nums",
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
        "text-fg text-xl font-display font-bold tabular-nums text-shadow-tag",
    ),
    (
        "IdleResources.value",
        "a resource's amount as text",
        "text-xl",
    ),
    (
        "IdleResources.full",
        "the Full tag on a capped resource",
        "text-shadow-tag bg-gold rounded-control text-xs font-semibold tracking-label uppercase text-gold-fg",
    ),
    (
        "IdleResources.rate",
        "a resource's rate; data-trend-up or data-trend-down colour it",
        "text-fg-muted text-xs font-bold tabular-nums text-shadow-tag data-trend-up:text-success data-trend-down:text-warn",
    ),
];
