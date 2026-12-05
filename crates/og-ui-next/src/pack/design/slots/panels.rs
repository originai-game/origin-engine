//! Quests, dialogue and progression: menus, journals, conversations, level paths, reveals, daily rewards and quests, the pass and achievements.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Menu.back-label",
        "the back row's label",
        "@Type.label text-base",
    ),
    (
        "Menu.entry-label",
        "an entry's label",
        "@Type.label text-base",
    ),
    ("Menu.heading", "a heading in the menu", "@Type.kicker"),
    ("Menu.icon", "the menu's icons", "text-accent-ink"),
    (
        "Menu.mark",
        "the check mark of a checked entry",
        "@Surface.mark",
    ),
    (
        "Menu.row",
        "a row of the menu: ink, hover and motion",
        "@Surface.row transition duration-control hover:@Surface.row.selected focus-visible:@Surface.row.selected active:@Surface.row.selected disabled:bg-none disabled:shadow-none disabled:inset-shadow-none disabled:text-fg-subtle data-danger:text-danger disabled:data-danger:text-fg-subtle",
    ),
    ("Menu.rule", "a dividing rule in the menu", "@Surface.rule"),
    (
        "Conversation.box",
        "the dialogue box: a dark cut board along the foot of the screen with a bevel and a lit top edge",
        "@Surface.plate",
    ),
    (
        "Conversation.continue",
        "the continue arrow: pulses while waiting, hidden while the line is still typing",
        "@Surface.mark animate-pulse data-typing:opacity-0",
    ),
    (
        "Conversation.line",
        "the spoken line in large type; narration in italics and muted",
        "text-2xl leading-relaxed font-semibold text-fg @max-reflow/conversation-body:text-xl data-narration:italic data-narration:text-fg-muted",
    ),
    (
        "Conversation.nameplate",
        "the speaker's name plate on the box's top edge",
        "@Surface.plate @Surface.slot.selected border-regular",
    ),
    (
        "Conversation.portrait",
        "the speaker's portrait bust breaking out of the box",
        "@Surface.slot",
    ),
    (
        "Conversation.reply",
        "a reply plate: dark, lit and edged in gold when chosen, greyed once used",
        "@Surface.row transition duration-control hover:bg-hover hover:text-fg selected:@Surface.row.selected focus-visible:@Focus.ring data-used:text-fg-subtle",
    ),
    (
        "Conversation.speaker",
        "the speaker's name",
        "@Type.label text-xl text-fg whitespace-nowrap",
    ),
    (
        "ConversationBacklog.entry",
        "a line of the history: a dark plate, lit gold while it replays, quieter for narration",
        "@Surface.row transition duration-control selected:@Surface.row.selected",
    ),
    (
        "ConversationBacklog.speaker",
        "the speaker's name in the conversation history",
        "@Type.kicker data-narration:text-fg-subtle",
    ),
    (
        "ConversationBacklog.status",
        "a status line in the conversation history",
        "@Surface.well text-sm text-fg-muted",
    ),
    (
        "ConversationBacklog.text",
        "message text in the conversation history",
        "text-lg leading-relaxed text-fg data-narration:text-fg-muted data-narration:italic",
    ),
    (
        "QuestLog.fresh",
        "the new-quest badge's entrance",
        "@Type.kicker animate-pop",
    ),
    (
        "QuestLog.group",
        "a quest group heading",
        "@Type.kicker data-done:text-fg-subtle",
    ),
    (
        "QuestLog.marker",
        "a quest's tracked or done mark",
        "rotate-45 inset-ring-hairline inset-ring-fg-subtle data-tracked:@Surface.mark data-tracked:inset-ring-0 data-done:bg-fg-subtle data-done:inset-ring-0",
    ),
    (
        "QuestLog.detail",
        "the region or level line under a quest's name",
        "text-sm leading-none text-fg-subtle",
    ),
    (
        "QuestLog.name",
        "a name in the quest log",
        "font-display text-lg font-bold leading-tight group-data-done/row:line-through group-data-done/row:text-fg-subtle",
    ),
    (
        "QuestLog.quest",
        "a quest row: ink, hover and motion",
        "@Surface.row transition duration-control hover:bg-hover hover:text-fg selected:@Surface.row.selected focus-visible:@Focus.ring active:scale-press",
    ),
    (
        "Reveal.root",
        "the reward ceremony's own ink and states, over its stage",
        "text-stage-fg",
    ),
    (
        "Reveal.stage",
        "the dark spotlight stage behind the ceremony",
        "bg-radial from-stage-raised/85 via-stage/92 to-stage",
    ),
    (
        "Reveal.kicker",
        "where the rewards come from",
        "@Type.kicker text-hud-accent",
    ),
    (
        "Reveal.title",
        "the ceremony's title",
        "@Type.title @Type.stage text-4xl",
    ),
    (
        "Reveal.body",
        "the line under the sealed prize",
        "text-lg text-stage-muted",
    ),
    (
        "Reveal.status",
        "the opening or loading words",
        "@Type.label text-xl text-hud-accent animate-pulse",
    ),
    (
        "Reveal.rays",
        "the turning rays behind the prize",
        "rounded-full bg-conic from-accent/30 via-transparent via-8% to-transparent opacity-soft animate-[spin_20000ms]",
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
        "@Surface.slot rotate-45 shadow-glow-lg",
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
        "Reveal.reward-amount",
        "a reward's amount",
        "@Type.figure @Type.stage text-lg",
    ),
    (
        "Reveal.reward-name",
        "a reward's name",
        "@Type.stage font-display text-base font-bold leading-tight",
    ),
    (
        "Reveal.reward-tier",
        "a reward's rarity in words",
        "@Type.kicker @Type.stage text-stage-muted",
    ),
    (
        "Reveal.reward-tier.common",
        "a reward's rarity in words, common",
        "text-stage-common",
    ),
    (
        "Reveal.reward-tier.uncommon",
        "a reward's rarity in words, uncommon",
        "text-stage-uncommon",
    ),
    (
        "Reveal.reward-tier.rare",
        "a reward's rarity in words, rare",
        "text-stage-rare",
    ),
    (
        "Reveal.reward-tier.epic",
        "a reward's rarity in words, epic",
        "text-stage-epic",
    ),
    (
        "Reveal.reward-tier.legendary",
        "a reward's rarity in words, legendary",
        "text-stage-legendary",
    ),
    (
        "Reveal.reward-tier.mythic",
        "a reward's rarity in words, mythic",
        "text-stage-mythic",
    ),
    (
        "Reveal.new",
        "the New banner on a fresh reward",
        "@Type.kicker @Type.stage text-hud-accent",
    ),
    (
        "Reveal.total",
        "the game's total under the rewards",
        "@Type.figure text-3xl text-hud-accent",
    ),
    (
        "LevelPath.empty",
        "what a level path says when it has no levels",
        "text-base text-fg-muted",
    ),
    (
        "LevelPath.banner",
        "a chapter's ribbon banner, held at the top while its levels scroll",
        "@Surface.plate px-5 py-3",
    ),
    (
        "LevelPath.chapter",
        "a chapter's name in its header",
        "@Type.title text-2xl @max-reflow/level-path-body:text-xl",
    ),
    (
        "LevelPath.chapter-stars",
        "a chapter's star count capsule",
        "text-fg",
    ),
    (
        "LevelPath.chapter-star",
        "a chapter's star icon",
        "text-accent-ink",
    ),
    (
        "LevelPath.chapter-count",
        "a chapter's stars earned of its total",
        "@Type.figure text-lg",
    ),
    (
        "LevelPath.chapter-track",
        "a chapter's star line track",
        "@Surface.track",
    ),
    (
        "LevelPath.chapter-fill",
        "a chapter's star line fill",
        "@Surface.fill",
    ),
    (
        "LevelPath.road",
        "a piece of road between levels; data-lit: up to the level to play",
        "@Surface.track rounded-capsule data-lit:@Surface.fill",
    ),
    (
        "LevelPath.node",
        "a level's disc by its state (data-state-current:, data-state-locked:, data-state-open:, data-selected:)",
        "@Surface.slot transition duration-control hover:brightness-115 selected:@Surface.slot.selected data-state-current:@Surface.slot.selected data-state-locked:@Surface.well data-state-locked:border-0",
    ),
    (
        "LevelPath.number",
        "a level's number on its disc",
        "@Type.figure text-4xl group-data-state-current/node:text-5xl group-data-state-current/node:text-accent-ink",
    ),
    ("LevelPath.lock", "a locked node's lock", "text-fg-subtle"),
    (
        "LevelPath.stars",
        "the capsule of stars at a done level's foot",
        "@Surface.plate",
    ),
    (
        "LevelPath.star",
        "a done level's star; data-lit: when earned",
        "text-fg-subtle data-lit:text-accent-ink",
    ),
    (
        "LevelPath.tag",
        "the Open or Selected word under a level",
        "@Type.label text-xs text-fg-muted @Type.stage",
    ),
    (
        "LevelPath.play",
        "the Play plate under the level to play",
        "@Surface.face @Surface.face.accent @Type.label text-xl animate-breathe",
    ),
    (
        "QuestDetail.kind",
        "the quest's kind on a gold tag",
        "@Type.kicker",
    ),
    (
        "QuestDetail.name",
        "the quest's name",
        "@Type.title text-3xl normal-case tracking-normal",
    ),
    (
        "QuestDetail.giver",
        "who gives the quest and where",
        "text-sm text-fg-muted",
    ),
    (
        "QuestDetail.summary",
        "the quest's story so far",
        "text-base leading-relaxed text-fg-muted",
    ),
    (
        "QuestDetail.section",
        "a section heading (objectives, rewards)",
        "@Type.kicker",
    ),
    (
        "QuestDetail.check",
        "a checklist row's box: ticked in the success colour when done, gold when current",
        "rotate-45 inset-ring-hairline inset-ring-fg-subtle data-current:inset-ring-regular data-current:inset-ring-accent data-done:@Surface.mark data-done:inset-ring-0",
    ),
    (
        "QuestDetail.objective-text",
        "a checklist row's text; muted and struck when done",
        "text-base leading-snug text-fg group-data-step1/obj:text-sm group-data-step1/obj:text-fg-muted group-data-done/obj:text-fg-subtle group-data-done/obj:line-through",
    ),
    (
        "QuestDetail.optional",
        "the Optional tag on a row",
        "@Type.label text-xs text-info",
    ),
    (
        "QuestDetail.progress",
        "a row's count",
        "@Type.figure text-base text-accent-ink group-data-done/obj:text-fg-subtle",
    ),
    (
        "QuestDetail.aside",
        "the rewards and actions column",
        "@Surface.well",
    ),
    (
        "QuestDetail.reward-amount",
        "a reward's figure on its tile",
        "@Type.figure @Type.stage text-base",
    ),
    (
        "DailyRewards.refresh",
        "the time until the next day",
        "@Type.label text-sm text-fg-muted tabular-nums",
    ),
    (
        "DailyRewards.day-label",
        "a day's label",
        "@Type.label text-sm text-fg-muted data-today:text-accent-ink",
    ),
    (
        "DailyRewards.milestone",
        "the grand prize banner",
        "@Type.kicker text-epic",
    ),
    (
        "DailyRewards.amount",
        "a day's amount",
        "@Type.figure text-lg data-today:text-accent-ink",
    ),
    (
        "DailyRewards.stamp",
        "the claimed stamp across a day",
        "@Surface.mark",
    ),
    (
        "DailyRewards.missed",
        "the cross over a missed day",
        "text-danger",
    ),
    (
        "PassTrack.level",
        "the pass level on a gold hex",
        "@Type.label text-base text-accent-ink",
    ),
    (
        "PassTrack.progress",
        "the XP figure",
        "@Type.figure text-base",
    ),
    (
        "PassTrack.lane-label",
        "a lane's label",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "PassTrack.lane-label.premium",
        "the premium lane's label: gold",
        "text-accent-ink",
    ),
    ("PassTrack.lane", "a tier's place in a lane", "rounded-card"),
    (
        "PassTrack.lane.premium",
        "a tier's place in the premium lane: gilded",
        "bg-linear-to-b from-accent-surface to-transparent inset-ring-hairline inset-ring-accent/40",
    ),
    ("PassTrack.lane.free", "a tier's place in the free lane", ""),
    (
        "PassTrack.reward-amount",
        "a reward's amount",
        "@Type.figure @Type.stage text-sm",
    ),
    ("PassTrack.stamp", "the claimed stamp", "@Surface.mark"),
    (
        "PassTrack.rail",
        "the tier rail between lanes",
        "@Surface.track rounded-none",
    ),
    (
        "PassTrack.rail.reached",
        "the tier rail once reached",
        "@Surface.fill rounded-none",
    ),
    (
        "PassTrack.tier",
        "a tier number on the rail",
        "@Surface.well @Type.figure text-sm text-fg-muted",
    ),
    (
        "PassTrack.tier.reached",
        "a reached tier number",
        "@Surface.face text-fg",
    ),
    (
        "PassTrack.tier.current",
        "the current tier number",
        "@Surface.face @Surface.face.accent @Surface.slot.selected border-regular text-accent-fill-fg",
    ),
    (
        "PassTrack.preview",
        "the reward preview card",
        "@Surface.well",
    ),
    (
        "PassTrack.preview-lane",
        "the preview's lane and tier",
        "@Type.kicker text-fg-muted",
    ),
    (
        "PassTrack.preview-lane.premium",
        "the preview's lane for a premium reward",
        "text-accent-ink",
    ),
    (
        "PassTrack.preview-name",
        "the previewed reward's name",
        "font-display text-xl font-bold leading-tight text-fg",
    ),
    (
        "PassTrack.preview-amount",
        "the previewed reward's amount",
        "@Type.figure text-2xl text-accent-ink",
    ),
    (
        "PassTrack.reward-detail",
        "the previewed reward's detail",
        "text-sm text-fg-muted",
    ),
    (
        "PassTrack.locked",
        "why the previewed reward is locked",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "Achievements.summary",
        "the overall count beside its ring",
        "@Type.figure text-2xl",
    ),
    (
        "Achievements.card",
        "a medal card: its plate, hover lift and motion",
        "@Surface.row data-ready:@Surface.row.selected data-locked:text-fg-subtle",
    ),
    (
        "Achievements.medal",
        "a medal: an octagon in its tier's metal",
        "@Surface.slot text-fg",
    ),
    (
        "Achievements.claimed",
        "the claimed stamp across a medal's foot",
        "@Surface.mark",
    ),
    (
        "Achievements.name",
        "a medal's name",
        "font-display text-lg font-bold leading-tight text-fg",
    ),
    (
        "Achievements.description",
        "what a medal asks",
        "text-sm leading-snug text-fg-muted",
    ),
    (
        "Achievements.progress-text",
        "a medal's progress figure",
        "@Type.figure text-base",
    ),
    (
        "Achievements.status",
        "a medal's unlock date or Locked",
        "@Type.label text-xs text-fg-muted",
    ),
    (
        "Achievements.status.unlocked",
        "an unlocked medal's date",
        "text-success",
    ),
    (
        "Achievements.tier",
        "a medal's tier on a small plate",
        "@Type.label text-xs",
    ),
    (
        "Achievements.tier.common",
        "a common tier plate",
        "text-fg-muted",
    ),
    ("Achievements.tier.rare", "a rare tier plate", "text-rare"),
    (
        "Achievements.tier.epic",
        "an epic tier plate",
        "text-epic-hi",
    ),
    (
        "Achievements.tier.legendary",
        "a legendary tier plate",
        "text-legendary",
    ),
    (
        "Achievements.rarity",
        "the share of players who hold it",
        "text-xs tabular-nums text-fg-subtle group-data-ready/row:text-fg-muted",
    ),
    (
        "Achievements.claim",
        "a medal's Claim button entrance",
        "animate-pop",
    ),
    (
        "DailyQuests.refresh",
        "the reset clock",
        "@Type.label text-sm text-fg-muted tabular-nums",
    ),
    (
        "DailyQuests.row",
        "a quest plate: ground, hover and motion",
        "@Surface.row transition duration-control data-done:@Surface.row.selected data-claimed:text-fg-subtle",
    ),
    (
        "DailyQuests.name",
        "a quest's name",
        "font-display text-lg font-bold leading-tight group-data-claimed/row:line-through",
    ),
    (
        "DailyQuests.progress-text",
        "a quest's progress figure",
        "@Type.figure text-lg group-data-done/row:text-accent-ink group-data-claimed/row:text-fg-subtle",
    ),
    (
        "DailyQuests.reward-amount",
        "a prize's amount",
        "@Type.figure @Type.stage text-sm",
    ),
    (
        "DailyQuests.claim",
        "a quest's Claim entrance",
        "animate-pop",
    ),
    (
        "DailyQuests.claimed",
        "the claimed stamp over a quest's reward",
        "@Surface.mark",
    ),
    (
        "QuestLog.rule",
        "the rule that runs on from a group's kicker",
        "@Surface.rule",
    ),
    (
        "QuestLog.glyph",
        "a quest's type glyph before its name",
        "text-fg-subtle group-selected/row:text-accent-ink",
    ),
    (
        "QuestLog.empty",
        "the line that says there are no quests yet",
        "text-base text-fg-muted",
    ),
    (
        "QuestDetail.rule",
        "the rule that runs on from a section's kicker",
        "@Surface.rule",
    ),
    (
        "QuestDetail.page",
        "the well the page stands in when a host window holds it",
        "@Surface.well",
    ),
    (
        "QuestDetail.art",
        "the plate the quest's art sits in at the head of the page",
        "@Surface.slot",
    ),
    (
        "QuestJournal.foot-label",
        "the completed count before the foot band's meter",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "QuestJournal.empty",
        "the well that asks for a quest when none is selected",
        "@Surface.well text-base text-fg-muted",
    ),
    (
        "Conversation.continue-label",
        "the Continue word before the advance diamond",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "Conversation.rule",
        "the rule between the line and the replies",
        "@Surface.rule",
    ),
    (
        "Conversation.reply-text",
        "what the player says in a reply",
        "text-lg font-semibold leading-snug",
    ),
    (
        "Conversation.reply-icon",
        "a reply's leading icon",
        "text-accent-ink group-data-used/row:text-fg-subtle",
    ),
    (
        "Conversation.used",
        "the check at the end of a reply already chosen",
        "text-fg-subtle",
    ),
    (
        "Conversation.tag",
        "a reply's check word (Persuade 80%) at its end; its variant is its tone's ink",
        "@Type.label text-sm",
    ),
    (
        "Conversation.tag.accent",
        "a check word in the accent ink",
        "text-accent-ink",
    ),
    (
        "Conversation.tag.neutral",
        "a check word in the quiet ink",
        "text-fg-muted",
    ),
    (
        "Conversation.tag.success",
        "a check word in the success ink",
        "text-success",
    ),
    (
        "Conversation.tag.warn",
        "a check word in the warning ink",
        "text-warn",
    ),
    (
        "Conversation.tag.danger",
        "a check word in the danger ink",
        "text-danger",
    ),
    (
        "Conversation.tag.info",
        "a check word in the info ink",
        "text-info",
    ),
    ("Conversation.tag.gold", "a check word in gold", "text-gold"),
    (
        "Conversation.tag.silver",
        "a check word in silver",
        "text-silver",
    ),
    (
        "Conversation.tag.bronze",
        "a check word in bronze",
        "text-bronze",
    ),
    (
        "Conversation.tag.epic",
        "a check word in the epic ink",
        "text-epic",
    ),
    (
        "Conversation.tag.legendary",
        "a check word in the legendary ink",
        "text-legendary",
    ),
    (
        "Conversation.tag.mythic",
        "a check word in the mythic ink",
        "text-mythic",
    ),
    (
        "ConversationBacklog.rule",
        "the rule between two lines of the log",
        "@Surface.rule",
    ),
    (
        "ConversationBacklog.empty",
        "the line that says nothing has been said yet",
        "text-base text-fg-muted",
    ),
    (
        "DailyQuests.rule",
        "the rule between two quest rows",
        "@Surface.rule",
    ),
    (
        "DailyQuests.refresh-icon",
        "the hourglass before the reset clock",
        "text-fg-muted",
    ),
    (
        "DailyQuests.empty",
        "the line that says there are no quests today",
        "text-base text-fg-muted",
    ),
    (
        "DailyRewards.refresh-icon",
        "the hourglass before the next reward's clock",
        "text-fg-muted",
    ),
    ("DailyRewards.claim", "the foot band's Claim", "animate-pop"),
    (
        "DailyRewards.rail",
        "a day's half of the track the days stand on; lit, the fill that runs to today",
        "@Surface.track rounded-none data-lit:@Surface.fill data-lit:rounded-none",
    ),
    (
        "DailyRewards.node",
        "the diamond where a day stands on the track; lit once reached",
        "rotate-45 bg-track shadow-edge data-lit:@Surface.mark",
    ),
    (
        "PassTrack.lane-icon",
        "the glyph over a lane's name at the track's start",
        "text-fg-muted",
    ),
    (
        "PassTrack.lane-icon.premium",
        "the premium lane's crown or lock",
        "text-accent-ink",
    ),
    (
        "PassTrack.claim-all",
        "the foot band's Claim all",
        "animate-pop",
    ),
    (
        "PassTrack.empty",
        "the line that says there is no season",
        "text-base text-fg-muted",
    ),
    (
        "Achievements.medal.unlocked",
        "an earned emblem: the gilt rim",
        "@Surface.slot.selected text-accent-ink",
    ),
    (
        "Achievements.medal.progress",
        "an emblem on its way",
        "text-fg-muted",
    ),
    (
        "Achievements.medal.locked",
        "a locked emblem: sunk and faint",
        "@Surface.well border-0 text-fg-subtle",
    ),
    (
        "Achievements.summary-icon",
        "the trophy before the overall count in the band",
        "text-accent-ink",
    ),
    (
        "Achievements.rule",
        "the rule between two rows",
        "@Surface.rule",
    ),
    (
        "Achievements.foot-figure",
        "the overall count after the foot band's meter",
        "@Type.figure text-base",
    ),
    (
        "Achievements.empty",
        "the line that says there are no achievements yet",
        "text-base text-fg-muted",
    ),
    (
        "Reveal.rule",
        "a rule running out from the title",
        "@Surface.rule",
    ),
    (
        "Reveal.cap",
        "a diamond capping the title at either side",
        "@Surface.mark",
    ),
    (
        "CodexPanel.section",
        "a section's kicker on the entry's page (Weaknesses, Archive notes)",
        "@Type.kicker",
    ),
    (
        "CodexPanel.rule",
        "the rule that runs on from a section's kicker",
        "@Surface.rule",
    ),
    (
        "CodexPanel.foot-label",
        "the discovered count at the foot band's start",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "CodexPanel.foot-figure",
        "the discovered share after the foot band's meter",
        "@Type.figure text-base text-accent-ink",
    ),
    (
        "CodexPanel.empty",
        "the line that says a category is empty or asks for an entry",
        "text-base text-fg-muted",
    ),
    (
        "CodexPanel.entry",
        "an entry's row; the selected one lit by the selection bar",
        "@Surface.row transition duration-control hover:bg-hover hover:text-fg selected:@Surface.row.selected focus-visible:@Focus.ring active:scale-press",
    ),
    (
        "CodexPanel.name",
        "an entry's name on its row; quiet while undiscovered",
        "font-display text-lg font-bold leading-tight group-data-locked/row:text-fg-subtle",
    ),
    (
        "CodexPanel.line",
        "the short line under an entry's name",
        "text-sm leading-none text-fg-subtle",
    ),
    (
        "CodexPanel.new",
        "the New word on a freshly discovered entry",
        "@Type.kicker animate-pop",
    ),
    (
        "CodexPanel.page",
        "the well the selected entry's page stands in",
        "@Surface.well",
    ),
    (
        "CodexPanel.art",
        "the plate the entry's art sits in at the head of its page; its rim takes the rarity",
        "@Surface.slot",
    ),
    (
        "CodexPanel.kicker",
        "the kind line over an entry's name on its page",
        "@Type.kicker",
    ),
    (
        "CodexPanel.title",
        "an entry's name on its page",
        "@Type.title text-3xl normal-case tracking-normal",
    ),
    (
        "CodexPanel.fact",
        "where an entry is found, or how often defeated",
        "text-sm text-fg-muted",
    ),
    (
        "CodexPanel.fact-icon",
        "the glyph before a fact",
        "text-fg-subtle",
    ),
    (
        "CodexPanel.weakness",
        "a weakness, a word in the danger ink",
        "@Type.label text-sm text-danger",
    ),
    (
        "CodexPanel.weakness-mark",
        "the diamond before a weakness",
        "rotate-45 bg-danger shadow-edge",
    ),
    (
        "CodexPanel.stat",
        "a dossier row: its label at the start, its figure at the end, a rule under it",
        "border-b border-outline/40",
    ),
    (
        "CodexPanel.stat-label",
        "a dossier figure's label",
        "text-sm text-fg-muted",
    ),
    (
        "CodexPanel.stat-value",
        "a dossier figure; its variant is its ink",
        "@Type.figure text-base",
    ),
    (
        "CodexPanel.stat-value.neutral",
        "a figure in the plain ink",
        "text-fg",
    ),
    (
        "CodexPanel.stat-value.gold",
        "a figure in gold",
        "text-gold",
    ),
    (
        "CodexPanel.stat-value.accent",
        "a figure in the accent ink",
        "text-accent-ink",
    ),
    (
        "CodexPanel.stat-value.success",
        "a figure in the success ink",
        "text-success",
    ),
    (
        "CodexPanel.stat-value.danger",
        "a figure in the danger ink",
        "text-danger",
    ),
    (
        "CodexPanel.lore",
        "the entry's lore, or how to find an undiscovered one",
        "text-base leading-relaxed text-fg-muted",
    ),
    (
        "QuestDetail.reward-name",
        "a reward's name under its slot, on up to two lines",
        "@Type.label text-sm leading-tight text-fg",
    ),
];
