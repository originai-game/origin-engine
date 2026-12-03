//! Panels: inventories, item cards, crafting, trade, loot, quest logs, conversations and tooltips.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Carousel.stage",
        "the ground behind a page without a picture: a dusk gradient with grain",
        "bg-linear-to-b from-plate-hi via-well to-well surface-grain",
    ),
    (
        "Carousel.side-title",
        "a neighbouring page's title under its picture",
        "font-display text-lg font-bold leading-tight text-fg-muted",
    ),
    (
        "Carousel.crest",
        "the hex crest a page without a picture shows: a gold bevelled medallion",
        "bg-linear-to-b from-gold-hi to-gold surface-bevel text-gold-fg shadow-glow shadow-gold/40",
    ),
    (
        "Carousel.side",
        "a neighbouring page set back beside the current one: the page's bevelled plate, rimmed but unlit, a step darker",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg-muted shadow-panel inset-ring-regular inset-ring-border-strong brightness-75",
    ),
    (
        "Carousel.body",
        "the current page's line",
        "text-lg leading-relaxed text-fg-muted",
    ),
    (
        "Carousel.dot",
        "a page pip: long and lit for the current page",
        "bg-border-strong data-active:w-xl data-active:bg-gold data-active:shadow-glow-sm data-active:shadow-gold/60",
    ),
    (
        "Carousel.glow",
        "the light behind a page's stand-in crest: a warm halo rising from the floor",
        "bg-radial from-gold/30 via-accent/12 to-transparent to-75%",
    ),
    (
        "Carousel.image",
        "a picture in the carousel",
        "rounded-none",
    ),
    (
        "Carousel.page",
        "the current page: a bevelled card rimmed in gold that pops in",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-panel inset-ring-regular inset-ring-gold/70 shadow-glow-md shadow-gold/30",
    ),
    (
        "Carousel.placeholder",
        "the stand-in icon on a page's crest when it has no picture",
        "text-gold-fg",
    ),
    (
        "Carousel.title",
        "the current page's title",
        "font-display text-4xl font-bold uppercase leading-tight text-fg text-shadow-lift",
    ),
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
        "NodeGraph.hex-edge",
        "a hex node's edge",
        "stroke-2 stroke-rim group-data-done/node:stroke-success group-data-active/node:stroke-hud-accent group-data-current/node:stroke-hud-accent group-data-selected/node:stroke-focus group-data-selected/node:stroke-3",
    ),
    (
        "NodeGraph.hex-fill",
        "a hex node's fill",
        "rounded-full bg-linear-to-b from-raised-hi to-raised-lo group-data-done/node:from-gold-hi group-data-done/node:to-gold group-data-locked/node:bg-none group-data-locked/node:bg-well group-data-ally/node:bg-info group-data-enemy/node:bg-danger",
    ),
    (
        "NodeGraph.label",
        "a node's label",
        "text-base font-bold leading-tight group-data-locked/node:text-fg-muted group-data-selected/node:text-gold",
    ),
    (
        "NodeGraph.link",
        "a link between nodes: a dim groove, lit gold and thicker when taken",
        "stroke-3 stroke-rim data-active:stroke-gold data-active:stroke-4",
    ),
    (
        "NodeGraph.node",
        "a node's medallion by shape, state and team: a bevelled steel disc, gold and glowing when done, accent-rimmed when active or current, dark when locked",
        "rounded-full bg-linear-to-b from-raised-hi to-raised-lo surface-bevel inset-ring-regular inset-ring-rim text-fg group-data-square/node:rounded-field group-data-diamond/node:rounded-control group-data-diamond/node:rotate-45 group-data-hex/node:rounded-none group-data-hex/node:bg-none group-data-hex/node:inset-ring-transparent group-data-done/node:from-gold-hi group-data-done/node:to-gold group-data-done/node:text-gold-fg group-data-done/node:inset-ring-gold group-data-done/node:shadow-glow-md group-data-done/node:shadow-gold/50 group-data-active/node:inset-ring-accent group-data-active/node:shadow-glow-sm group-data-active/node:shadow-accent/50 group-data-current/node:inset-ring-accent group-data-current/node:animate-breathe group-data-locked/node:bg-none group-data-locked/node:bg-well group-data-locked/node:text-fg-subtle group-data-ally/node:from-info-hi group-data-ally/node:to-info group-data-ally/node:text-info-fg group-data-enemy/node:from-danger-hi group-data-enemy/node:to-danger group-data-enemy/node:text-danger-fg group-data-ringed/node:ring-thick group-data-ringed/node:ring-focus",
    ),
    (
        "NodeGraph.node-icon",
        "a node's icon in the node graph",
        "group-data-diamond/node:-rotate-45",
    ),
    (
        "NodeGraph.node-icon.locked",
        "a node's icon in the node graph while locked",
        "group-data-locked/node:opacity-dim",
    ),
    (
        "NodeGraph.viewport",
        "the graph's pannable ground: a dark grained board with a radial light at its heart",
        "rounded-panel bg-radial from-plate-hi via-well to-well surface-grain inset-ring-hairline inset-ring-border shadow-sunk",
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
        "RpgBackpack.empty",
        "an empty slot padding the backpack's last rows: faded so free room reads as room, not as holes",
        "opacity-soft",
    ),
    (
        "RpgBackpack.capacity",
        "the capacity line in the backpack",
        "text-sm text-fg-muted",
    ),
    (
        "RpgBackpack.footer",
        "the backpack's footer and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgBackpack.gold",
        "the gold figure in the backpack",
        "font-display text-xl tabular-nums font-bold",
    ),
    ("RpgBackpack.gold-icon", "the gold coin", "text-gold"),
    (
        "RpgBackpack.header",
        "the backpack's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgBackpack.kicker",
        "a short caption over a title or column in the backpack",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "RpgBackpack.locked-slot",
        "an empty slot past the capacity",
        "text-fg-subtle bg-well/60 rounded-card",
    ),
    (
        "RpgBackpack.meter",
        "the weight meter's track",
        "bg-track shadow-sunk rounded-capsule data-over:shadow-glow-lg data-over:shadow-warn data-over:ring data-over:ring-warn",
    ),
    (
        "RpgBackpack.meter-fill",
        "the weight meter's fill",
        "bg-hud-accent rounded-capsule data-over:bg-warn",
    ),
    (
        "RpgBackpack.new-dot",
        "the dot marking something new in the backpack",
        "bg-hud-accent shadow-glow-sm ring-regular ring-shade-deep rounded-capsule",
    ),
    (
        "RpgBackpack.over",
        "the over-weight warning",
        "text-caption text-warn",
    ),
    (
        "RpgBackpack.root",
        "the backpack's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgBackpack.title",
        "the backpack's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "RpgBackpack.weight",
        "the carried weight figure",
        "font-display text-xl tabular-nums text-fg font-bold data-over:text-warn",
    ),
    (
        "RpgBackpack.weight-label",
        "the weight label",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "RpgConversation.box",
        "the dialogue box: a dark cut board along the foot of the screen with a bevel and a lit top edge",
        "rounded-panel corner-cut bg-linear-to-b from-glass-hi to-glass-lo surface-bevel text-fg shadow-panel inset-ring-regular inset-ring-border-strong",
    ),
    (
        "RpgConversation.continue",
        "the continue arrow: pulses while waiting, hidden while the line is still typing",
        "text-gold animate-pulse data-typing:opacity-0",
    ),
    (
        "RpgConversation.line",
        "the spoken line in large type; narration in italics and muted",
        "text-2xl leading-relaxed font-semibold text-fg @max-reflow/conversation-body:text-xl data-narration:italic data-narration:text-fg-muted",
    ),
    (
        "RpgConversation.nameplate",
        "the speaker's name plate on the box's top edge",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg surface-bevel shadow-glow-sm shadow-gold/40",
    ),
    (
        "RpgConversation.number",
        "a reply's number on a diamond",
        "bg-well text-fg-muted inset-ring-hairline inset-ring-rim group-data-selected/row:bg-gold group-data-selected/row:text-gold-fg",
    ),
    (
        "RpgConversation.portrait",
        "the speaker's portrait bust breaking out of the box",
        "bg-well shadow-plate inset-ring-regular inset-ring-gold/60",
    ),
    (
        "RpgConversation.reply",
        "a reply plate: dark, lit and edged in gold when chosen, greyed once used",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 hover:translate-x-xs focus-visible:@Focus.ring data-selected:from-select-hi data-selected:to-select-lo data-selected:inset-ring-regular data-selected:inset-ring-gold data-selected:shadow-glow-sm data-selected:shadow-gold/40 data-used:text-fg-subtle",
    ),
    (
        "RpgConversation.sheen",
        "the lit line along the top of the box",
        "bg-linear-to-r from-transparent via-gold/60 to-transparent",
    ),
    (
        "RpgConversation.speaker",
        "the speaker's name",
        "font-display text-2xl font-bold uppercase leading-tight whitespace-nowrap",
    ),
    (
        "RpgConversationBacklog.mark",
        "a speaker's initial on an octagon mark beside the line",
        "bg-linear-to-b from-raised-hi to-raised-lo text-gold inset-ring-hairline inset-ring-gold/50 group-data-narration/row:text-fg-muted group-data-narration/row:inset-ring-border group-data-playing/row:from-gold-hi group-data-playing/row:to-gold group-data-playing/row:text-gold-fg",
    ),
    (
        "RpgConversationBacklog.entry",
        "a line of the history: a dark plate, lit gold while it replays, quieter for narration",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg inset-ring-hairline inset-ring-border transition duration-control data-playing:from-select-hi data-playing:to-select-lo data-playing:inset-ring-regular data-playing:inset-ring-gold data-playing:shadow-glow-sm data-playing:shadow-gold/40 data-narration:opacity-90",
    ),
    (
        "RpgConversationBacklog.header",
        "the conversation history's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgConversationBacklog.rail",
        "the leading bar of a line: gold, pulsing while it replays",
        "bg-gold/50 group-data-narration/row:bg-border group-data-playing/row:bg-gold group-data-playing/row:animate-pulse",
    ),
    (
        "RpgConversationBacklog.root",
        "the conversation history's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgConversationBacklog.speaker",
        "the speaker's name in the conversation history",
        "font-display text-lg font-bold text-gold data-narration:text-fg-muted",
    ),
    (
        "RpgConversationBacklog.status",
        "a status line in the conversation history",
        "text-sm text-fg-muted",
    ),
    (
        "RpgConversationBacklog.text",
        "message text in the conversation history",
        "text-lg leading-relaxed text-fg data-narration:text-fg-muted data-narration:italic",
    ),
    (
        "RpgConversationBacklog.title",
        "the conversation history's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "RpgCrafting.bench",
        "the crafting bench under the selected result: a darker inset board",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "RpgCrafting.crest",
        "the hex crest beside the station's title",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "RpgCrafting.error",
        "the failure strip",
        "rounded-control bg-danger/20 text-danger inset-ring-regular inset-ring-danger/60",
    ),
    (
        "RpgCrafting.footer",
        "the bench's action row and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgCrafting.glow",
        "the rarity glow behind the big result",
        "bg-radial from-common/30 to-transparent to-70% data-[tier=uncommon]:from-uncommon/40 data-[tier=rare]:from-rare/45 data-[tier=epic]:from-epic/50 data-[tier=legendary]:from-legendary/55 data-[tier=mythic]:from-mythic/55",
    ),
    (
        "RpgCrafting.have",
        "how many of an ingredient the player has: red when short",
        "font-display text-2xl font-bold tabular-nums leading-flat text-fg group-data-short/ingredient:text-danger",
    ),
    (
        "RpgCrafting.hero-name",
        "the result's name in its rarity colour",
        "font-display text-4xl font-bold leading-tight text-fg text-shadow-lift data-[tier=uncommon]:text-uncommon data-[tier=rare]:text-rare data-[tier=epic]:text-epic data-[tier=legendary]:text-legendary data-[tier=mythic]:text-mythic",
    ),
    (
        "RpgCrafting.ingredient",
        "an ingredient tile: dimmed and ringed red when short",
        "group-data-short/ingredient:inset-ring-regular group-data-short/ingredient:inset-ring-danger group-data-short/ingredient:shadow-glow-sm group-data-short/ingredient:shadow-danger/50",
    ),
    (
        "RpgCrafting.name",
        "a recipe's name in its rarity colour",
        "text-base font-bold leading-snug text-fg data-[tier=uncommon]:text-uncommon data-[tier=rare]:text-rare data-[tier=epic]:text-epic data-[tier=legendary]:text-legendary data-[tier=mythic]:text-mythic",
    ),
    (
        "RpgCrafting.rarity",
        "the result's rarity word",
        "text-sm font-bold uppercase text-common data-[tier=uncommon]:text-uncommon data-[tier=rare]:text-rare data-[tier=epic]:text-epic data-[tier=legendary]:text-legendary data-[tier=mythic]:text-mythic",
    ),
    (
        "RpgCrafting.recipe",
        "a recipe in the list: a plate row, lit and edged in the accent when chosen",
        "rounded-card bg-linear-to-b from-raised-hi/60 to-raised-lo/60 inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 focus-visible:@Focus.ring data-selected:from-select-hi data-selected:to-select-lo data-selected:inset-ring-regular data-selected:inset-ring-accent data-selected:shadow-glow-sm data-selected:shadow-accent/40 disabled:opacity-dim",
    ),
    (
        "RpgCrafting.recipe-icon",
        "a recipe's icon, dimmed when it cannot be crafted",
        "group-data-not-can/row:opacity-dim",
    ),
    (
        "RpgCrafting.section",
        "a section heading on the bench",
        "font-display text-lg font-bold text-fg",
    ),
    (
        "RpgCrafting.short-mark",
        "the red mark on a short ingredient",
        "bg-danger text-danger-fg ring-regular ring-shade-deep",
    ),
    (
        "RpgCrafting.stat",
        "a stat chip under the result",
        "rounded-control bg-well inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgCrafting.stat-value",
        "a stat chip's figure, green or red by its trend",
        "font-display text-xl font-bold tabular-nums text-fg data-[trend=up]:text-success data-[trend=down]:text-danger",
    ),
    (
        "RpgCrafting.stepper",
        "the batch stepper's well",
        "rounded-control bg-well inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgCrafting.title",
        "the station's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "RpgCrafting.yield",
        "how many one craft makes, on the result",
        "rounded-control bg-shade-deep/80 font-display text-xl font-bold tabular-nums text-fg",
    ),
    (
        "RpgItemCard.current",
        "the current value in the item card",
        "tabular-nums text-fg-muted text-lg font-bold",
    ),
    (
        "RpgItemCard.delta",
        "a change against what is equipped, in the item card",
        "text-sm font-bold text-fg-muted rounded-control data-trend-up:text-success-fg data-trend-up:bg-success data-trend-down:text-danger-fg data-trend-down:bg-danger",
    ),
    (
        "RpgItemCard.footer",
        "the item card's footer and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgItemCard.heading",
        "a heading in the item card",
        "border-b border-border-muted @max-reflow/item-card-body:border-0",
    ),
    (
        "RpgItemCard.hero",
        "the item card's art and its rarity ink",
        "text-common group-data-tier-uncommon/card:text-uncommon group-data-tier-rare/card:text-rare group-data-tier-epic/card:text-epic group-data-tier-legendary/card:text-legendary group-data-tier-mythic/card:text-mythic border-b border-border-muted @max-reflow/item-card-body:border-0 @max-reflow/item-card-body:text-fg",
    ),
    (
        "RpgItemCard.hero-glow",
        "the rarity glow behind the item card's art",
        "bg-radial from-current/55 to-transparent to-70% group-data-tier-common/card:from-transparent",
    ),
    (
        "RpgItemCard.hero-wash",
        "the rarity wash behind the art",
        "bg-linear-to-b from-current/45 to-transparent to-80% group-data-tier-common/card:from-current/25",
    ),
    (
        "RpgItemCard.key-cap",
        "the key cap of a binding hint in the item card",
        "leading-none",
    ),
    (
        "RpgItemCard.kicker",
        "a short caption over a figure or column in the item card",
        "text-sm font-bold text-fg-muted",
    ),
    (
        "RpgItemCard.kind",
        "the rarity and kind line over the name, in the rarity's colour",
        "text-base font-bold uppercase text-common group-data-tier-uncommon/card:text-uncommon group-data-tier-rare/card:text-rare group-data-tier-epic/card:text-epic group-data-tier-legendary/card:text-legendary group-data-tier-mythic/card:text-mythic",
    ),
    (
        "RpgItemCard.line",
        "a line of text in the item card",
        "text-base text-fg-muted",
    ),
    (
        "RpgItemCard.lore",
        "the flavour text",
        "text-base text-fg-muted italic",
    ),
    (
        "RpgItemCard.lore-rule",
        "the rarity rule beside the lore",
        "border-s-regular border-border-strong group-data-tier-uncommon/card:border-uncommon group-data-tier-rare/card:border-rare group-data-tier-epic/card:border-epic group-data-tier-legendary/card:border-legendary group-data-tier-mythic/card:border-mythic",
    ),
    (
        "RpgItemCard.name",
        "the item's name in its rarity colour",
        "text-fg text-shadow-lift text-shadow-border-strong group-data-tier-uncommon/card:text-uncommon group-data-tier-uncommon/card:text-shadow-uncommon group-data-tier-rare/card:text-rare group-data-tier-rare/card:text-shadow-rare group-data-tier-epic/card:text-epic group-data-tier-epic/card:text-shadow-epic group-data-tier-legendary/card:text-legendary group-data-tier-legendary/card:text-shadow-legendary group-data-tier-mythic/card:text-mythic group-data-tier-mythic/card:text-shadow-mythic font-display text-4xl leading-tight",
    ),
    (
        "RpgItemCard.reason",
        "why an action is refused, in the item card",
        "text-danger",
    ),
    (
        "RpgItemCard.root",
        "the item card's own ink and states, over its frame",
        "transition duration-base ease-out starting:opacity-0 starting:translate-y-lg disabled:text-fg-subtle",
    ),
    (
        "RpgItemCard.stat-current",
        "the equipped item's figure for a stat",
        "tabular-nums text-fg-muted text-lg",
    ),
    (
        "RpgItemCard.stat-label",
        "a stat's name in the item card",
        "text-fg-muted",
    ),
    ("RpgItemCard.stat-name", "a stat's name", "text-base"),
    (
        "RpgItemCard.stat-row",
        "a stat row in the item card",
        "text-fg transition duration-control text-lg border-t border-border-muted hover:bg-surface-hover",
    ),
    (
        "RpgItemCard.stat-value",
        "a stat's figure in the item card",
        "tabular-nums text-fg text-lg font-bold",
    ),
    (
        "RpgItemCard.tier-rail",
        "the rarity-coloured leading edge of a row in the item card",
        "rounded-capsule bg-common group-data-tier-uncommon/card:bg-uncommon group-data-tier-rare/card:bg-rare group-data-tier-epic/card:bg-epic group-data-tier-legendary/card:bg-legendary group-data-tier-mythic/card:bg-mythic",
    ),
    (
        "RpgItemCard.value",
        "a figure in the item card",
        "tabular-nums text-fg text-display-lg leading-flat font-bold @max-reflow/item-card-body:text-xl",
    ),
    (
        "RpgLoot.count",
        "an item's stack count on its tile",
        "font-display text-lg font-bold tabular-nums text-fg text-shadow-bg",
    ),
    (
        "RpgLoot.description",
        "what an item is, under its name",
        "text-sm text-fg-muted",
    ),
    (
        "RpgLoot.error",
        "an error message in the loot window",
        "text-danger inset-shadow-bar inset-shadow-danger",
    ),
    (
        "RpgLoot.header",
        "the loot window's header strip and its rule",
        "border-b border-border-muted",
    ),
    ("RpgLoot.icon", "the loot window's icons", "text-fg"),
    (
        "RpgLoot.icon-well",
        "the well an icon sits in, in the loot window",
        "group-data-not-available/row:opacity-dim",
    ),
    (
        "RpgLoot.key-cap",
        "the key cap of a binding hint in the loot window",
        "leading-none",
    ),
    (
        "RpgLoot.kicker",
        "a small capitalised kicker over a title or column in the loot window",
        "text-sm font-semibold text-fg-subtle",
    ),
    (
        "RpgLoot.name",
        "an item's name in its rarity colour",
        "text-lg font-bold leading-snug text-fg group-data-[tier=uncommon]/row:text-uncommon group-data-[tier=rare]/row:text-rare group-data-[tier=epic]/row:text-epic group-data-[tier=legendary]/row:text-legendary group-data-[tier=mythic]/row:text-mythic group-data-not-available/row:text-fg-subtle",
    ),
    (
        "RpgLoot.root",
        "the loot window's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgLoot.row",
        "an item of the loot window, itself the Take press: a dark plate edged and lit in its rarity",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 active:scale-press focus-visible:@Focus.ring data-[tier=uncommon]:inset-ring-uncommon/60 data-[tier=rare]:inset-ring-rare/60 data-[tier=epic]:inset-ring-epic/70 data-[tier=legendary]:inset-ring-legendary/70 data-[tier=legendary]:shadow-glow-sm data-[tier=legendary]:shadow-legendary/40 data-[tier=mythic]:inset-ring-mythic/70 data-[tier=mythic]:shadow-glow-sm data-[tier=mythic]:shadow-mythic/40 disabled:opacity-dim",
    ),
    (
        "RpgLoot.sheen",
        "the sheen across the top of the loot window",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "RpgLoot.title",
        "the loot window's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "RpgQuestLog.chevron",
        "a chevron in the quest log",
        "text-gold",
    ),
    (
        "RpgQuestLog.fresh",
        "the new-quest badge's entrance",
        "animate-pop",
    ),
    (
        "RpgQuestLog.group",
        "a quest group heading",
        "text-fg-muted",
    ),
    (
        "RpgQuestLog.group-label",
        "a quest group's label",
        "font-display text-lg font-bold text-gold group-data-done/heading:text-fg-subtle",
    ),
    (
        "RpgQuestLog.group-mark",
        "a quest group's mark",
        "bg-gold data-done:bg-fg-subtle",
    ),
    (
        "RpgQuestLog.header",
        "the quest log's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgQuestLog.marker",
        "a quest's tracked or done mark",
        "text-fg rotate-45 inset-ring-regular inset-ring-fg-subtle data-tracked:bg-gold data-tracked:shadow-glow data-tracked:shadow-gold data-tracked:ring-thick data-tracked:ring-glow data-done:bg-success data-done:shadow-none",
    ),
    (
        "RpgQuestLog.medallion",
        "a quest's type glyph on its octagon medallion: lit gold while tracked, quiet once done",
        "bg-linear-to-b from-raised-hi to-raised-lo text-gold inset-ring-hairline inset-ring-gold/50 data-tracked:from-gold-hi data-tracked:to-gold data-tracked:text-gold-fg data-tracked:shadow-glow-sm data-tracked:shadow-gold/60 data-done:from-surface data-done:to-surface data-done:text-fg-subtle data-done:inset-ring-border",
    ),
    (
        "RpgQuestLog.detail",
        "the region or level line under a quest's name",
        "text-sm text-fg-muted group-data-done/row:text-fg-subtle",
    ),
    (
        "RpgQuestLog.progress",
        "the track of a quest's progress bar",
        "rounded-capsule bg-well",
    ),
    (
        "RpgQuestLog.progress-fill",
        "the filled part of a quest's progress bar",
        "rounded-capsule bg-linear-to-r from-gold to-gold-hi shadow-glow-sm shadow-gold/50",
    ),
    (
        "RpgQuestLog.name",
        "a name in the quest log",
        "text-lg font-semibold group-data-done/row:text-fg-subtle group-data-done/row:line-through",
    ),
    (
        "RpgQuestLog.quest",
        "a quest row: ink, hover and motion",
        "text-fg transition duration-control rounded-card bg-linear-to-b from-plate-hi/70 to-plate-lo/70 inset-ring-hairline inset-ring-border hover:brightness-110 active:scale-press focus-visible:@Focus.ring",
    ),
    (
        "RpgQuestLog.quest-state",
        "a quest row's states over the pack's row",
        "data-selected:from-select-hi data-selected:to-select-lo data-selected:inset-ring-regular data-selected:inset-ring-gold data-selected:shadow-glow-sm data-selected:shadow-gold/40 data-done:text-fg-subtle",
    ),
    (
        "RpgQuestLog.root",
        "the quest log's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgQuestLog.title",
        "the quest log's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "RpgTrade.count",
        "an item's stack count on its tile",
        "font-display text-lg font-bold tabular-nums text-fg text-shadow-bg",
    ),
    (
        "RpgTrade.empty",
        "an empty slot of an offer grid: a recessed well",
        "rounded-card bg-well/70 shadow-sunk inset-ring-hairline inset-ring-border-muted transition duration-control hover:inset-ring-rim-strong focus-visible:@Focus.ring",
    ),
    (
        "RpgTrade.error",
        "the warning strip",
        "rounded-control bg-danger/20 text-danger inset-ring-regular inset-ring-danger/60",
    ),
    (
        "RpgTrade.exchange",
        "the exchange mark between the offers: lit gold once both accept",
        "bg-linear-to-b from-raised-hi to-raised-lo surface-bevel text-fg inset-ring-regular inset-ring-rim data-ready:from-gold-hi data-ready:to-gold data-ready:text-gold-fg data-ready:shadow-glow-md data-ready:shadow-gold/60",
    ),
    (
        "RpgTrade.footer",
        "the action row and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgTrade.gold",
        "the gold offered under an offer grid",
        "rounded-control bg-well inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgTrade.offer",
        "one side's offer: an inset board ringed by its state (accent when locked, green and glowing when accepted)",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border-strong transition duration-base data-[state=locked]:inset-ring-regular data-[state=locked]:inset-ring-accent data-[state=accepted]:inset-ring-regular data-[state=accepted]:inset-ring-success data-[state=accepted]:shadow-glow-md data-[state=accepted]:shadow-success/50",
    ),
    (
        "RpgTrade.portrait",
        "a trader's portrait",
        "bg-well text-fg-muted inset-ring-regular inset-ring-rim",
    ),
    (
        "RpgTrade.state",
        "a side's state plate: open, locked or accepted",
        "bg-well text-fg-muted data-[state=locked]:bg-accent data-[state=locked]:text-accent-fg data-[state=accepted]:bg-success data-[state=accepted]:text-success-fg data-[state=accepted]:shadow-glow-sm data-[state=accepted]:shadow-success/60",
    ),
    (
        "RpgTrade.title",
        "the trade window's title",
        "font-display text-3xl font-bold uppercase leading-tight text-fg text-shadow-lift",
    ),
    (
        "SkillTree.card",
        "the skill tree's detail card beside the tree: the chosen skill large, its ranks and the Learn action",
        "rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim surface-brackets text-fg shadow-plate inset-ring-hairline inset-ring-border data-learned:inset-ring-gold",
    ),
    (
        "SkillTree.crest",
        "the hex crest beside the skill tree's title",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "SkillTree.label",
        "a skill's name under its medallion, on a plate so it reads over the stage",
        "text-sm font-bold leading-tight text-fg text-shadow-bg px-sm py-xxs rounded-control bg-well/85 inset-ring-hairline inset-ring-border group-data-locked/node:text-fg-muted group-data-selected/node:text-gold group-data-selected/node:inset-ring-gold/60",
    ),
    (
        "SkillTree.link",
        "a connector between two skills: dim while closed, lit gold when the path is open",
        "stroke-4 stroke-rim data-lit:stroke-gold",
    ),
    (
        "SkillTree.lock",
        "the lock badge on a locked medallion",
        "bg-well text-fg-muted ring-regular ring-shade-deep",
    ),
    (
        "SkillTree.next",
        "the next rank's preview in the detail card",
        "rounded-control bg-well inset-ring-hairline inset-ring-gold/40",
    ),
    (
        "SkillTree.node",
        "a skill medallion by state: locked dark and dim, learned lit with a gold rim and glow, selected ringed in the focus colour",
        "bg-linear-to-b from-raised-hi to-raised-lo surface-bevel text-fg inset-ring-regular inset-ring-rim transition duration-control hover:brightness-110 active:scale-press data-locked:bg-well data-locked:text-fg-subtle data-locked:inset-ring-border-muted group-data-locked/node:bg-well group-data-locked/node:text-fg-subtle group-data-locked/node:inset-ring-border-muted data-learned:from-gold-hi data-learned:to-gold data-learned:text-gold-fg data-learned:inset-ring-gold data-learned:shadow-glow-md data-learned:shadow-gold/60 group-data-learned/node:from-gold-hi group-data-learned/node:to-gold group-data-learned/node:text-gold-fg group-data-learned/node:inset-ring-gold group-data-learned/node:shadow-glow-md group-data-learned/node:shadow-gold/60 group-data-selected/node:ring-thick group-data-selected/node:ring-focus",
    ),
    (
        "SkillTree.node.available",
        "an available skill medallion: an accent rim that breathes, calling to be learned",
        "inset-ring-accent shadow-glow-sm shadow-accent/60 animate-breathe",
    ),
    (
        "SkillTree.node-icon",
        "a medallion's icon",
        "group-data-locked/node:opacity-dim",
    ),
    (
        "SkillTree.pip",
        "a rank pip under a medallion: empty, or lit gold for a rank learned",
        "bg-well ring-hairline ring-rim data-on:bg-gold data-on:ring-gold-hi data-on:shadow-glow-sm data-on:shadow-gold/60",
    ),
    (
        "SkillTree.points",
        "the unspent skill points counter",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/40",
    ),
    (
        "SkillTree.stage",
        "the ground the tree is laid out on, filling the frame",
        "rounded-card bg-well surface-grain inset-ring-hairline inset-ring-border",
    ),
    (
        "SkillTree.stage-glow",
        "the radial light behind the tree",
        "bg-radial from-accent/15 to-transparent to-75%",
    ),
    (
        "SkillTree.state",
        "the chosen skill's state chip",
        "bg-well text-fg-muted data-[state=available]:bg-accent data-[state=available]:text-accent-fg data-[state=learned]:bg-gold data-[state=learned]:text-gold-fg",
    ),
    (
        "SkillTree.title",
        "the skill tree's title",
        "font-display text-3xl font-bold leading-tight text-fg text-shadow-lift",
    ),
    (
        "TooltipCard.body",
        "the tooltip card's body text",
        "text-base leading-normal text-fg-muted",
    ),
    (
        "TooltipCard.compare-title",
        "the equipped item's title",
        "font-display text-lg font-bold leading-snug text-fg-muted",
    ),
    (
        "TooltipCard.delta",
        "a change against what is equipped, in the tooltip card",
        "text-base font-bold data-good:text-success data-bad:text-danger",
    ),
    (
        "TooltipCard.delta-value",
        "a change's figure",
        "tabular-nums",
    ),
    (
        "TooltipCard.edge",
        "the rarity edge along the top",
        "bg-current",
    ),
    (
        "TooltipCard.footer",
        "the tooltip card's footer and its rule",
        "text-sm leading-snug text-fg-subtle",
    ),
    (
        "TooltipCard.hint",
        "a hint line in the tooltip card",
        "font-semibold text-sm text-fg transition duration-control",
    ),
    ("TooltipCard.hint-text", "a hint's words", "tabular-nums"),
    (
        "TooltipCard.hints",
        "the hint strip and its rule",
        "border-t border-sheen",
    ),
    ("TooltipCard.icon", "the tooltip card's icons", "text-fg"),
    (
        "TooltipCard.key-cap",
        "the key cap of a binding hint in the tooltip card",
        "leading-none",
    ),
    ("TooltipCard.pip", "a rarity pip", "bg-current rotate-45"),
    (
        "TooltipCard.root",
        "the tooltip card's own ink and states, over its frame",
        "text-fg",
    ),
    (
        "TooltipCard.rule",
        "a dividing rule in the tooltip card",
        "bg-border",
    ),
    (
        "TooltipCard.stat-label",
        "a stat's name in the tooltip card",
        "text-fg-muted text-base leading-snug",
    ),
    (
        "TooltipCard.stat-row",
        "a stat row in the tooltip card",
        "text-fg transition duration-control border-b border-border-muted data-last:border-b-0 data-change-removed:text-fg-subtle",
    ),
    (
        "TooltipCard.stat-value",
        "a stat's figure in the tooltip card",
        "tabular-nums text-fg text-lg font-bold",
    ),
    (
        "TooltipCard.subtitle",
        "the tooltip card's subtitle",
        "font-semibold text-sm leading-snug text-fg-muted",
    ),
    (
        "TooltipCard.tier",
        "the rarity ink of the card's header",
        "data-common:text-common data-uncommon:text-uncommon data-rare:text-rare data-epic:text-epic data-legendary:text-legendary data-mythic:text-mythic",
    ),
    (
        "TooltipCard.title",
        "the tooltip card's title",
        "font-display text-2xl font-bold leading-snug text-shadow-lift",
    ),
    (
        "TooltipCard.wash",
        "the rarity wash behind the header",
        "bg-linear-to-b from-current to-transparent opacity-veil",
    ),
];
