//! Strategy: resources, selection, command card, queue, groups, towers, waves and minimap.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "StrategyMinimap.bezel",
        "the rim round the minimap, outside the map so its bounds stay the map's",
        "rounded-card overflow-hidden ring-thick ring-border-strong shadow-panel",
    ),
    (
        "StrategyCommands.name",
        "a command's name in its details",
        "text-reading font-bold",
    ),
    (
        "StrategyCommands.detail",
        "a command's description",
        "text-caption leading-snug text-fg-muted",
    ),
    (
        "StrategyCommands.cost",
        "a command's cost",
        "text-base font-bold tabular-nums",
    ),
    (
        "StrategyCommands.cost.affordable",
        "a cost the player can pay",
        "text-fg",
    ),
    (
        "StrategyCommands.cost.unaffordable",
        "a cost the player cannot pay",
        "text-danger",
    ),
    (
        "StrategyCommands.reason",
        "why a command is unavailable",
        "text-caption leading-snug font-semibold text-danger",
    ),
    (
        "StrategyCommands.frame",
        "the command card's ink",
        "text-fg",
    ),
    (
        "StrategyCommands.count",
        "a command's cooldown or charge figure on its tile",
        "tabular-nums",
    ),
    (
        "StrategyQueue.frame",
        "the production queue's ink",
        "text-fg",
    ),
    (
        "StrategyQueue.label",
        "the queue's caption",
        " group-data-compact/dock-strategy-queue:tracking-normal",
    ),
    (
        "StrategyQueue.item",
        "a queued item; data-state-blocked turns it to danger",
        "data-state-blocked:bg-danger text-fg",
    ),
    (
        "StrategyQueue.tile",
        "a queued item's tile",
        "rounded-control",
    ),
    (
        "StrategyQueue.ground",
        "a queued item's ground",
        "bg-linear-to-b from-plate-hi to-plate-lo",
    ),
    (
        "StrategyQueue.shade",
        "the shade over a queued item still waiting",
        "bg-shade-deep",
    ),
    (
        "StrategyQueue.progress",
        "the build progress sweep over the first item",
        "nine-tile bg-shade-deep",
    ),
    (
        "StrategyQueue.time",
        "the time left on the first item",
        "rounded-control bg-stage/85 text-stage-fg text-xs leading-none font-bold tabular-nums",
    ),
    (
        "StrategyQueue.count",
        "how many of an item are queued",
        "leading-tight text-sm font-bold",
    ),
    (
        "StrategyQueue.capacity",
        "the queue's capacity badge",
        "tabular-nums",
    ),
    (
        "StrategyQueue.blocked",
        "why the queue is blocked",
        "text-sm font-semibold text-danger",
    ),
    (
        "StrategyQueue.empty",
        "the empty queue's message",
        "text-sm text-fg-muted",
    ),
    (
        "StrategySelection.frame",
        "the selection panel's ink",
        "text-fg",
    ),
    (
        "StrategySelection.empty",
        "the empty selection's message",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "StrategySelection.portrait-frame",
        "the selected unit's portrait ring",
        "rounded-card bg-hud-accent",
    ),
    (
        "StrategySelection.portrait",
        "the selected unit's portrait well",
        "rounded-card bg-plate-hi",
    ),
    (
        "StrategySelection.portrait-icon",
        "the glyph in place of a missing portrait",
        "text-fg",
    ),
    (
        "StrategySelection.health",
        "the selected unit's health bar track",
        "bg-track shadow-raise ring ring-rim",
    ),
    (
        "StrategySelection.health-fill",
        "the health bar's fill: gold when hurt, red when low",
        "bg-success bg-linear-to-b from-sheen to-transparent to-50% group-data-hurt/health:bg-gold group-data-low/health:bg-danger",
    ),
    (
        "StrategySelection.health-value",
        "the health figure",
        "text-sm font-bold tabular-nums",
    ),
    (
        "StrategySelection.health-max",
        "the health maximum",
        "text-sm font-bold tabular-nums text-fg-muted",
    ),
    (
        "StrategySelection.name",
        "the selected unit's name",
        "font-display text-3xl leading-tight font-bold uppercase group-data-compact/dock-strategy-selection:text-xl",
    ),
    (
        "StrategySelection.count",
        "how many units are selected",
        "font-display text-xl font-bold tabular-nums text-fg-muted group-data-compact/dock-strategy-selection:text-base",
    ),
    (
        "StrategySelection.line",
        "the selected unit's one-line description",
        "text-sm font-semibold text-fg-muted group-data-compact/dock-strategy-selection:text-xs",
    ),
    (
        "StrategySelection.status",
        "the selected unit's status chip",
        "leading-loose text-sm font-bold text-gold",
    ),
    (
        "StrategySelection.stat",
        "a stat chip of the selected unit",
        "leading-loose text-sm font-bold",
    ),
    (
        "StrategySelection.unit-ground",
        "a unit tile's ground in a group selection",
        "bg-linear-to-b from-plate-hi to-plate-lo",
    ),
    (
        "StrategySelection.unit-count",
        "a unit tile's count",
        "leading-tight text-sm font-bold",
    ),
    (
        "StrategySelection.unit-health",
        "a unit tile's health track",
        "bg-track",
    ),
    (
        "StrategySelection.unit-health-fill",
        "a unit tile's health fill: gold when hurt, red when low",
        "bg-success group-data-hurt/meter:bg-gold group-data-low/meter:bg-danger",
    ),
    (
        "StrategySelection.more",
        "the count of units beyond those shown",
        "text-sm font-bold tabular-nums",
    ),
    (
        "StrategySelection.unit-focused",
        "the focused unit's tile in a group selection",
        "rounded-button bg-hud-accent/25 inset-ring-regular inset-ring-hud-accent text-fg shadow-glow-sm shadow-hud-accent/50",
    ),
];
