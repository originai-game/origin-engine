//! Strategy: resources, selection, command card, queue, groups, towers, waves and minimap.

pub const SLOTS: &[(&str, &str, &str)] = &[
    ("StrategyAlerts.frame", "the alert list's ink", "text-fg"),
    (
        "StrategyMinimap.bezel",
        "the rim round the minimap, outside the map so its bounds stay the map's",
        "rounded-card overflow-hidden ring-thick ring-border-strong shadow-panel",
    ),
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
        "text-base font-semibold group-data-faded/alert:text-fg-muted group-data-compact/dock-strategy-alerts:text-sm",
    ),
    (
        "StrategyAlerts.key",
        "the key that jumps to an alert",
        "text-sm",
    ),
    (
        "StrategyClock.label",
        "the clock's caption",
        " group-data-compact/dock-strategy-clock:tracking-normal",
    ),
    (
        "StrategyClock.time",
        "the clock's time",
        "font-display text-4xl font-bold tabular-nums group-data-compact/dock-strategy-clock:text-2xl",
    ),
    (
        "StrategyClock.speed",
        "the game speed chip",
        "leading-normal text-sm font-bold tabular-nums",
    ),
    (
        "StrategyClock.paused",
        "the paused chip",
        "leading-normal text-sm font-bold tabular-nums text-gold animate-pulse",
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
        "text-sm group-data-selected/grp:bg-linear-to-b group-data-selected/grp:from-hud-accent-hi group-data-selected/grp:to-hud-accent group-data-selected/grp:text-hud-accent-fg",
    ),
    (
        "StrategyGroups.icon",
        "a group's picture",
        "rounded-control",
    ),
    (
        "StrategyGroups.count",
        "a group's unit count; data-alert marks it in gold",
        "font-display text-2xl font-bold tabular-nums rounded-control group-data-alert/grp:leading-none group-data-alert/grp:bg-gold group-data-alert/grp:text-gold-fg group-data-alert/grp:animate-pulse group-data-compact/dock-strategy-groups:text-lg",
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
        "font-display text-3xl font-bold tabular-nums group-data-warn/res:text-gold group-data-compact/dock-strategy-resources:text-xl",
    ),
    (
        "StrategyResources.cap",
        "a resource's cap",
        "text-base leading-tight font-bold tabular-nums text-fg-muted group-data-compact/dock-strategy-resources:text-xs",
    ),
    (
        "StrategyResources.rate",
        "a resource's rate; data-gain, data-loss or data-note colour it",
        "leading-tight text-sm font-semibold tabular-nums text-fg-muted data-gain:text-success data-loss:text-danger data-note:text-gold group-data-compact/dock-strategy-resources:text-xs",
    ),
    (
        "StrategyResources.note",
        "a note on a resource",
        "leading-tight text-sm font-semibold tabular-nums text-gold group-data-compact/dock-strategy-resources:text-xs",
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
    (
        "StrategyTower.frame",
        "the tower card's ink and edge, over its panel",
        "text-fg inset-ring-regular inset-ring-gold-border/50",
    ),
    (
        "StrategyTower.portrait",
        "the tower's portrait plate",
        "rounded-card corner-cut bg-radial from-hud-accent/35 via-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-rim-strong",
    ),
    (
        "StrategyTower.icon",
        "the tower's glyph in its plate",
        "text-hud-accent-hi",
    ),
    (
        "StrategyTower.level-pip",
        "a level pip under the portrait; data-on lights it gold",
        "rotate-45 bg-track inset-ring-hairline inset-ring-rim data-on:bg-gold data-on:shadow-glow-sm data-on:shadow-gold",
    ),
    (
        "StrategyTower.name",
        "the tower's name",
        "font-display text-4xl leading-tight font-bold uppercase text-fg text-shadow-lift",
    ),
    (
        "StrategyTower.level",
        "the tower's level crest",
        "px-3 py-0.5 rounded-capsule bg-linear-to-b from-gold-hi to-gold text-gold-fg text-base font-bold tabular-nums shadow-glow-sm shadow-gold/50",
    ),
    (
        "StrategyTower.section",
        "a section's heading (targeting, upgrades)",
        "font-display text-lg font-bold uppercase text-fg-muted",
    ),
    (
        "StrategyTower.target",
        "a targeting chip; data-checked lights it",
        "rounded-control bg-plate-lo inset-ring-hairline inset-ring-border text-base font-bold text-fg-muted transition duration-control hover:text-fg hover:inset-ring-rim-strong data-checked:bg-linear-to-b data-checked:from-hud-accent-hi data-checked:to-hud-accent data-checked:text-hud-accent-fg data-checked:shadow-glow-sm data-checked:shadow-hud-accent/60",
    ),
    (
        "StrategyTower.stat-cell",
        "a stat's cell",
        "rounded-control bg-well/70 inset-ring-hairline inset-ring-well-rim",
    ),
    (
        "StrategyTower.stat-label",
        "a stat's name",
        "text-xs font-semibold text-fg-muted",
    ),
    (
        "StrategyTower.stat",
        "a stat's figure",
        "font-display text-2xl leading-tight font-bold tabular-nums text-fg",
    ),
    (
        "StrategyTower.stat-next",
        "a stat's figure after the upgrade",
        "font-display text-xl font-bold tabular-nums text-success",
    ),
    (
        "StrategyTower.path",
        "an upgrade path's tile: lit when affordable, dimmed when locked, gold when maxed",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border transition duration-control data-affordable:inset-ring-regular data-affordable:inset-ring-gold-border data-affordable:shadow-glow-sm data-affordable:shadow-gold/30 data-locked:opacity-soft data-maxed:inset-ring-regular data-maxed:inset-ring-gold",
    ),
    (
        "StrategyTower.path-plate",
        "the glyph plate on a path tile",
        "clip-octagon bg-linear-to-b from-plate-hi to-well surface-bevel group-data-affordable/path:from-hud-accent/50 group-data-maxed/path:from-gold-hi group-data-maxed/path:to-gold",
    ),
    (
        "StrategyTower.path-icon",
        "a path's glyph, by state",
        "text-fg group-data-affordable/path:text-hud-accent-hi group-data-unaffordable/path:text-fg-muted group-data-locked/path:text-fg-subtle group-data-maxed/path:text-gold-fg",
    ),
    (
        "StrategyTower.path-name",
        "a path's name",
        "text-base leading-snug font-bold text-fg",
    ),
    (
        "StrategyTower.tier-pip",
        "a tier pip on a path tile; data-on lights it",
        "rounded-capsule bg-track inset-ring-hairline inset-ring-border-muted data-on:bg-hud-accent data-on:shadow-glow-sm data-on:shadow-hud-accent/60 group-data-maxed/path:data-on:bg-gold",
    ),
    (
        "StrategyTower.path-detail",
        "a path's description",
        "text-xs leading-snug text-fg-muted",
    ),
    (
        "StrategyTower.path-reason",
        "why a path is locked",
        "text-xs leading-snug font-semibold text-danger",
    ),
    (
        "StrategyTower.maxed",
        "the Maxed crest on a full path",
        "rounded-control bg-gold/20 inset-ring-hairline inset-ring-gold-border text-gold text-base font-bold uppercase",
    ),
    (
        "StrategyTower.cost",
        "the cost on a path's buy plate; red when short",
        "font-display text-lg font-bold tabular-nums group-data-unaffordable/path:text-danger",
    ),
    (
        "StrategyTower.empty",
        "the message when a tower has no upgrades",
        "text-base text-fg-muted",
    ),
    (
        "StrategyTower.sell",
        "the Sell word on the danger plate",
        "text-base font-bold uppercase",
    ),
    (
        "StrategyTower.sell-value",
        "the refund on the Sell plate",
        "font-display text-lg font-bold tabular-nums",
    ),
    ("StrategyWave.frame", "the wave readout's ink", "text-fg"),
    ("StrategyWave.icon", "the wave's picture", "rounded-control"),
    (
        "StrategyWave.title",
        "the wave number and name; faded once the wave is done",
        "font-display text-lg font-bold uppercase text-danger group-data-done/wave:opacity-quiet group-data-compact/dock-strategy-wave:text-base",
    ),
    (
        "StrategyWave.final",
        "the final wave chip",
        "leading-normal text-sm font-bold text-gold",
    ),
    (
        "StrategyWave.phase",
        "the wave's phase (incoming, active, done); green once done",
        "text-xl leading-tight font-bold group-data-done/wave:text-success",
    ),
    (
        "StrategyWave.countdown",
        "the countdown to the next wave; red when near",
        "font-display text-4xl font-bold tabular-nums group-data-near/wave:text-danger group-data-near/wave:animate-pulse group-data-compact/dock-strategy-wave:text-2xl",
    ),
    (
        "StrategyWave.track",
        "the wave progress track",
        "rounded-capsule bg-track shadow-raise inset-ring-hairline inset-ring-rim",
    ),
    (
        "StrategyWave.fill",
        "the wave progress fill",
        "rounded-capsule bg-linear-to-b from-danger-hi to-danger shadow-glow-sm shadow-danger/60",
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
        "text-base font-semibold group-data-unscouted/enemy:text-fg-muted",
    ),
    (
        "StrategyWave.boss",
        "the boss chip on an enemy kind",
        "leading-normal text-sm font-bold text-danger",
    ),
    (
        "StrategyWave.enemy-count",
        "an enemy kind's count",
        "font-display text-lg font-bold tabular-nums",
    ),
    (
        "StrategyWave.call-early",
        "the call-early button's word",
        "text-sm font-bold uppercase",
    ),
    (
        "StrategyWave.reward",
        "the reward for calling early",
        "rounded-control bg-gold text-gold-fg text-sm font-bold",
    ),
];
