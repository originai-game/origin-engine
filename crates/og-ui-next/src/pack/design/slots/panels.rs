//! Quests, dialogue and progression: menus, journals, conversations, level paths, reveals, daily rewards and quests, the pass and achievements.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Menu.back-label",
        "the back row's label",
        "text-lg leading-snug font-semibold",
    ),
    (
        "Menu.entry-label",
        "an entry's label",
        "text-lg leading-snug font-semibold",
    ),
    (
        "Menu.heading",
        "a heading in the menu",
        "font-display text-lg font-bold text-gold",
    ),
    ("Menu.icon", "the menu's icons", "text-accent-ink"),
    (
        "Menu.key",
        "a shortcut's key in the menu",
        "tabular-nums text-sm font-bold",
    ),
    (
        "Menu.mark",
        "the check mark of a checked entry",
        "bg-accent rotate-45",
    ),
    (
        "Menu.row",
        "a row of the menu: ink, hover and motion",
        "transition duration-control text-fg-muted hover:bg-surface-hover hover:text-fg hover:inset-shadow-bar hover:inset-shadow-accent focus-visible:bg-surface-hover focus-visible:text-fg focus-visible:inset-shadow-bar focus-visible:inset-shadow-accent active:bg-surface-hover active:text-fg active:inset-shadow-bar active:inset-shadow-accent disabled:bg-transparent disabled:shadow-none disabled:text-fg-subtle data-danger:text-danger data-danger:hover:text-danger data-danger:focus-visible:text-danger disabled:data-danger:text-fg-subtle",
    ),
    (
        "Menu.rule",
        "a dividing rule in the menu",
        "bg-border-muted",
    ),
    (
        "Menu.surface",
        "the menu's shadow over its panel",
        "shadow-overlay",
    ),
    (
        "QuestJournal.crest",
        "the octagon compass crest at the head of the quest journal",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "QuestJournal.title",
        "the quest journal's title in its header",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "Conversation.box",
        "the dialogue box: a dark cut board along the foot of the screen with a bevel and a lit top edge",
        "rounded-panel corner-cut bg-linear-to-b from-glass-hi to-glass-lo surface-bevel text-fg shadow-panel inset-ring-regular inset-ring-border-strong",
    ),
    (
        "Conversation.continue",
        "the continue arrow: pulses while waiting, hidden while the line is still typing",
        "text-gold animate-pulse data-typing:opacity-0",
    ),
    (
        "Conversation.line",
        "the spoken line in large type; narration in italics and muted",
        "text-2xl leading-relaxed font-semibold text-fg @max-reflow/conversation-body:text-xl data-narration:italic data-narration:text-fg-muted",
    ),
    (
        "Conversation.nameplate",
        "the speaker's name plate on the box's top edge",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg surface-bevel shadow-glow-sm shadow-gold/40",
    ),
    (
        "Conversation.number",
        "a reply's number on a diamond",
        "bg-well text-fg-muted inset-ring-hairline inset-ring-rim group-data-selected/row:bg-gold group-data-selected/row:text-gold-fg",
    ),
    (
        "Conversation.portrait",
        "the speaker's portrait bust breaking out of the box",
        "bg-well shadow-plate inset-ring-regular inset-ring-gold/60",
    ),
    (
        "Conversation.reply",
        "a reply plate: dark, lit and edged in gold when chosen, greyed once used",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 hover:translate-x-xs focus-visible:@Focus.ring data-selected:from-select-hi data-selected:to-select-lo data-selected:inset-ring-regular data-selected:inset-ring-gold data-selected:shadow-glow-sm data-selected:shadow-gold/40 data-used:text-fg-subtle",
    ),
    (
        "Conversation.sheen",
        "the lit line along the top of the box",
        "bg-linear-to-r from-transparent via-gold/60 to-transparent",
    ),
    (
        "Conversation.speaker",
        "the speaker's name",
        "font-display text-2xl font-bold uppercase leading-tight whitespace-nowrap",
    ),
    (
        "ConversationBacklog.mark",
        "a speaker's initial on an octagon mark beside the line",
        "bg-linear-to-b from-raised-hi to-raised-lo text-gold inset-ring-hairline inset-ring-gold/50 group-data-narration/row:text-fg-muted group-data-narration/row:inset-ring-border group-data-playing/row:from-gold-hi group-data-playing/row:to-gold group-data-playing/row:text-gold-fg",
    ),
    (
        "ConversationBacklog.entry",
        "a line of the history: a dark plate, lit gold while it replays, quieter for narration",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg inset-ring-hairline inset-ring-border transition duration-control data-playing:from-select-hi data-playing:to-select-lo data-playing:inset-ring-regular data-playing:inset-ring-gold data-playing:shadow-glow-sm data-playing:shadow-gold/40 data-narration:opacity-90",
    ),
    (
        "ConversationBacklog.header",
        "the conversation history's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "ConversationBacklog.rail",
        "the leading bar of a line: gold, pulsing while it replays",
        "bg-gold/50 group-data-narration/row:bg-border group-data-playing/row:bg-gold group-data-playing/row:animate-pulse",
    ),
    (
        "ConversationBacklog.root",
        "the conversation history's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "ConversationBacklog.speaker",
        "the speaker's name in the conversation history",
        "font-display text-lg font-bold text-gold data-narration:text-fg-muted",
    ),
    (
        "ConversationBacklog.status",
        "a status line in the conversation history",
        "text-sm text-fg-muted",
    ),
    (
        "ConversationBacklog.text",
        "message text in the conversation history",
        "text-lg leading-relaxed text-fg data-narration:text-fg-muted data-narration:italic",
    ),
    (
        "ConversationBacklog.title",
        "the conversation history's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "QuestLog.chevron",
        "a chevron in the quest log",
        "text-gold",
    ),
    (
        "QuestLog.fresh",
        "the new-quest badge's entrance",
        "animate-pop",
    ),
    ("QuestLog.group", "a quest group heading", "text-fg-muted"),
    (
        "QuestLog.group-label",
        "a quest group's label",
        "font-display text-lg font-bold text-gold group-data-done/heading:text-fg-subtle",
    ),
    (
        "QuestLog.group-mark",
        "a quest group's mark",
        "bg-gold data-done:bg-fg-subtle",
    ),
    (
        "QuestLog.header",
        "the quest log's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "QuestLog.marker",
        "a quest's tracked or done mark",
        "text-fg rotate-45 inset-ring-regular inset-ring-fg-subtle data-tracked:bg-gold data-tracked:shadow-glow data-tracked:shadow-gold data-tracked:ring-thick data-tracked:ring-glow data-done:bg-success data-done:shadow-none",
    ),
    (
        "QuestLog.medallion",
        "a quest's type glyph on its octagon medallion: lit gold while tracked, quiet once done",
        "bg-linear-to-b from-raised-hi to-raised-lo text-gold inset-ring-hairline inset-ring-gold/50 data-tracked:from-gold-hi data-tracked:to-gold data-tracked:text-gold-fg data-tracked:shadow-glow-sm data-tracked:shadow-gold/60 data-done:from-surface data-done:to-surface data-done:text-fg-subtle data-done:inset-ring-border",
    ),
    (
        "QuestLog.detail",
        "the region or level line under a quest's name",
        "text-sm text-fg-muted group-data-done/row:text-fg-subtle",
    ),
    (
        "QuestLog.progress",
        "the track of a quest's progress bar",
        "rounded-capsule bg-well",
    ),
    (
        "QuestLog.progress-fill",
        "the filled part of a quest's progress bar",
        "rounded-capsule bg-linear-to-r from-gold to-gold-hi shadow-glow-sm shadow-gold/50",
    ),
    (
        "QuestLog.name",
        "a name in the quest log",
        "text-lg font-semibold group-data-done/row:text-fg-subtle group-data-done/row:line-through",
    ),
    (
        "QuestLog.quest",
        "a quest row: ink, hover and motion",
        "text-fg transition duration-control rounded-card bg-linear-to-b from-plate-hi/70 to-plate-lo/70 inset-ring-hairline inset-ring-border hover:brightness-110 active:scale-press focus-visible:@Focus.ring",
    ),
    (
        "QuestLog.quest-state",
        "a quest row's states over the pack's row",
        "data-selected:from-select-hi data-selected:to-select-lo data-selected:inset-ring-regular data-selected:inset-ring-gold data-selected:shadow-glow-sm data-selected:shadow-gold/40 data-done:text-fg-subtle",
    ),
    (
        "QuestLog.root",
        "the quest log's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "QuestLog.title",
        "the quest log's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "Reveal.root",
        "the reward ceremony's own ink and states, over its stage",
        "text-stage-fg disabled:text-stage-muted",
    ),
    (
        "Reveal.stage",
        "the dark spotlight stage behind the ceremony",
        "rounded-panel bg-stage bg-radial from-stage-raised via-stage to-stage",
    ),
    (
        "Reveal.kicker",
        "where the rewards come from",
        "text-base font-semibold text-stage-muted",
    ),
    (
        "Reveal.title",
        "the ceremony's title",
        "font-display text-display-sm font-bold uppercase tracking-md leading-tight text-stage-fg text-shadow-lift",
    ),
    (
        "Reveal.body",
        "the line under the sealed prize",
        "text-lg text-stage-muted",
    ),
    (
        "Reveal.status",
        "the opening or loading words",
        "font-display text-2xl font-bold uppercase tracking-md text-gold animate-pulse",
    ),
    (
        "Reveal.rays",
        "the turning rays behind the prize",
        "rounded-full bg-conic from-gold/30 via-transparent via-8% to-transparent opacity-soft animate-[spin_20000ms]",
    ),
    (
        "Reveal.glow",
        "the radial light behind the prize, by its rarity",
        "rounded-full bg-radial from-gold/45 via-gold/12 to-transparent to-70%",
    ),
    (
        "Reveal.glow.common",
        "the radial light behind the prize, by its rarity, common",
        "from-common/45 via-common/12",
    ),
    (
        "Reveal.glow.uncommon",
        "the radial light behind the prize, by its rarity, uncommon",
        "from-uncommon/45 via-uncommon/12",
    ),
    (
        "Reveal.glow.rare",
        "the radial light behind the prize, by its rarity, rare",
        "from-rare/45 via-rare/12",
    ),
    (
        "Reveal.glow.epic",
        "the radial light behind the prize, by its rarity, epic",
        "from-epic/45 via-epic/12",
    ),
    (
        "Reveal.glow.legendary",
        "the radial light behind the prize, by its rarity, legendary",
        "from-legendary/45 via-legendary/12",
    ),
    (
        "Reveal.glow.mythic",
        "the radial light behind the prize, by its rarity, mythic",
        "from-mythic/45 via-mythic/12",
    ),
    (
        "Reveal.emblem",
        "the prize medallion, by its rarity",
        "clip-octagon bg-linear-to-b from-gold/60 to-shade-deep surface-bevel surface-lip inset-ring-thick inset-ring-gold shadow-glow-lg shadow-gold/55 text-stage-fg",
    ),
    (
        "Reveal.emblem.common",
        "the prize medallion, by its rarity, common",
        "from-common/60 inset-ring-common shadow-common/55",
    ),
    (
        "Reveal.emblem.uncommon",
        "the prize medallion, by its rarity, uncommon",
        "from-uncommon/60 inset-ring-uncommon shadow-uncommon/55",
    ),
    (
        "Reveal.emblem.rare",
        "the prize medallion, by its rarity, rare",
        "from-rare/60 inset-ring-rare shadow-rare/55",
    ),
    (
        "Reveal.emblem.epic",
        "the prize medallion, by its rarity, epic",
        "from-epic/60 inset-ring-epic shadow-epic/55",
    ),
    (
        "Reveal.emblem.legendary",
        "the prize medallion, by its rarity, legendary",
        "from-legendary/60 inset-ring-legendary shadow-legendary/55",
    ),
    (
        "Reveal.emblem.mythic",
        "the prize medallion, by its rarity, mythic",
        "from-mythic/60 inset-ring-mythic shadow-mythic/55",
    ),
    (
        "Reveal.emblem-idle",
        "the prize waiting to be opened",
        "animate-breathe",
    ),
    (
        "Reveal.emblem-charge",
        "the prize charging and bursting open",
        "animate-charge",
    ),
    ("Reveal.emblem-icon", "the prize's icon", "text-stage-fg"),
    (
        "Reveal.reward",
        "a reward card's press target and motion",
        "transition duration-control hover:-translate-y-xxs hover:bg-transparent hover:shadow-none",
    ),
    (
        "Reveal.card",
        "a reward card: an opaque dark card so its art reads on any theme",
        "corner-cut rounded-card bg-linear-to-b from-stage-raised to-stage-surface surface-bevel shadow-float",
    ),
    (
        "Reveal.card-glow",
        "the light rising in a reward card, by its rarity",
        "bg-linear-to-t from-common/30 via-transparent to-transparent",
    ),
    (
        "Reveal.card-glow.common",
        "the light rising in a reward card, by its rarity, common",
        "from-common/45",
    ),
    (
        "Reveal.card-glow.uncommon",
        "the light rising in a reward card, by its rarity, uncommon",
        "from-uncommon/45",
    ),
    (
        "Reveal.card-glow.rare",
        "the light rising in a reward card, by its rarity, rare",
        "from-rare/45",
    ),
    (
        "Reveal.card-glow.epic",
        "the light rising in a reward card, by its rarity, epic",
        "from-epic/45",
    ),
    (
        "Reveal.card-glow.legendary",
        "the light rising in a reward card, by its rarity, legendary",
        "from-legendary/45",
    ),
    (
        "Reveal.card-glow.mythic",
        "the light rising in a reward card, by its rarity, mythic",
        "from-mythic/45",
    ),
    (
        "Reveal.card-foot",
        "a reward card's name strip",
        "bg-shade-deep/60",
    ),
    ("Reveal.reward-icon", "a reward's icon", "text-stage-fg"),
    (
        "Reveal.reward-amount",
        "a reward's amount",
        "font-display text-3xl font-bold tabular-nums text-stage-fg text-shadow-lift",
    ),
    (
        "Reveal.reward-name",
        "a reward's name",
        "font-display text-lg font-bold leading-tight text-stage-fg",
    ),
    (
        "Reveal.reward-tier",
        "a reward's rarity in words",
        "text-sm font-bold uppercase tracking-md text-stage-muted text-shadow-lift",
    ),
    (
        "Reveal.reward-tier.common",
        "a reward's rarity in words, common",
        "text-common",
    ),
    (
        "Reveal.reward-tier.uncommon",
        "a reward's rarity in words, uncommon",
        "text-uncommon",
    ),
    (
        "Reveal.reward-tier.rare",
        "a reward's rarity in words, rare",
        "text-rare",
    ),
    (
        "Reveal.reward-tier.epic",
        "a reward's rarity in words, epic",
        "text-epic",
    ),
    (
        "Reveal.reward-tier.legendary",
        "a reward's rarity in words, legendary",
        "text-legendary",
    ),
    (
        "Reveal.reward-tier.mythic",
        "a reward's rarity in words, mythic",
        "text-mythic",
    ),
    (
        "Reveal.new",
        "the New banner on a fresh reward",
        "font-display text-sm font-bold uppercase tracking-md corner-cut bg-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "Reveal.total",
        "the game's total under the rewards",
        "font-display text-3xl font-bold tabular-nums text-gold text-shadow-lift",
    ),
    (
        "LevelPath.empty",
        "what a level path says when it has no levels",
        "text-base leading-4.5 text-fg bg-tile",
    ),
    (
        "LevelPath.banner",
        "a chapter's ribbon banner, held at the top while its levels scroll",
        "px-6 py-3 rounded-card corner-cut bg-linear-to-b from-gold-hi via-gold to-gold-fill surface-bevel surface-lip shadow-panel inset-ring-regular inset-ring-gold-border",
    ),
    (
        "LevelPath.chapter",
        "a chapter's name in its header",
        "font-display text-4xl font-bold leading-tight uppercase text-gold-fg text-shadow-soft @max-reflow/level-path-body:text-2xl",
    ),
    (
        "LevelPath.chapter-stars",
        "a chapter's star count capsule",
        "text-base bg-shade/40 text-gold-fg transition duration-control rounded-capsule",
    ),
    (
        "LevelPath.chapter-star",
        "a chapter's star icon",
        "text-gold-fg",
    ),
    (
        "LevelPath.chapter-count",
        "a chapter's stars earned of its total",
        "font-display text-xl font-bold tabular-nums",
    ),
    (
        "LevelPath.chapter-track",
        "a chapter's star line track",
        "rounded-capsule bg-shade/40",
    ),
    (
        "LevelPath.chapter-fill",
        "a chapter's star line fill",
        "rounded-capsule bg-linear-to-r from-fg to-fg/80 shadow-glow-sm",
    ),
    (
        "LevelPath.road",
        "a piece of road between levels; data-lit: up to the level to play",
        "bg-fg/70 shadow-plate ring-thick ring-shade-deep rounded-capsule surface-ticks data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent data-lit:shadow-glow-sm data-lit:shadow-gold/50",
    ),
    (
        "LevelPath.node",
        "a level's disc by its state (data-state-current:, data-state-locked:, data-state-open:, data-selected:)",
        "text-fg bg-linear-to-b from-layer-2 to-layer-1 surface-bevel shadow-float inset-ring-regular inset-ring-border-strong transition duration-control rounded-capsule data-state-current:text-hud-accent-fg data-state-current:from-hud-accent-hi data-state-current:to-hud-accent data-state-current:shadow-glow-lg data-state-current:ring-beacon data-state-current:ring-entry-grain data-state-current:inset-ring-thick data-state-current:inset-ring-knob data-state-current:animate-breathe data-state-locked:grayscale data-state-locked:text-fg-muted data-state-locked:from-layer-2 data-state-locked:to-layer-1 data-state-locked:shadow-plate data-state-locked:inset-ring-regular data-state-locked:inset-ring-border data-state-open:shadow-float data-state-open:inset-ring-thick data-state-open:inset-ring-hud-accent hover:shadow-float hover:inset-ring-regular hover:inset-ring-border-strong data-selected:inset-shadow-lit data-selected:ring-marker data-selected:ring-knob data-selected:inset-ring-regular data-selected:inset-ring-border-strong focus-visible:ring-marker focus-visible:ring-rim-strong focus-visible:inset-ring-regular focus-visible:inset-ring-border-strong",
    ),
    (
        "LevelPath.number",
        "a level's number on its disc",
        "font-display text-5xl leading-flat font-bold tabular-nums text-shadow-lift text-shadow-bg group-data-state-current/node:text-7xl group-data-state-current/node:text-shadow-none",
    ),
    ("LevelPath.lock", "a locked node's lock", "text-fg-muted"),
    (
        "LevelPath.stars",
        "the capsule of stars at a done level's foot",
        "bg-linear-to-b from-plate-hi to-plate-lo shadow-plate rounded-capsule",
    ),
    (
        "LevelPath.star",
        "a done level's star; data-lit: when earned",
        "text-fg-muted data-lit:text-gold",
    ),
    (
        "LevelPath.tag",
        "the Open or Selected word under a level",
        "font-bold text-sm leading-loose text-fg uppercase bg-tile rounded-control",
    ),
    (
        "LevelPath.play",
        "the Play plate under the level to play",
        "font-display font-bold uppercase text-2xl text-gold-fg bg-linear-to-b from-gold-hi to-gold rounded-capsule shadow-glow shadow-gold/60 animate-breathe",
    ),
    (
        "QuestDetail.frame",
        "the quest card's filigree, over its panel",
        "surface-filigree",
    ),
    (
        "QuestDetail.band",
        "the art band at the card's head: a lit gradient under the scenery",
        "bg-linear-to-br from-gold/30 via-plate-hi to-plate-lo",
    ),
    (
        "QuestDetail.band-glyph",
        "the faded emblem on a band without scenery",
        "text-gold opacity-quiet",
    ),
    (
        "QuestDetail.band-shade",
        "the shade over the band's foot, under the name",
        "bg-linear-to-b from-transparent via-glass-lo/60 via-55% to-glass-lo",
    ),
    (
        "QuestDetail.kind",
        "the quest's kind on a gold tag",
        "px-2.5 py-0.5 rounded-capsule bg-gold/20 inset-ring-hairline inset-ring-gold-border text-gold text-sm font-bold uppercase",
    ),
    (
        "QuestDetail.name",
        "the quest's name",
        "font-display text-display-md leading-tight font-bold text-fg text-shadow-lift @max-reflow/quest-detail-body:text-3xl",
    ),
    (
        "QuestDetail.giver",
        "who gives the quest and where",
        "text-base text-fg-muted text-shadow-soft",
    ),
    (
        "QuestDetail.summary",
        "the quest's story so far",
        "text-reading leading-normal text-fg-muted",
    ),
    (
        "QuestDetail.section",
        "a section heading (objectives, rewards)",
        "font-display text-xl font-bold uppercase text-gold pb-1 border-b border-gold-border/50",
    ),
    (
        "QuestDetail.objective",
        "a checklist row: lit gold when it is the current stage, quiet when done, smaller for a task",
        "rounded-control bg-plate-lo/60 inset-ring-hairline inset-ring-border-muted data-current:bg-gold/10 data-current:inset-ring-gold-border data-current:shadow-glow-sm data-current:shadow-gold/30 data-step1:bg-transparent data-step1:inset-ring-0",
    ),
    (
        "QuestDetail.check",
        "a checklist row's box: ticked in the success colour when done, gold when current",
        "rounded-control bg-well inset-ring-regular inset-ring-rim-strong text-success-fg group-data-current/obj:inset-ring-gold group-data-current/obj:shadow-glow-sm group-data-current/obj:shadow-gold group-data-done/obj:bg-success group-data-done/obj:inset-ring-success-border",
    ),
    (
        "QuestDetail.objective-text",
        "a checklist row's text; muted and struck when done",
        "text-base font-semibold text-fg group-data-step1/obj:text-sm group-data-step1/obj:font-normal group-data-done/obj:text-fg-subtle group-data-done/obj:line-through",
    ),
    (
        "QuestDetail.optional",
        "the Optional tag on a row",
        "px-2 py-0.5 rounded-capsule bg-info/15 text-info text-xs font-bold",
    ),
    (
        "QuestDetail.progress",
        "a row's count",
        "font-display text-lg font-bold tabular-nums text-gold group-data-done/obj:text-success",
    ),
    (
        "QuestDetail.aside",
        "the rewards and actions column",
        "bg-linear-to-b from-plate-lo/60 to-plate-lo",
    ),
    ("QuestDetail.reward", "a reward's item tile", "corner-cut"),
    ("QuestDetail.reward-icon", "a reward's glyph", "text-fg"),
    (
        "QuestDetail.reward-amount",
        "a reward's figure on its tile",
        "font-display text-lg font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "QuestDetail.reward-name",
        "a reward's name under its tile",
        "text-sm font-semibold leading-snug text-fg",
    ),
    (
        "QuestDetail.action-label",
        "an action button's word",
        "text-base font-bold uppercase",
    ),
    (
        "DailyRewards.root",
        "the login calendar's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "DailyRewards.header",
        "the calendar's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "DailyRewards.title",
        "the calendar's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "DailyRewards.refresh",
        "the time until the next day",
        "text-sm font-semibold tabular-nums text-fg-muted",
    ),
    (
        "DailyRewards.cell",
        "a day tile: its plate and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control",
    ),
    (
        "DailyRewards.cell.today",
        "today's tile: lit gold, raised and glowing",
        "bg-linear-to-b from-gold-surface to-plate-lo inset-ring-thick inset-ring-gold shadow-glow-lg shadow-gold/50",
    ),
    (
        "DailyRewards.cell.milestone",
        "a grand-prize tile in epic light",
        "bg-linear-to-b from-epic/40 to-plate-lo inset-ring-regular inset-ring-epic shadow-glow-md shadow-epic/45",
    ),
    (
        "DailyRewards.cell.claimed",
        "a claimed day: its reward dimmed under the stamp",
        "opacity-muted",
    ),
    (
        "DailyRewards.cell.missed",
        "a missed day: greyed",
        "grayscale opacity-dim",
    ),
    (
        "DailyRewards.today-glow",
        "the radial light behind today's reward",
        "bg-radial from-gold/35 via-gold/10 to-transparent to-75%",
    ),
    (
        "DailyRewards.day",
        "a day's label strip",
        "bg-shade-deep/40 group-data-current/cell:bg-gold-fill",
    ),
    (
        "DailyRewards.day-label",
        "a day's label",
        "font-display text-base font-bold uppercase tracking-md text-fg-muted",
    ),
    (
        "DailyRewards.milestone",
        "the grand prize banner",
        "font-display text-sm font-bold uppercase tracking-md corner-cut bg-epic text-epic-fg shadow-glow-sm shadow-epic/50",
    ),
    ("DailyRewards.icon", "a day's reward icon", "text-fg"),
    (
        "DailyRewards.amount",
        "a day's amount",
        "font-display text-2xl font-bold tabular-nums leading-none text-fg text-shadow-lift",
    ),
    (
        "DailyRewards.amount.today",
        "today's amount",
        "text-display-sm text-gold-hi",
    ),
    (
        "DailyRewards.status",
        "today's state words when not claimable",
        "font-display text-base font-bold uppercase tracking-md bg-gold-fill text-gold-fill-fg",
    ),
    (
        "DailyRewards.stamp",
        "the claimed stamp across a day",
        "font-display text-lg font-bold uppercase tracking-md bg-success text-success-fg shadow-plate ring-thick ring-success/40 -rotate-8 corner-cut animate-stamp",
    ),
    (
        "DailyRewards.missed",
        "the cross over a missed day",
        "text-danger",
    ),
    (
        "PassTrack.root",
        "the season pass's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "PassTrack.header",
        "the season pass's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "PassTrack.title",
        "the season pass's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "PassTrack.kicker",
        "the season and its clock",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "PassTrack.level",
        "the pass level on a gold hex",
        "clip-hex bg-linear-to-b from-gold-hi via-gold to-gold-fill text-gold-fill-fg surface-bevel surface-lip shadow-glow-md shadow-gold/50 inset-ring-regular inset-ring-gold-hi font-display text-display-sm font-bold tabular-nums",
    ),
    (
        "PassTrack.xp-track",
        "the XP bar's track",
        "rounded-capsule bg-track shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "PassTrack.xp-fill",
        "the XP bar's fill",
        "rounded-capsule bg-linear-to-r from-gold-fill to-gold-hi shadow-glow-sm shadow-gold/50 transition-layout duration-base",
    ),
    (
        "PassTrack.progress",
        "the XP figure",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "PassTrack.lane-label",
        "a lane's label",
        "font-display text-lg font-bold uppercase tracking-md corner-cut rounded-card",
    ),
    (
        "PassTrack.lane-label.premium",
        "the premium lane's label: gold",
        "bg-linear-to-b from-gold-hi via-gold to-gold-fill text-gold-fill-fg surface-bevel surface-lip shadow-glow-md shadow-gold/50 inset-ring-regular inset-ring-gold-hi",
    ),
    (
        "PassTrack.lane-label.free",
        "the free lane's label: steel",
        "bg-linear-to-b from-raised-hi to-raised-lo text-fg surface-bevel inset-ring-hairline inset-ring-border-strong",
    ),
    ("PassTrack.lane", "a tier's place in a lane", "rounded-card"),
    (
        "PassTrack.lane.premium",
        "a tier's place in the premium lane: gilded",
        "bg-linear-to-b from-gold/25 to-transparent",
    ),
    ("PassTrack.lane.free", "a tier's place in the free lane", ""),
    (
        "PassTrack.tile",
        "a reward tile: plate and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:brightness-110",
    ),
    (
        "PassTrack.tile.premium",
        "a premium reward tile: gold rim",
        "bg-linear-to-b from-gold-surface to-plate-lo inset-ring-regular inset-ring-gold-border surface-filigree",
    ),
    ("PassTrack.tile.free", "a free reward tile: steel", ""),
    (
        "PassTrack.tile.blank",
        "a tier with no reward in a lane",
        "rounded-card bg-well/40 inset-ring-hairline inset-ring-border-muted",
    ),
    ("PassTrack.tile-state", "a reward tile by state", ""),
    (
        "PassTrack.tile-state.ready",
        "a reward ready to claim: lit with a gold rim",
        "inset-ring-thick inset-ring-gold shadow-glow-md shadow-gold/50",
    ),
    (
        "PassTrack.tile-state.claimed",
        "a claimed reward tile",
        "opacity-muted",
    ),
    (
        "PassTrack.tile-state.locked",
        "a reward not reached yet",
        "",
    ),
    (
        "PassTrack.tile-selected",
        "the reward shown in the preview",
        "ring-regular ring-focus",
    ),
    ("PassTrack.reward-icon", "a reward's icon", "text-fg"),
    (
        "PassTrack.reward-icon.claimed",
        "a claimed reward's icon",
        "grayscale",
    ),
    (
        "PassTrack.reward-amount",
        "a reward's amount",
        "font-display text-xl font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "PassTrack.reward-name",
        "a reward's name",
        "text-sm font-semibold leading-tight text-fg",
    ),
    (
        "PassTrack.lock",
        "the lock on a sealed premium reward",
        "clip-octagon bg-shade-deep text-gold",
    ),
    (
        "PassTrack.stamp",
        "the claimed stamp",
        "font-display text-lg font-bold uppercase tracking-md bg-success text-success-fg shadow-plate ring-thick ring-success/40 -rotate-8 corner-cut animate-stamp",
    ),
    ("PassTrack.rail", "the tier rail between lanes", "bg-track"),
    (
        "PassTrack.rail.reached",
        "the tier rail once reached",
        "bg-gold shadow-glow-sm shadow-gold/40",
    ),
    (
        "PassTrack.tier",
        "a tier number on the rail",
        "clip-hex bg-well text-fg-muted font-display text-lg font-bold tabular-nums",
    ),
    (
        "PassTrack.tier.reached",
        "a reached tier number",
        "bg-raised-lo text-fg",
    ),
    (
        "PassTrack.tier.current",
        "the current tier number",
        "bg-linear-to-b from-gold-hi via-gold to-gold-fill text-gold-fill-fg surface-bevel surface-lip shadow-glow-md shadow-gold/50 inset-ring-regular inset-ring-gold-hi animate-breathe",
    ),
    (
        "PassTrack.preview",
        "the reward preview card",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "PassTrack.preview.premium",
        "the preview of a premium reward",
        "inset-ring-regular inset-ring-gold-border surface-filigree",
    ),
    (
        "PassTrack.preview-lane",
        "the preview's lane and tier",
        "font-display text-base font-bold uppercase tracking-md text-fg-muted",
    ),
    (
        "PassTrack.preview-lane.premium",
        "the preview's lane for a premium reward",
        "text-gold",
    ),
    (
        "PassTrack.preview-name",
        "the previewed reward's name",
        "font-display text-2xl font-bold text-fg",
    ),
    (
        "PassTrack.preview-amount",
        "the previewed reward's amount",
        "font-display text-3xl font-bold tabular-nums text-gold",
    ),
    (
        "PassTrack.reward-detail",
        "the previewed reward's detail",
        "text-sm text-fg-muted",
    ),
    (
        "PassTrack.locked",
        "why the previewed reward is locked",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "Achievements.root",
        "the trophy room's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Achievements.header",
        "the trophy room's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "Achievements.title",
        "the trophy room's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "Achievements.summary",
        "the overall count beside its ring",
        "font-display text-display-sm @max-reflow/achievements-body:text-3xl font-bold tabular-nums leading-flat text-gold text-shadow-lift",
    ),
    (
        "Achievements.card",
        "a medal card: its plate, hover lift and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:-translate-y-xxs hover:shadow-raise-hover",
    ),
    (
        "Achievements.card.ready",
        "a medal card whose reward waits: a gold rim and glow",
        "inset-ring-regular inset-ring-gold shadow-glow-md shadow-gold/45",
    ),
    (
        "Achievements.card.locked",
        "a locked medal card: dimmed",
        "opacity-muted",
    ),
    (
        "Achievements.ring-track",
        "the dark ring a medal's progress runs on",
        "rounded-full border-thick border-track",
    ),
    (
        "Achievements.ring",
        "a medal's progress ring, in its tier's colour",
        "rounded-full border-thick border-fg-muted",
    ),
    (
        "Achievements.ring.common",
        "a common medal's progress ring",
        "border-fg-muted",
    ),
    (
        "Achievements.ring.rare",
        "a rare medal's progress ring",
        "border-rare",
    ),
    (
        "Achievements.ring.epic",
        "an epic medal's progress ring",
        "border-epic",
    ),
    (
        "Achievements.ring.legendary",
        "a legendary medal's progress ring",
        "border-legendary",
    ),
    (
        "Achievements.ring.gold",
        "the overall progress ring",
        "border-gold",
    ),
    (
        "Achievements.medal",
        "a medal: an octagon in its tier's metal",
        "clip-octagon bg-linear-to-b from-raised-hi to-raised-lo surface-bevel text-fg",
    ),
    (
        "Achievements.medal.common",
        "a common medal: steel",
        "from-raised-hi to-raised-lo text-fg",
    ),
    (
        "Achievements.medal.rare",
        "a rare medal: blue enamel",
        "from-rare to-shade-deep text-rare-fg",
    ),
    (
        "Achievements.medal.epic",
        "an epic medal: violet enamel",
        "from-epic-hi to-epic text-epic-fg",
    ),
    (
        "Achievements.medal.legendary",
        "a legendary medal: gold",
        "from-gold-hi to-gold-fill text-gold-fill-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "Achievements.medal.locked",
        "a locked medal: dark and grey",
        "from-well to-shade-deep text-fg-subtle grayscale",
    ),
    (
        "Achievements.claimed",
        "the claimed stamp across a medal's foot",
        "font-display text-sm font-bold uppercase tracking-md bg-success text-success-fg shadow-plate -rotate-8 corner-cut animate-stamp",
    ),
    (
        "Achievements.name",
        "a medal's name",
        "font-display text-xl font-bold leading-tight text-fg",
    ),
    (
        "Achievements.description",
        "what a medal asks",
        "text-sm leading-snug text-fg-muted",
    ),
    (
        "Achievements.progress-text",
        "a medal's progress figure",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "Achievements.status",
        "a medal's unlock date or Locked",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "Achievements.status.unlocked",
        "an unlocked medal's date",
        "text-success",
    ),
    (
        "Achievements.tier",
        "a medal's tier on a small plate",
        "text-xs font-bold uppercase tracking-md corner-cut rounded-control bg-well text-fg-muted",
    ),
    (
        "Achievements.tier.common",
        "a common tier plate",
        "bg-well text-fg-muted",
    ),
    (
        "Achievements.tier.rare",
        "a rare tier plate",
        "bg-rare text-rare-fg",
    ),
    (
        "Achievements.tier.epic",
        "an epic tier plate",
        "bg-epic text-epic-fg",
    ),
    (
        "Achievements.tier.legendary",
        "a legendary tier plate",
        "bg-legendary text-legendary-fg",
    ),
    (
        "Achievements.rarity",
        "the share of players who hold it",
        "text-xs font-semibold tabular-nums text-fg-muted",
    ),
    (
        "Achievements.claim",
        "a medal's Claim button entrance",
        "animate-pop",
    ),
    (
        "DailyQuests.root",
        "the quest board's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "DailyQuests.header",
        "the quest board's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "DailyQuests.title",
        "the quest board's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "DailyQuests.refresh",
        "the reset clock",
        "text-sm font-semibold tabular-nums text-fg-muted",
    ),
    (
        "DailyQuests.row",
        "a quest plate: ground, hover and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:brightness-105",
    ),
    (
        "DailyQuests.row.done",
        "a done quest's plate: lit gold",
        "inset-ring-regular inset-ring-gold shadow-glow-sm shadow-gold/40",
    ),
    (
        "DailyQuests.row.claimed",
        "a claimed quest's plate: dimmed",
        "opacity-muted",
    ),
    (
        "DailyQuests.icon-well",
        "a quest's icon socket",
        "clip-octagon bg-tile shadow-sunk text-fg",
    ),
    (
        "DailyQuests.icon-well.done",
        "a done quest's icon socket",
        "bg-linear-to-b from-gold-hi to-gold-fill text-gold-fill-fg",
    ),
    (
        "DailyQuests.name",
        "a quest's name",
        "font-display text-xl font-bold leading-tight text-fg",
    ),
    (
        "DailyQuests.track",
        "a quest's progress track",
        "rounded-capsule bg-track shadow-sunk",
    ),
    (
        "DailyQuests.fill",
        "a quest's progress fill",
        "rounded-capsule bg-linear-to-r from-accent-lo to-accent-hi transition-layout duration-base",
    ),
    (
        "DailyQuests.fill.done",
        "a done quest's fill",
        "from-gold-fill to-gold-hi",
    ),
    (
        "DailyQuests.progress-text",
        "a quest's progress figure",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "DailyQuests.progress-text.done",
        "a done quest's progress figure",
        "text-gold",
    ),
    ("DailyQuests.reward", "a quest's prize tile", "text-fg"),
    (
        "DailyQuests.reward.claimed",
        "a claimed quest's prize tile",
        "grayscale opacity-dim",
    ),
    (
        "DailyQuests.reward-amount",
        "a prize's amount",
        "font-display text-lg font-bold tabular-nums leading-none text-fg text-shadow-lift",
    ),
    (
        "DailyQuests.claim",
        "a quest's Claim entrance",
        "animate-pop",
    ),
    (
        "DailyQuests.claimed",
        "the claimed stamp over a quest's reward",
        "font-display text-sm font-bold uppercase tracking-md bg-success text-success-fg shadow-plate ring-regular ring-success/40 -rotate-8 corner-cut animate-stamp",
    ),
];
