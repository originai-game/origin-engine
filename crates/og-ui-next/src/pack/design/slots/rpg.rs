//! RPG HUD and screens: party, character, commands, turn order, world map and quests.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "RpgCharacter.header",
        "the sheet's header and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgCharacter.portrait",
        "the character's portrait",
        "rounded-card inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgCharacter.name",
        "the character's name",
        "font-display text-2xl leading-flat font-bold tracking-label uppercase text-fg @max-reflow/character-body:text-xl",
    ),
    (
        "RpgCharacter.line",
        "the line under the name (class, level)",
        "text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "RpgCharacter.title-bar",
        "the sheet's title bar and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgCharacter.title",
        "the sheet's title",
        "font-display text-title leading-tight font-bold tracking-label uppercase text-fg",
    ),
    (
        "RpgCharacter.equipment",
        "the well holding the figure and its equipment",
        "rounded-card",
    ),
    (
        "RpgCharacter.glow",
        "the glow behind the figure",
        "bg-radial from-hud-accent/12 via-transparent to-transparent",
    ),
    (
        "RpgCharacter.stage",
        "the figure's stage between the equipment columns",
        "rounded-card",
    ),
    (
        "RpgCharacter.figure-icon",
        "the glyph in place of a missing figure",
        "text-fg-subtle opacity-dim",
    ),
    (
        "RpgCharacter.attributes",
        "the attribute table and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgCharacter.attribute",
        "an attribute row and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgCharacter.attribute-icon",
        "an attribute's glyph",
        "text-fg-muted",
    ),
    (
        "RpgCharacter.attribute-label",
        "an attribute's name",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "RpgCharacter.attribute-value",
        "an attribute's value",
        "text-base font-bold tabular-nums text-fg",
    ),
    (
        "RpgCharacter.divider",
        "the rule between the attribute columns",
        "bg-border-muted",
    ),
    ("RpgCombo.frame", "the combo readout's ink", "text-fg"),
    (
        "RpgCombo.count",
        "the combo count, popping on each hit",
        "text-8xl leading-flat italic @max-reflow/combo:text-4xl group-data-compact/dock-rpg-combo:text-4xl animate-pop",
    ),
    (
        "RpgCombo.label",
        "the combo's word",
        "text-title font-bold italic tracking-label uppercase @max-reflow/combo:text-caption group-data-compact/dock-rpg-combo:text-caption",
    ),
    (
        "RpgCombo.meter",
        "the combo timer's leaning track",
        "-skew-x-22 bg-track shadow-raise ring ring-rim",
    ),
    (
        "RpgCombo.fill",
        "the combo timer's fill",
        "bg-hud-accent bg-linear-to-b from-sheen to-transparent to-42% shadow-glow",
    ),
    (
        "RpgCombo.rank",
        "the combo's rank line",
        "text-xs font-semibold tracking-label uppercase text-hud-accent-ink @max-reflow/combo:tracking-normal group-data-compact/dock-rpg-combo:tracking-normal",
    ),
    (
        "RpgCommands.command",
        "a command; data-selected is the highlighted one",
        "hover:inset-ring-hairline hover:inset-ring-well-rim data-selected:inset-shadow-lit data-selected:inset-ring-regular data-selected:inset-ring-accent disabled:text-fg-subtle",
    ),
    (
        "RpgCommands.icon",
        "a command's glyph",
        "text-fg group-disabled/cmd:text-fg-subtle",
    ),
    (
        "RpgCommands.label",
        "a command's name",
        "text-caption font-semibold",
    ),
    (
        "RpgCompanions.fallen",
        "what greys out when a companion has fallen",
        "group-data-fallen/member:grayscale",
    ),
    (
        "RpgCompanions.name",
        "a companion's name",
        "text-reading font-semibold @max-reflow/companions:text-caption group-data-compact/dock-rpg-companions:text-caption",
    ),
    (
        "RpgCompanions.fallen-label",
        "the Fallen word on a companion",
        "text-xs font-semibold tracking-label uppercase text-danger @max-reflow/companions:tracking-normal group-data-compact/dock-rpg-companions:tracking-normal",
    ),
    (
        "RpgCompanions.key",
        "the key that commands a companion",
        "text-xs",
    ),
    (
        "RpgEnemyInfo.label",
        "the enemy caption, in the foe's colour",
        "text-foe-ink",
    ),
    (
        "RpgEnemyInfo.portrait",
        "the enemy's portrait, ringed in the foe's colour",
        "rounded-card ring ring-foe",
    ),
    (
        "RpgEnemyInfo.name",
        "the enemy's name",
        "text-title font-display font-bold text-fg",
    ),
    (
        "RpgEnemyInfo.level",
        "the enemy's level chip",
        "text-caption font-bold tabular-nums",
    ),
    (
        "RpgEnemyInfo.effect-icon",
        "an effect's glyph, coloured by its tone (harm, boon, weak, strong)",
        "group-data-harm/tone:text-danger group-data-boon/tone:text-success group-data-weak/tone:text-warn group-data-strong/tone:text-info",
    ),
    (
        "RpgEnemyInfo.effect-label",
        "an effect's name, coloured by its tone",
        "text-caption group-data-harm/tone:text-danger group-data-boon/tone:text-success group-data-weak/tone:text-warn group-data-strong/tone:text-info",
    ),
    (
        "RpgExperience.label",
        "the experience caption",
        "@max-reflow/experience:tracking-normal group-data-compact/dock-rpg-experience:tracking-normal",
    ),
    (
        "RpgExperience.track",
        "the experience bar's track",
        "bg-track shadow-plate rounded-capsule",
    ),
    (
        "RpgExperience.fill",
        "the experience bar's fill",
        "bg-linear-to-r from-xp to-xp shadow-glow shadow-xp",
    ),
    ("RpgHints.key", "a hint's key cap", "text-xs"),
    (
        "RpgHints.label",
        "a hint's action word",
        "text-xs font-semibold tracking-label uppercase opacity-quiet",
    ),
    (
        "RpgHits.hit",
        "a hit number popping in; later ones fade behind the lead",
        "animate-pop transition duration-fast exit:opacity-0 data-later:opacity-soft data-third:opacity-quiet",
    ),
    (
        "RpgHits.call",
        "a hit's call-out (Critical, Weak point)",
        "text-sm font-semibold tracking-label uppercase text-gold @max-reflow/rpg-hits:text-xs group-data-compact/dock-rpg-hits:text-xs @max-reflow/rpg-hits:tracking-normal group-data-compact/dock-rpg-hits:tracking-normal",
    ),
    (
        "RpgHits.amount",
        "a hit's amount, by kind (critical, burn, heal, miss)",
        "font-display text-display-md leading-none font-bold tabular-nums group-data-critical/hits:text-display-xl group-data-critical/hits:italic group-data-critical/hits:text-gold group-data-burn/hits:text-legendary group-data-heal/hits:text-success @max-reflow/rpg-hits:text-title group-data-compact/dock-rpg-hits:text-title @max-reflow/rpg-hits:data-critical:text-4xl group-data-compact/dock-rpg-hits:data-critical:text-4xl",
    ),
    (
        "RpgHits.word",
        "the word beside a hit's amount",
        "text-sm font-bold group-data-burn/hits:text-legendary group-data-miss/hits:text-title group-data-miss/hits:opacity-quiet",
    ),
    ("RpgLeader.frame", "the leader readout's ink", "text-fg"),
    (
        "RpgLeader.name",
        "the leader's name",
        "text-base font-semibold text-fg @max-reflow/leader-body:text-base group-data-compact/dock-rpg-leader:text-base",
    ),
    (
        "RpgLeader.level",
        "the leader's level",
        "text-xs font-semibold tracking-label uppercase text-hud-accent-ink",
    ),
    (
        "RpgLeader.health",
        "the leader's health; data-low turns it to danger",
        "text-base leading-none font-bold tabular-nums text-fg data-low:text-danger @max-reflow/leader-body:text-base group-data-compact/dock-rpg-leader:text-base",
    ),
    (
        "RpgLeader.health-max",
        "the leader's health maximum",
        "text-base font-bold tabular-nums text-fg-muted @max-reflow/leader-body:text-caption group-data-compact/dock-rpg-leader:text-caption",
    ),
    (
        "RpgLockOn.reticle",
        "the lock-on reticle, popping in",
        "animate-pop",
    ),
    (
        "RpgLockOn.arc",
        "an arc of the reticle",
        "corner-round rounded-full border-regular border-fg",
    ),
    ("RpgLootFeed.frame", "the loot feed's ink", "text-fg"),
    (
        "RpgLootFeed.item",
        "a loot line sliding in and fading out",
        "transition duration-base ease-out starting:opacity-0 starting:translate-y-sm exit:opacity-0",
    ),
    ("RpgMenuBar.frame", "the menu bar's ink", "text-fg"),
    (
        "RpgMenuBar.tab",
        "a menu tab's word",
        "text-base @max-reflow/menu-bar-body:text-caption font-bold tracking-wide @max-reflow/menu-bar-body:tracking-sm uppercase focus-visible:inset-ring-regular focus-visible:inset-ring-knob",
    ),
    ("RpgParty.frame", "the party panel's ink", "text-fg"),
    (
        "RpgParty.empty",
        "the empty party's message",
        "text-fg-muted",
    ),
    (
        "RpgParty.member",
        "a party member's card; data-selected rings it, data-down dims its rim",
        "transition duration-control data-selected:inset-ring-regular data-selected:inset-ring-hud-accent data-selected:shadow-glow-sm data-down:inset-ring-border-muted",
    ),
    (
        "RpgParty.portrait",
        "a member's portrait well",
        "rounded-card bg-linear-to-b from-well to-surface inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgParty.portrait-glow",
        "the glow behind a member's portrait; dimmed and greyed when down",
        "bg-radial from-hud-accent/15 via-transparent to-transparent group-data-down/member:from-border-muted/15 group-data-down/member:opacity-dim group-data-down/member:grayscale",
    ),
    (
        "RpgParty.portrait-icon",
        "the glyph in place of a missing portrait; red when down",
        "text-fg-muted group-data-down/member:text-danger",
    ),
    (
        "RpgParty.portrait-art",
        "a member's portrait; dimmed and greyed when down",
        "group-data-down/member:opacity-dim group-data-down/member:grayscale",
    ),
    (
        "RpgParty.level-label",
        "the Lv mark on a member's level badge",
        "text-2xs font-bold",
    ),
    (
        "RpgParty.level",
        "a member's level",
        "text-2xs font-bold tabular-nums",
    ),
    (
        "RpgParty.name",
        "a member's name; muted when down",
        "text-base font-bold text-fg group-data-down/member:text-fg-muted",
    ),
    (
        "RpgPlaceCard.picture",
        "the place's picture",
        "rounded-card shadow-plate",
    ),
    (
        "RpgPlaceCard.picture-shade",
        "the shade rising over the picture's foot",
        "bg-linear-to-t from-shade-deep to-transparent",
    ),
    (
        "RpgPlaceCard.name",
        "the place's name",
        "font-display text-display-lg leading-flat font-bold tracking-wide text-fg @max-reflow/place-card-body:text-3xl",
    ),
    (
        "RpgPlaceCard.rule",
        "the gold rule under the name",
        "bg-linear-to-r from-gold via-gold/60 to-transparent",
    ),
    (
        "RpgPlaceCard.about",
        "the place's description",
        "text-base leading-normal text-fg-muted text-shadow-tag",
    ),
    (
        "RpgPlaceCard.action",
        "an action button (mark, travel)",
        "transition duration-fast text-caption font-bold tracking-label uppercase",
    ),
    (
        "RpgPlaceCard.travel",
        "the travel button; dimmed when travel is unavailable",
        "transition duration-fast text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    (
        "RpgQuestDetail.banner-shade",
        "the shade over the quest banner's foot",
        "bg-linear-to-b from-transparent via-glass-lo via-55% to-glass-lo",
    ),
    (
        "RpgQuestDetail.kicker",
        "the quest's kind over its name",
        "text-caption font-semibold tracking-label uppercase text-gold",
    ),
    (
        "RpgQuestDetail.name",
        "the quest's name",
        "text-display-md leading-tight text-fg @max-reflow/quest-detail-body:text-title",
    ),
    (
        "RpgQuestDetail.summary",
        "the quest's summary",
        "text-fg-muted",
    ),
    (
        "RpgQuestDetail.section",
        "a section heading (objectives, rewards)",
        "text-caption font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "RpgQuestDetail.section-rule",
        "the rule after a section heading",
        "bg-border-muted",
    ),
    (
        "RpgQuestDetail.objective",
        "an objective; data-step1 indents a sub-step under a rule",
        "data-step1:border-s data-step1:border-border",
    ),
    (
        "RpgQuestDetail.objective-mark",
        "an objective's diamond: lit when current, filled when done",
        "rotate-45 inset-ring-regular inset-ring-gold group-data-current/obj:bg-gold group-data-current/obj:shadow-glow group-data-current/obj:inset-ring-regular group-data-current/obj:inset-ring-gold group-data-done/obj:bg-success group-data-done/obj:shadow-glow-sm group-data-done/obj:shadow-health group-data-done/obj:inset-ring-regular group-data-done/obj:inset-ring-health",
    ),
    (
        "RpgQuestDetail.objective-text",
        "an objective's text; struck through when done",
        "group-data-step1/obj:text-fg-muted group-data-step1/obj:font-semibold group-data-done/obj:text-fg-subtle group-data-done/obj:line-through",
    ),
    (
        "RpgQuestDetail.reward-icon",
        "a reward's glyph; gold when unique",
        "group-data-unique/reward:text-gold",
    ),
    (
        "RpgQuestDetail.reward-name",
        "a reward's name",
        "font-bold text-fg",
    ),
    (
        "RpgQuestDetail.reward-detail",
        "a reward's detail; gold when unique",
        "text-caption text-fg-muted group-data-unique/reward:text-gold",
    ),
    (
        "RpgQuestDetail.action",
        "an action button (locate, track); dimmed when disabled",
        "disabled:opacity-dim",
    ),
    (
        "RpgQuestDetail.action-label",
        "an action button's word",
        "text-caption font-bold tracking-label uppercase",
    ),
    ("RpgSkills.frame", "the skill bar's ink", "text-fg"),
    (
        "RpgStats.row",
        "a stat row and its underline",
        "inset-shadow-underline inset-shadow-sheen",
    ),
    ("RpgStats.icon", "a stat's glyph", "text-fg-muted"),
    (
        "RpgStats.label",
        "a stat's name",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "RpgStats.value",
        "a stat's value",
        "text-lg font-bold tabular-nums text-fg",
    ),
    (
        "RpgStats.frame",
        "the stats panel's ground",
        "bg-raised-pressed",
    ),
    (
        "RpgStats.title",
        "the stats panel's title",
        "text-title leading-tight font-bold tracking-sm uppercase text-fg",
    ),
    (
        "RpgStats.divider",
        "the rule between the stat columns",
        "bg-rim",
    ),
    ("RpgTurnOrder.frame", "the turn order's ink", "text-fg"),
    (
        "RpgTurnOrder.turn",
        "a turn: lifted while acting, dimmed and greyed when down",
        "transition duration-fast data-acting:scale-lift data-down:opacity-dim data-down:grayscale",
    ),
    (
        "RpgTurnOrder.portrait-frame",
        "a turn's portrait ring: foes in their colour, the actor lit",
        "rounded-full bg-linear-to-b from-rim-strong via-rim via-45% to-rim-soft shadow-plate group-data-foe/turn:from-foe group-data-acting/turn:bg-none group-data-acting/turn:bg-hud-accent group-data-acting/turn:shadow-glow group-data-acting/turn:shadow-hud-accent",
    ),
    (
        "RpgTurnOrder.portrait",
        "a turn's portrait",
        "rounded-full bg-plate-hi",
    ),
    (
        "RpgTurnOrder.rule",
        "the rule leading to the round number",
        "bg-linear-to-r from-transparent to-rim",
    ),
    (
        "RpgTurnOrder.round",
        "the round number",
        "text-lg text-gold",
    ),
    (
        "RpgTurnOrder.rule-end",
        "the rule trailing from the round number",
        "bg-linear-to-l from-transparent to-rim",
    ),
    (
        "RpgWorldMap.legend-player",
        "the player's mark in the legend",
        "rounded-full bg-hud-accent",
    ),
    (
        "RpgWorldMap.legend-quest",
        "a quest's mark in the legend",
        "rotate-45 bg-gold",
    ),
    (
        "RpgWorldMap.legend-danger",
        "a danger's mark in the legend",
        "stroke-danger",
    ),
    (
        "RpgWorldMap.legend-waypoint",
        "a waypoint's mark in the legend",
        "rounded-full border-thick border-hud-accent",
    ),
    ("RpgWorldMap.frame", "the map's ink", "text-fg"),
    (
        "RpgWorldMap.marker",
        "a marker's button; stays opaque when disabled",
        "disabled:opacity-100",
    ),
    (
        "RpgWorldMap.selection",
        "the glow ring round the selected marker",
        "rounded-full shadow-glow-lg shadow-gold ring-regular ring-rim-strong",
    ),
    (
        "RpgWorldMap.player",
        "the player's marker disc",
        "rounded-full bg-hud-accent shadow-glow-lg ring-marker ring-entry-grain",
    ),
    (
        "RpgWorldMap.player-arrow",
        "the player's heading arrow",
        "rotate-35 stroke-hud-accent-fg",
    ),
    (
        "RpgWorldMap.quest",
        "a quest marker's diamond",
        "rotate-45 bg-linear-to-b from-gold-hi via-gold to-gold",
    ),
    (
        "RpgWorldMap.quest-bang",
        "the stroke of a quest marker's exclamation",
        "bg-gold-fg",
    ),
    (
        "RpgWorldMap.quest-dot",
        "the dot of a quest marker's exclamation",
        "bg-gold-fg",
    ),
    (
        "RpgWorldMap.danger",
        "a danger marker's triangle",
        "stroke-3 stroke-danger",
    ),
    (
        "RpgWorldMap.danger-bang",
        "the stroke of a danger marker's exclamation",
        "bg-foe-fg",
    ),
    (
        "RpgWorldMap.danger-dot",
        "the dot of a danger marker's exclamation",
        "bg-foe-fg",
    ),
    (
        "RpgWorldMap.waypoint",
        "a waypoint marker's disc",
        "rounded-full bg-hud-accent shadow-glow",
    ),
    (
        "RpgWorldMap.waypoint-core",
        "a waypoint marker's centre",
        "rounded-full bg-tile",
    ),
    (
        "RpgWorldMap.label",
        "a marker's name, larger when selected",
        "text-sm font-semibold group-data-selected/marker:text-base",
    ),
    (
        "RpgWorldMap.here-mark",
        "the you-are-here mark",
        "rounded-full bg-hud-accent shadow-glow",
    ),
    ("RpgWorldMap.here", "the you-are-here name", "text-caption"),
    (
        "RpgWorldMap.legend",
        "the legend's type",
        "text-caption @max-reflow/world-map-body:text-sm",
    ),
    (
        "RpgWorldMap.legend-label",
        "a legend entry's name",
        "text-caption @max-reflow/world-map-body:text-sm",
    ),
];
