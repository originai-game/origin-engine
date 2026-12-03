//! Strategy: resources, selection, command card, queue, groups, towers, waves and minimap.

pub const SLOTS: &[(&str, &str, &str)] = &[
    ("StrategyAlerts.frame", "the alert list's ink", "text-fg"),
    (
        "StrategyAlerts.item",
        "an alert; data-faded as it ages out",
        "transition duration-base data-faded:opacity-soft",
    ),
    (
        "StrategyAlerts.mark",
        "an alert's diamond, coloured by kind (danger, done, info)",
        "rotate-45 bg-sheen ring-regular ring-shade-deep group-data-danger/alert:bg-danger group-data-done/alert:bg-success group-data-info/alert:bg-hud-accent",
    ),
    (
        "StrategyAlerts.text",
        "an alert's message",
        "text-sm font-semibold group-data-faded/alert:text-fg-muted @max-reflow/strategy-alerts:text-caption group-data-compact/dock-strategy-alerts:text-caption",
    ),
    (
        "StrategyAlerts.key",
        "the key that jumps to an alert",
        "text-xs",
    ),
    (
        "StrategyClock.label",
        "the clock's caption",
        "@max-reflow/strategy-clock:tracking-normal group-data-compact/dock-strategy-clock:tracking-normal",
    ),
    (
        "StrategyClock.time",
        "the clock's time",
        "text-2xl @max-reflow/strategy-clock:text-reading group-data-compact/dock-strategy-clock:text-reading",
    ),
    (
        "StrategyClock.speed",
        "the game speed chip",
        "leading-normal text-xs font-bold tabular-nums",
    ),
    (
        "StrategyClock.paused",
        "the paused chip",
        "leading-normal text-xs font-bold tabular-nums text-gold",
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
    ("StrategyGroups.frame", "the group bar's ink", "text-fg"),
    (
        "StrategyGroups.key",
        "a group's number key; lit when the group is selected",
        "text-xs group-data-selected/grp:bg-linear-to-b group-data-selected/grp:from-hud-accent-hi group-data-selected/grp:to-hud-accent group-data-selected/grp:text-hud-accent-fg",
    ),
    (
        "StrategyGroups.icon",
        "a group's picture",
        "rounded-control",
    ),
    (
        "StrategyGroups.count",
        "a group's unit count; data-alert marks it in gold",
        "font-display text-base font-bold tabular-nums rounded-control group-data-alert/grp:leading-none group-data-alert/grp:bg-gold group-data-alert/grp:text-gold-fg @max-reflow/strategy-groups:text-caption group-data-compact/dock-strategy-groups:text-caption",
    ),
    (
        "StrategyQueue.frame",
        "the production queue's ink",
        "text-fg",
    ),
    (
        "StrategyQueue.label",
        "the queue's caption",
        "@max-reflow/strategy-queue:tracking-normal group-data-compact/dock-strategy-queue:tracking-normal",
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
        "rounded-control bg-stage/85 text-stage-fg text-2xs leading-none font-bold tabular-nums",
    ),
    (
        "StrategyQueue.count",
        "how many of an item are queued",
        "leading-tight text-2xs font-bold",
    ),
    (
        "StrategyQueue.capacity",
        "the queue's capacity badge",
        "tabular-nums",
    ),
    (
        "StrategyQueue.blocked",
        "why the queue is blocked",
        "text-caption font-semibold text-danger",
    ),
    (
        "StrategyQueue.empty",
        "the empty queue's message",
        "text-caption text-fg-muted",
    ),
    (
        "StrategyResources.icon",
        "a resource's glyph; gold when it runs short",
        "text-fg group-data-warn/res:text-gold",
    ),
    (
        "StrategyResources.image",
        "a resource's picture",
        "rounded-control",
    ),
    (
        "StrategyResources.amount",
        "a resource's amount; gold when it runs short",
        "text-xl group-data-warn/res:text-gold @max-reflow/strategy-resources:text-reading group-data-compact/dock-strategy-resources:text-reading",
    ),
    (
        "StrategyResources.cap",
        "a resource's cap",
        "text-caption leading-tight font-bold tabular-nums text-fg-muted @max-reflow/strategy-resources:text-xs group-data-compact/dock-strategy-resources:text-xs",
    ),
    (
        "StrategyResources.rate",
        "a resource's rate; data-gain, data-loss or data-note colour it",
        "leading-tight text-xs font-semibold tabular-nums text-fg-muted data-gain:text-success data-loss:text-danger data-note:text-gold @max-reflow/strategy-resources:text-xs group-data-compact/dock-strategy-resources:text-xs",
    ),
    (
        "StrategyResources.note",
        "a note on a resource",
        "leading-tight text-xs font-semibold tabular-nums text-gold @max-reflow/strategy-resources:text-xs group-data-compact/dock-strategy-resources:text-xs",
    ),
    (
        "StrategySelection.frame",
        "the selection panel's ink",
        "text-fg",
    ),
    (
        "StrategySelection.empty",
        "the empty selection's message",
        "text-xs font-semibold tracking-label uppercase text-fg-muted",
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
        "text-caption font-bold tabular-nums",
    ),
    (
        "StrategySelection.health-max",
        "the health maximum",
        "text-caption font-bold tabular-nums text-fg-muted",
    ),
    (
        "StrategySelection.name",
        "the selected unit's name",
        "text-xl leading-tight font-bold @max-reflow/strategy-selection:text-base group-data-compact/dock-strategy-selection:text-base",
    ),
    (
        "StrategySelection.count",
        "how many units are selected",
        "text-base font-bold tabular-nums text-fg-muted @max-reflow/strategy-selection:text-caption group-data-compact/dock-strategy-selection:text-caption",
    ),
    (
        "StrategySelection.line",
        "the selected unit's one-line description",
        "text-xs font-semibold tracking-label uppercase text-fg-muted @max-reflow/strategy-selection:text-xs group-data-compact/dock-strategy-selection:text-xs @max-reflow/strategy-selection:tracking-normal group-data-compact/dock-strategy-selection:tracking-normal",
    ),
    (
        "StrategySelection.status",
        "the selected unit's status chip",
        "leading-loose text-xs font-bold text-gold",
    ),
    (
        "StrategySelection.stat",
        "a stat chip of the selected unit",
        "leading-loose text-xs font-bold",
    ),
    (
        "StrategySelection.unit-ground",
        "a unit tile's ground in a group selection",
        "bg-linear-to-b from-plate-hi to-plate-lo",
    ),
    (
        "StrategySelection.unit-count",
        "a unit tile's count",
        "leading-tight text-xs font-bold",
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
        "text-caption font-bold tabular-nums",
    ),
    (
        "StrategySelection.unit-focused",
        "the focused unit's tile in a group selection",
        "rounded-button bg-hud-accent text-hud-accent-fg shadow-none",
    ),
    (
        "StrategyTower.sell",
        "the sell button",
        "text-xs font-bold tracking-label uppercase",
    ),
    (
        "StrategyTower.sell-value",
        "the sell button's refund",
        "tracking-normal normal-case",
    ),
    (
        "StrategyTower.icon",
        "the tower's glyph in place of a missing portrait",
        "text-accent",
    ),
    (
        "StrategyTower.name",
        "the tower's name",
        "text-xl leading-tight font-bold text-fg",
    ),
    (
        "StrategyTower.level",
        "the tower's level badge",
        "tabular-nums",
    ),
    (
        "StrategyTower.stat-label",
        "a stat's name",
        "text-xs font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "StrategyTower.stat",
        "a stat's value",
        "text-base font-bold tabular-nums text-fg",
    ),
    (
        "StrategyTower.stat-next",
        "a stat's value after the next upgrade",
        "text-base font-bold tabular-nums text-success",
    ),
    (
        "StrategyTower.path-icon",
        "an upgrade path's glyph, coloured by its state",
        "text-fg group-data-affordable/path:text-accent group-data-unaffordable/path:text-danger group-data-locked/path:text-fg-subtle group-data-maxed/path:text-gold",
    ),
    (
        "StrategyTower.path-name",
        "an upgrade path's name",
        "text-reading font-bold",
    ),
    (
        "StrategyTower.path-detail",
        "an upgrade path's description",
        "text-caption leading-snug text-fg-muted",
    ),
    (
        "StrategyTower.path-tier",
        "an upgrade path's tier",
        "text-xs font-bold tabular-nums text-fg-muted",
    ),
    (
        "StrategyTower.path-reason",
        "why an upgrade path is locked",
        "text-caption leading-snug font-semibold text-danger",
    ),
    (
        "StrategyTower.cost",
        "an upgrade's cost on its button",
        "text-sm font-bold tabular-nums",
    ),
    ("StrategyWave.frame", "the wave readout's ink", "text-fg"),
    ("StrategyWave.icon", "the wave's picture", "rounded-control"),
    (
        "StrategyWave.title",
        "the wave number and name; faded once the wave is done",
        "text-xs font-semibold tracking-label uppercase text-danger group-data-done/wave:opacity-quiet @max-reflow/strategy-wave:text-xs group-data-compact/dock-strategy-wave:text-xs @max-reflow/strategy-wave:tracking-normal group-data-compact/dock-strategy-wave:tracking-normal",
    ),
    (
        "StrategyWave.final",
        "the final wave chip",
        "leading-normal text-xs font-bold text-gold",
    ),
    (
        "StrategyWave.phase",
        "the wave's phase (incoming, active, done); green once done",
        "text-base leading-tight font-bold group-data-done/wave:text-success",
    ),
    (
        "StrategyWave.countdown",
        "the countdown to the next wave; red when near",
        "text-2xl group-data-near/wave:text-danger @max-reflow/strategy-wave:text-reading group-data-compact/dock-strategy-wave:text-reading",
    ),
    (
        "StrategyWave.track",
        "the wave progress track",
        "bg-track shadow-raise ring ring-rim",
    ),
    (
        "StrategyWave.fill",
        "the wave progress fill",
        "bg-danger bg-linear-to-b from-sheen to-transparent to-42%",
    ),
    (
        "StrategyWave.enemy-mark",
        "the strip beside an enemy kind; dim when unscouted",
        "bg-danger group-data-unscouted/enemy:bg-sheen",
    ),
    (
        "StrategyWave.enemy-icon",
        "an enemy kind's glyph",
        "text-fg",
    ),
    (
        "StrategyWave.enemy-name",
        "an enemy kind's name; muted when unscouted",
        "text-sm font-semibold group-data-unscouted/enemy:text-fg-muted",
    ),
    (
        "StrategyWave.boss",
        "the boss chip on an enemy kind",
        "leading-normal text-xs font-bold text-danger",
    ),
    (
        "StrategyWave.enemy-count",
        "an enemy kind's count",
        "text-sm font-bold tabular-nums",
    ),
    (
        "StrategyWave.call-early",
        "the call-early button's word",
        "text-xs font-bold tracking-label uppercase",
    ),
    (
        "StrategyWave.reward",
        "the reward for calling early",
        "rounded-control bg-gold text-gold-fg text-caption font-bold",
    ),
];
