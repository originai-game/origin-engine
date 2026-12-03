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
        "font-display text-4xl leading-flat font-bold uppercase text-fg @max-reflow/character-body:text-2xl",
    ),
    (
        "RpgCharacter.line",
        "the line under the name (class, level)",
        "text-base leading-snug font-semibold text-gold",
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
        "bg-radial from-hud-accent/25 via-hud-accent/5 to-transparent",
    ),
    (
        "RpgCharacter.stage",
        "the figure's stage between the equipment columns",
        "rounded-card",
    ),
    (
        "RpgCharacter.pedestal",
        "the lit floor the figure stands on",
        "bg-radial from-hud-accent/40 via-hud-accent/10 to-transparent to-70%",
    ),
    (
        "RpgCharacter.slot-label",
        "an equipment slot's name beside its tile",
        "font-display text-xl leading-tight font-bold uppercase text-fg group-data-empty/slot:text-fg-muted group-data-selected/slot:text-gold",
    ),
    (
        "RpgCharacter.slot-rarity",
        "the rarity of what a slot holds, or Empty",
        "text-sm font-semibold uppercase tracking-wide text-fg-muted data-rarity-uncommon:text-uncommon data-rarity-rare:text-rare data-rarity-epic:text-epic data-rarity-legendary:text-gold data-rarity-mythic:text-mythic",
    ),
    (
        "RpgCharacter.figure-icon",
        "the glyph in place of a missing figure",
        "text-fg-muted opacity-soft",
    ),
    (
        "RpgCharacter.attributes",
        "the attribute grid and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgCharacter.attribute",
        "an attribute's cell",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgCharacter.attribute-icon",
        "an attribute's glyph",
        "text-gold",
    ),
    (
        "RpgCharacter.attribute-label",
        "an attribute's name",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "RpgCharacter.attribute-value",
        "an attribute's figure",
        "font-display text-3xl leading-tight font-bold tabular-nums text-fg",
    ),
    ("RpgCombo.frame", "the combo readout's ink", "text-fg"),
    (
        "RpgCombo.count",
        "the combo count, popping on each hit",
        "text-8xl leading-flat italic group-data-compact/dock-rpg-combo:text-4xl animate-pop",
    ),
    (
        "RpgCombo.label",
        "the combo's word",
        "text-title font-bold italic tracking-label uppercase group-data-compact/dock-rpg-combo:text-caption",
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
        "text-xs font-semibold tracking-label uppercase text-hud-accent-ink group-data-compact/dock-rpg-combo:tracking-normal",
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
        "font-display text-lg font-bold uppercase",
    ),
    (
        "RpgCompanions.fallen",
        "what greys out when a companion has fallen",
        "group-data-fallen/member:grayscale",
    ),
    (
        "RpgCompanions.name",
        "a companion's name",
        "font-display text-xl font-bold group-data-compact/dock-rpg-companions:text-base",
    ),
    (
        "RpgCompanions.fallen-label",
        "the Fallen word on a companion",
        "text-sm font-bold uppercase text-danger",
    ),
    (
        "RpgCompanions.key",
        "the key that commands a companion",
        "text-sm",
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
        "RpgExperience.crest",
        "the level's octagon crest",
        "clip-octagon bg-linear-to-b from-xp to-plate-lo surface-bevel shadow-glow-sm shadow-xp/60",
    ),
    (
        "RpgExperience.level",
        "the level on its crest",
        "font-display text-3xl leading-flat font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "RpgExperience.track",
        "the experience bar's ticked track",
        "rounded-capsule bg-track surface-ticks shadow-plate inset-ring-hairline inset-ring-rim",
    ),
    (
        "RpgExperience.fill",
        "the experience bar's fill",
        "rounded-capsule bg-xp surface-ticks shadow-glow shadow-xp",
    ),
    (
        "RpgExperience.label",
        "the share of the way to the next level",
        "font-display text-2xl font-bold tabular-nums text-stage-fg text-shadow-lift",
    ),
    ("RpgHints.key", "a hint's key cap", "text-base"),
    (
        "RpgHints.label",
        "a hint's action word",
        "text-base font-bold uppercase text-stage-fg text-shadow-lift",
    ),
    (
        "RpgHits.hit",
        "a hit number popping in; later ones fade behind the lead",
        "animate-pop transition duration-fast exit:opacity-0 data-later:opacity-soft data-third:opacity-quiet",
    ),
    (
        "RpgHits.call",
        "a hit's call-out (Critical, Weak point)",
        "text-lg font-bold uppercase text-gold text-shadow-lift group-data-compact/dock-rpg-hits:text-sm",
    ),
    (
        "RpgHits.amount",
        "a hit's amount, by kind (critical, burn, heal, miss)",
        "font-display text-display-md leading-none font-bold tabular-nums group-data-critical/hits:text-display-xl group-data-critical/hits:italic group-data-critical/hits:text-gold group-data-burn/hits:text-legendary group-data-heal/hits:text-success group-data-compact/dock-rpg-hits:text-title group-data-compact/dock-rpg-hits:data-critical:text-4xl",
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
        "font-display text-2xl leading-tight font-bold text-fg group-data-compact/dock-rpg-leader:text-lg",
    ),
    (
        "RpgLeader.level",
        "the leader's level",
        "text-sm font-bold text-hud-accent-ink",
    ),
    (
        "RpgLeader.health",
        "the leader's health; data-low turns it to danger",
        "font-display text-2xl leading-none font-bold tabular-nums text-fg data-low:text-danger group-data-compact/dock-rpg-leader:text-lg",
    ),
    (
        "RpgLeader.health-max",
        "the leader's health maximum",
        "font-display text-lg font-bold tabular-nums text-fg-muted group-data-compact/dock-rpg-leader:text-sm",
    ),
    (
        "RpgLockOn.reticle",
        "the lock-on reticle, popping in when the lock lands",
        "animate-pop",
    ),
    (
        "RpgLockOn.bracket",
        "a stroke of a corner bracket round the target",
        "rounded-capsule bg-hud-accent-ink shadow-glow shadow-hud-accent",
    ),
    (
        "RpgLockOn.ring",
        "the thin ring inside the brackets",
        "rounded-full border-regular border-hud-accent/70 shadow-glow-sm shadow-hud-accent/50",
    ),
    (
        "RpgLockOn.core",
        "the diamond at the reticle's centre",
        "rotate-45 bg-hud-accent-hi shadow-glow shadow-hud-accent animate-pulse",
    ),
    (
        "RpgLockOn.plate",
        "the plate under the reticle holding the target's name and bar",
        "px-2.5 py-1.5 rounded-card bg-stage/85 inset-ring-hairline inset-ring-stage-border shadow-plate",
    ),
    (
        "RpgLockOn.level",
        "the target's level or rank",
        "text-sm font-bold tabular-nums text-foe-ink text-shadow-lift",
    ),
    (
        "RpgLockOn.name",
        "the target's name",
        "font-display text-xl leading-tight font-bold uppercase text-stage-fg text-shadow-lift",
    ),
    (
        "RpgLockOn.track",
        "the target's health track",
        "rounded-capsule bg-track inset-ring-hairline inset-ring-rim",
    ),
    (
        "RpgLockOn.fill",
        "the target's health fill",
        "rounded-capsule bg-linear-to-b from-danger-hi to-foe shadow-glow-sm shadow-foe/60",
    ),
    ("RpgLootFeed.frame", "the loot feed's ink", "text-fg"),
    (
        "RpgLootFeed.item",
        "a loot line sliding in and fading out",
        "transition duration-base ease-out starting:opacity-0 starting:translate-y-sm exit:opacity-0",
    ),
    (
        "RpgMenuBar.frame",
        "the menu bar's band: a dark strip with a lit lower edge",
        "py-1.5 bg-linear-to-b from-glass-hi to-glass-lo surface-bevel text-fg shadow-panel border-b-regular border-hud-accent/40",
    ),
    (
        "RpgMenuBar.tab",
        "a menu tab; data-selected lights it",
        "rounded-card transition duration-control text-fg-muted hover:bg-hover hover:text-fg data-selected:bg-hud-accent/15 data-selected:text-fg",
    ),
    (
        "RpgMenuBar.icon",
        "a tab's glyph; lit when selected",
        "transition duration-control group-data-selected/tab:text-hud-accent-ink group-data-selected/tab:scale-lift",
    ),
    (
        "RpgMenuBar.label",
        "a tab's word",
        "font-display text-lg leading-tight font-bold uppercase",
    ),
    (
        "RpgMenuBar.alert",
        "the dot on a tab with something new",
        "rounded-full bg-gold shadow-glow-sm shadow-gold animate-pulse",
    ),
    (
        "RpgMenuBar.purse",
        "the purse figure at the bar's end",
        "px-3 py-1 rounded-capsule bg-well/70 inset-ring-hairline inset-ring-gold-border/60 font-display text-xl font-bold tabular-nums text-fg",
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
        "text-xs font-bold",
    ),
    (
        "RpgParty.level",
        "a member's level",
        "text-xs font-bold tabular-nums",
    ),
    (
        "RpgParty.name",
        "a member's name; muted when down",
        "font-display text-xl font-bold text-fg group-data-down/member:text-fg-muted",
    ),
    (
        "RpgPlaceCard.frame",
        "the place card: a gunmetal card with cut corners, a lit bevel and a gold rim",
        "rounded-panel corner-cut bg-linear-to-b from-glass-hi to-glass-lo surface-bevel text-fg shadow-panel inset-ring-regular inset-ring-gold-border/70 animate-pop",
    ),
    (
        "RpgPlaceCard.band",
        "the region art band at the card's head: a lit gradient under the picture",
        "bg-linear-to-br from-hud-accent/35 via-plate-hi to-plate-lo",
    ),
    (
        "RpgPlaceCard.band-icon",
        "the glyph on the band when there is no picture",
        "text-hud-accent-hi opacity-soft",
    ),
    (
        "RpgPlaceCard.picture-shade",
        "the shade rising over the band's foot",
        "bg-linear-to-t from-glass-hi to-transparent",
    ),
    (
        "RpgPlaceCard.region",
        "the region tag on the band",
        "px-2.5 py-0.5 rounded-capsule bg-stage/80 inset-ring-hairline inset-ring-stage-border text-stage-fg text-sm font-semibold",
    ),
    (
        "RpgPlaceCard.marker",
        "the hanging flag on a marked place's band",
        "rounded-b-card bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow shadow-gold/50",
    ),
    (
        "RpgPlaceCard.name",
        "the place's name",
        "font-display text-4xl leading-tight font-bold uppercase text-fg text-shadow-lift",
    ),
    (
        "RpgPlaceCard.level",
        "the suggested level tag",
        "px-2.5 py-0.5 rounded-capsule bg-danger/15 inset-ring-hairline inset-ring-danger-border text-danger text-sm font-bold tabular-nums",
    ),
    (
        "RpgPlaceCard.rule",
        "the gold rule under the name",
        "bg-linear-to-r from-gold via-gold/60 to-transparent",
    ),
    (
        "RpgPlaceCard.about",
        "the place's description",
        "text-base leading-normal text-fg-muted",
    ),
    (
        "RpgPlaceCard.mark",
        "the square flag button; gold-lit when the place is marked",
        "data-marked:text-gold data-marked:inset-ring-regular data-marked:inset-ring-gold-border",
    ),
    (
        "RpgPlaceCard.travel",
        "the Fast travel word on the gold plate",
        "text-base font-bold uppercase",
    ),
    (
        "RpgPlaceCard.cost",
        "the travel cost chip on the gold plate",
        "ms-1 px-2 py-0.5 rounded-capsule bg-shade/40 text-sm font-bold tabular-nums",
    ),
    (
        "RpgQuestDetail.frame",
        "the quest card's filigree, over its panel",
        "surface-filigree",
    ),
    (
        "RpgQuestDetail.band",
        "the art band at the card's head: a lit gradient under the scenery",
        "bg-linear-to-br from-gold/30 via-plate-hi to-plate-lo",
    ),
    (
        "RpgQuestDetail.band-glyph",
        "the faded emblem on a band without scenery",
        "text-gold opacity-quiet",
    ),
    (
        "RpgQuestDetail.band-shade",
        "the shade over the band's foot, under the name",
        "bg-linear-to-b from-transparent via-glass-lo/60 via-55% to-glass-lo",
    ),
    (
        "RpgQuestDetail.kind",
        "the quest's kind on a gold tag",
        "px-2.5 py-0.5 rounded-capsule bg-gold/20 inset-ring-hairline inset-ring-gold-border text-gold text-sm font-bold uppercase",
    ),
    (
        "RpgQuestDetail.name",
        "the quest's name",
        "font-display text-display-md leading-tight font-bold text-fg text-shadow-lift @max-reflow/quest-detail-body:text-3xl",
    ),
    (
        "RpgQuestDetail.giver",
        "who gives the quest and where",
        "text-base text-fg-muted text-shadow-soft",
    ),
    (
        "RpgQuestDetail.summary",
        "the quest's story so far",
        "text-reading leading-normal text-fg-muted",
    ),
    (
        "RpgQuestDetail.section",
        "a section heading (objectives, rewards)",
        "font-display text-xl font-bold uppercase text-gold pb-1 border-b border-gold-border/50",
    ),
    (
        "RpgQuestDetail.objective",
        "a checklist row: lit gold when it is the current stage, quiet when done, smaller for a task",
        "rounded-control bg-plate-lo/60 inset-ring-hairline inset-ring-border-muted data-current:bg-gold/10 data-current:inset-ring-gold-border data-current:shadow-glow-sm data-current:shadow-gold/30 data-step1:bg-transparent data-step1:inset-ring-0",
    ),
    (
        "RpgQuestDetail.check",
        "a checklist row's box: ticked in the success colour when done, gold when current",
        "rounded-control bg-well inset-ring-regular inset-ring-rim-strong text-success-fg group-data-current/obj:inset-ring-gold group-data-current/obj:shadow-glow-sm group-data-current/obj:shadow-gold group-data-done/obj:bg-success group-data-done/obj:inset-ring-success-border",
    ),
    (
        "RpgQuestDetail.objective-text",
        "a checklist row's text; muted and struck when done",
        "text-base font-semibold text-fg group-data-step1/obj:text-sm group-data-step1/obj:font-normal group-data-done/obj:text-fg-subtle group-data-done/obj:line-through",
    ),
    (
        "RpgQuestDetail.optional",
        "the Optional tag on a row",
        "px-2 py-0.5 rounded-capsule bg-info/15 text-info text-xs font-bold",
    ),
    (
        "RpgQuestDetail.progress",
        "a row's count",
        "font-display text-lg font-bold tabular-nums text-gold group-data-done/obj:text-success",
    ),
    (
        "RpgQuestDetail.aside",
        "the rewards and actions column",
        "bg-linear-to-b from-plate-lo/60 to-plate-lo",
    ),
    (
        "RpgQuestDetail.reward",
        "a reward's item tile",
        "corner-cut",
    ),
    ("RpgQuestDetail.reward-icon", "a reward's glyph", "text-fg"),
    (
        "RpgQuestDetail.reward-amount",
        "a reward's figure on its tile",
        "font-display text-lg font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "RpgQuestDetail.reward-name",
        "a reward's name under its tile",
        "text-sm font-semibold leading-snug text-fg",
    ),
    (
        "RpgQuestDetail.action-label",
        "an action button's word",
        "text-base font-bold uppercase",
    ),
    ("RpgSkills.frame", "the skill bar's ink", "text-fg"),
    (
        "RpgStats.frame",
        "the stats sheet's ink over its panel",
        "text-fg",
    ),
    (
        "RpgStats.hero",
        "the portrait column: a dark inset board",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "RpgStats.hero-glow",
        "the light behind the portrait",
        "bg-radial from-hud-accent/25 via-hud-accent/5 to-transparent",
    ),
    ("RpgStats.portrait", "the portrait's well", "rounded-card"),
    (
        "RpgStats.portrait-icon",
        "the glyph standing in for a missing portrait",
        "text-fg-muted opacity-soft",
    ),
    (
        "RpgStats.portrait-shade",
        "the shade rising over the portrait's foot",
        "bg-linear-to-t from-plate-lo to-transparent",
    ),
    (
        "RpgStats.points",
        "the unspent points tag on the portrait's foot",
        "px-3 py-1 rounded-capsule bg-linear-to-b from-gold-hi to-gold text-gold-fg text-sm font-bold shadow-glow shadow-gold/60",
    ),
    (
        "RpgStats.name",
        "the character's name",
        "font-display text-4xl leading-tight font-bold uppercase text-fg text-shadow-lift @max-reflow/stats-body:text-3xl",
    ),
    (
        "RpgStats.line",
        "the class and level line",
        "text-base font-semibold text-gold",
    ),
    (
        "RpgStats.attribute",
        "an attribute's medallion card",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:inset-ring-rim-strong",
    ),
    (
        "RpgStats.medallion",
        "an attribute's octagonal medallion",
        "clip-octagon bg-linear-to-b from-gold-hi via-gold to-gold-fill surface-bevel shadow-glow-sm shadow-gold/40",
    ),
    (
        "RpgStats.medallion-icon",
        "an attribute's glyph in its medallion",
        "text-gold-fg",
    ),
    (
        "RpgStats.attribute-value",
        "an attribute's big figure",
        "font-display text-4xl leading-flat font-bold tabular-nums text-fg text-shadow-lift @max-reflow/stats-body:text-3xl",
    ),
    (
        "RpgStats.attribute-label",
        "an attribute's name",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "RpgStats.attribute-bonus",
        "what gear or effects add to an attribute; a penalty in danger",
        "text-sm font-bold tabular-nums text-success group-data-down/attr:text-danger",
    ),
    (
        "RpgStats.group",
        "a derived-stat section's board",
        "px-3 py-2.5 rounded-card bg-well/60 inset-ring-hairline inset-ring-well-rim",
    ),
    (
        "RpgStats.group-title",
        "a derived-stat section's title",
        "font-display text-lg leading-tight font-bold uppercase text-fg pb-1 border-b border-border-muted",
    ),
    (
        "RpgStats.stat",
        "a derived stat's cell; data-up and data-down tint its edge",
        "rounded-control bg-plate-lo/70 inset-ring-hairline inset-ring-border-muted data-up:inset-ring-success-border data-down:inset-ring-danger-border",
    ),
    (
        "RpgStats.stat-icon",
        "a derived stat's glyph",
        "text-fg-muted group-data-up/stat:text-success group-data-down/stat:text-danger",
    ),
    (
        "RpgStats.stat-value",
        "a derived stat's figure; raised in success, lowered in danger",
        "font-display text-2xl leading-tight font-bold tabular-nums text-fg group-data-up/stat:text-success group-data-down/stat:text-danger",
    ),
    (
        "RpgStats.stat-label",
        "a derived stat's name",
        "text-xs font-semibold text-fg-muted",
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
        "text-xl text-gold",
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
        "text-base font-bold text-shadow-lift group-data-selected/marker:text-xl",
    ),
    (
        "RpgWorldMap.here-mark",
        "the you-are-here mark",
        "rounded-full bg-hud-accent shadow-glow",
    ),
    (
        "RpgWorldMap.here",
        "the you-are-here name",
        "text-base font-bold",
    ),
    (
        "RpgWorldMap.legend",
        "the legend's type",
        "text-base @max-reflow/world-map-body:text-sm",
    ),
    (
        "RpgWorldMap.legend-label",
        "a legend entry's name",
        "text-base @max-reflow/world-map-body:text-sm",
    ),
];
