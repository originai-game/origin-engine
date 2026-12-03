//! Panels: inventories, item cards, crafting, trade, loot, quest logs, conversations and tooltips.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Breadcrumbs.current",
        "the current crumb",
        "text-fg text-reading font-bold leading-snug tracking-normal normal-case border-b-regular border-accent",
    ),
    (
        "Breadcrumbs.icon",
        "the breadcrumb trail's icons",
        "text-fg-muted",
    ),
    (
        "Breadcrumbs.link",
        "a crumb that links back",
        "font-semibold text-reading leading-snug text-fg-muted hover:text-fg focus-visible:text-fg",
    ),
    (
        "Breadcrumbs.separator",
        "the separator between crumbs",
        "text-fg-subtle",
    ),
    (
        "Calendar.day",
        "a day button's ink outside the month",
        "data-outside:text-fg-muted",
    ),
    ("Calendar.day-number", "a day's number", "tabular-nums"),
    (
        "Calendar.header",
        "the calendar's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "Calendar.marker",
        "the mark on a marked day",
        "rotate-45 bg-gold shadow-glow-sm shadow-gold",
    ),
    (
        "Calendar.title",
        "the calendar's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Calendar.weekday",
        "a weekday heading",
        "tracking-label uppercase text-fg-muted text-xs font-semibold",
    ),
    (
        "Carousel.body",
        "the carousel's body text",
        "text-caption text-fg-muted",
    ),
    (
        "Carousel.dot",
        "a page dot",
        "bg-border-strong rounded-capsule transition duration-fast data-active:bg-accent data-active:shadow-glow-sm",
    ),
    (
        "Carousel.glow",
        "the glow behind a page's placeholder",
        "bg-radial from-accent/20 to-transparent to-75%",
    ),
    (
        "Carousel.image",
        "a picture in the carousel",
        "rounded-field",
    ),
    (
        "Carousel.page",
        "a page of the carousel",
        "border border-accent/50 rounded-field transition duration-fast ease-out starting:opacity-0",
    ),
    (
        "Carousel.placeholder",
        "the stand-in icon when there is no picture, in the carousel",
        "text-fg-subtle opacity-dim",
    ),
    (
        "Carousel.title",
        "the carousel's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Chart.bar",
        "a bar, by tone",
        "-skew-x-6 bg-linear-to-b from-accent-hi to-accent-lo data-tone-danger:from-danger data-tone-danger:to-danger data-tone-success:from-success data-tone-success:to-success data-tone-warn:from-warn data-tone-warn:to-warn data-tone-info:from-info data-tone-info:to-info data-tone-gold:from-gold-hi data-tone-gold:to-gold",
    ),
    ("Chart.gridline", "a value gridline", "bg-border-muted"),
    (
        "Chart.label",
        "a bar's label",
        "text-caption font-semibold text-fg-muted",
    ),
    ("Chart.line", "the plotted line", "stroke-3 stroke-gold"),
    (
        "Chart.plot",
        "the plot area's axis line",
        "border-s border-border",
    ),
    (
        "Chart.subtitle",
        "the chart's subtitle",
        "text-caption font-bold tracking-label uppercase text-accent-ink",
    ),
    (
        "Chart.tick",
        "a value-axis tick label",
        "text-caption tabular-nums text-fg-muted",
    ),
    (
        "Chart.title",
        "the chart's title",
        "font-display text-base font-bold text-fg",
    ),
    ("DataRows.busy", "the loading message", "text-fg-muted"),
    ("DataRows.cell-detail", "a cell's detail", "text-fg-muted"),
    (
        "DataRows.cell-label",
        "a cell's column label on narrow screens",
        "text-xs text-fg-muted",
    ),
    (
        "DataRows.cell-text",
        "a cell's text, bolder for numbers",
        "data-numeric:tabular-nums data-numeric:font-bold",
    ),
    (
        "DataRows.head",
        "the header row",
        "border-b border-border-muted text-xs font-semibold text-fg-muted",
    ),
    (
        "DataRows.indicator",
        "the selected row's leading bar in the data rows",
        "bg-accent",
    ),
    (
        "DataRows.rule",
        "a dividing rule in the data rows",
        "border-b border-border-muted",
    ),
    (
        "DataRows.shimmer",
        "the moving shimmer over a placeholder of the data rows",
        "bg-linear-to-r from-transparent via-border to-transparent animate-shimmer",
    ),
    (
        "DataRows.skeleton",
        "a loading placeholder bar",
        "bg-bg-subtle rounded-capsule",
    ),
    (
        "Menu.back-label",
        "the back row's label",
        "text-base leading-snug font-semibold",
    ),
    (
        "Menu.entry-label",
        "an entry's label",
        "text-base leading-snug font-semibold",
    ),
    (
        "Menu.heading",
        "a heading in the menu",
        "tracking-label uppercase text-fg-subtle text-xs font-bold",
    ),
    ("Menu.icon", "the menu's icons", "text-accent-ink"),
    ("Menu.key", "a shortcut's key in the menu", "tabular-nums"),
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
        "rounded-full bg-well group-data-ally/node:bg-info group-data-enemy/node:bg-danger",
    ),
    ("NodeGraph.label", "a node's label", "text-xs font-semibold"),
    (
        "NodeGraph.link",
        "a link between nodes, lit when active",
        "stroke-2 stroke-rim data-active:stroke-hud-accent data-active:stroke-3",
    ),
    (
        "NodeGraph.node",
        "a node's body, by shape, state and team",
        "rounded-full bg-well border-regular border-border text-fg group-data-square/node:rounded-field group-data-diamond/node:rounded-control group-data-diamond/node:rotate-45 group-data-hex/node:rounded-none group-data-hex/node:bg-transparent group-data-hex/node:border-transparent group-data-done/node:border-success group-data-active/node:border-hud-accent group-data-current/node:border-hud-accent group-data-locked/node:text-fg-subtle group-data-ally/node:bg-info group-data-ally/node:text-info-fg group-data-enemy/node:bg-danger group-data-enemy/node:text-danger-fg group-data-ringed/node:border-focus group-data-ringed/node:border-thick",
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
        "the graph's pannable ground",
        "rounded-panel bg-glass inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgBackpack.capacity",
        "the capacity line in the backpack",
        "text-caption text-fg-muted",
    ),
    (
        "RpgBackpack.footer",
        "the backpack's footer and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgBackpack.gold",
        "the gold figure in the backpack",
        "tabular-nums font-bold",
    ),
    ("RpgBackpack.gold-icon", "the gold coin", "text-gold"),
    (
        "RpgBackpack.header",
        "the backpack's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgBackpack.key-cap",
        "the key cap of a binding hint in the backpack",
        "leading-none",
    ),
    (
        "RpgBackpack.kicker",
        "a small capitalised kicker over a title or column in the backpack",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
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
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "RpgBackpack.weight",
        "the carried weight figure",
        "tabular-nums text-fg font-bold data-over:text-warn",
    ),
    (
        "RpgBackpack.weight-label",
        "the weight label",
        "text-caption text-fg-muted tracking-kicker uppercase",
    ),
    (
        "RpgConversation.auto-mark",
        "the auto-play button's selected bar",
        "bg-gold",
    ),
    (
        "RpgConversation.indicator",
        "the selected row's leading bar in the conversation",
        "bg-accent",
    ),
    (
        "RpgConversation.line",
        "a line of text in the conversation",
        "text-2xl font-bold @max-reflow/conversation-body:text-lg",
    ),
    (
        "RpgConversation.marker",
        "the mark on a reply",
        "rotate-45 bg-gold shadow-glow shadow-gold ring-thick ring-glow",
    ),
    (
        "RpgConversation.number",
        "a reply's number badge",
        "tabular-nums",
    ),
    (
        "RpgConversation.reply",
        "a reply row: ink and motion",
        "text-fg transition duration-control",
    ),
    (
        "RpgConversation.reply-state",
        "a reply's states over the pack's row",
        "hover:bg-surface-hover disabled:text-fg-subtle data-used:text-fg-subtle",
    ),
    (
        "RpgConversation.root",
        "the conversation's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgConversation.sheen",
        "the sheen across the top of the conversation",
        "bg-linear-to-r from-gold to-transparent",
    ),
    (
        "RpgConversation.speaker",
        "the speaker's name in the conversation",
        "text-sm",
    ),
    (
        "RpgConversationBacklog.entry",
        "an entry of the conversation history: ink and motion",
        "text-fg transition duration-control",
    ),
    (
        "RpgConversationBacklog.entry-state",
        "an entry of the conversation history: its states over the pack's row",
        "hover:bg-surface-hover disabled:text-fg-subtle",
    ),
    (
        "RpgConversationBacklog.header",
        "the conversation history's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgConversationBacklog.rail",
        "the speaker rail of an entry",
        "bg-gold",
    ),
    (
        "RpgConversationBacklog.root",
        "the conversation history's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgConversationBacklog.speaker",
        "the speaker's name in the conversation history",
        "font-bold text-caption text-gold tracking-label uppercase data-narration:text-fg-muted data-narration:normal-case",
    ),
    (
        "RpgConversationBacklog.status",
        "a status line in the conversation history",
        "text-caption text-fg-muted",
    ),
    (
        "RpgConversationBacklog.text",
        "message text in the conversation history",
        "text-fg data-narration:text-fg-muted data-narration:italic",
    ),
    (
        "RpgConversationBacklog.title",
        "the conversation history's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "RpgCrafting.cost",
        "a cost figure in the crafting panel",
        "tabular-nums text-fg text-lg font-bold",
    ),
    (
        "RpgCrafting.description",
        "a description line in the crafting panel",
        "text-caption text-fg-muted",
    ),
    (
        "RpgCrafting.error",
        "an error message in the crafting panel",
        "text-danger border-s-regular border-danger",
    ),
    (
        "RpgCrafting.footer",
        "the crafting panel's footer and its rule",
        "border-t border-border-muted",
    ),
    (
        "RpgCrafting.header",
        "the crafting panel's header strip and its rule",
        "border-b border-border-muted",
    ),
    ("RpgCrafting.held", "how many are held", "tabular-nums"),
    (
        "RpgCrafting.hero",
        "the crafting panel's art and its rarity ink",
        "text-common data-tier-uncommon:text-uncommon data-tier-rare:text-rare data-tier-epic:text-epic data-tier-legendary:text-legendary data-tier-mythic:text-mythic",
    ),
    (
        "RpgCrafting.hero-glow",
        "the rarity glow behind the crafting panel's art",
        "opacity-dim bg-linear-to-b from-fg-subtle to-transparent group-data-tier-uncommon/tier:from-uncommon group-data-tier-rare/tier:from-rare group-data-tier-epic/tier:from-epic group-data-tier-legendary/tier:from-legendary group-data-tier-mythic/tier:from-mythic",
    ),
    (
        "RpgCrafting.hero-name",
        "the chosen recipe's name",
        "text-xl font-bold",
    ),
    ("RpgCrafting.icon", "the crafting panel's icons", "text-fg"),
    (
        "RpgCrafting.icon-well",
        "the well an icon sits in, in the crafting panel",
        "group-data-not-can/row:opacity-dim",
    ),
    (
        "RpgCrafting.indicator",
        "the selected row's leading bar in the crafting panel",
        "bg-hud-accent",
    ),
    (
        "RpgCrafting.ingredient",
        "an ingredient's name",
        "text-fg-muted",
    ),
    (
        "RpgCrafting.ingredient-row",
        "an ingredient row, ringed when short",
        "data-not-sufficient:inset-ring-regular data-not-sufficient:inset-ring-danger",
    ),
    (
        "RpgCrafting.key-cap",
        "the key cap of a binding hint in the crafting panel",
        "leading-none",
    ),
    (
        "RpgCrafting.kicker",
        "a small capitalised kicker over a title or column in the crafting panel",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "RpgCrafting.name",
        "a name in the crafting panel",
        "font-semibold",
    ),
    (
        "RpgCrafting.quantity",
        "an ingredient's quantity",
        "tabular-nums text-fg text-lg font-bold group-data-not-sufficient/ingredient:text-danger",
    ),
    (
        "RpgCrafting.reason",
        "why an action is refused, in the crafting panel",
        "text-danger",
    ),
    (
        "RpgCrafting.recipe",
        "a recipe row: ink, hover and motion",
        "text-fg transition duration-control hover:bg-surface-hover",
    ),
    (
        "RpgCrafting.recipe-state",
        "a recipe row's states and rarity ink over the pack's row",
        "disabled:text-fg-subtle data-tier-uncommon:text-uncommon data-tier-rare:text-rare data-tier-epic:text-epic data-tier-legendary:text-legendary data-tier-mythic:text-mythic",
    ),
    (
        "RpgCrafting.root",
        "the crafting panel's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgCrafting.section",
        "a section heading in the crafting panel",
        "text-xs font-semibold tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "RpgCrafting.sheen",
        "the sheen across the top of the crafting panel",
        "bg-linear-to-r from-slot-selected-edge to-transparent to-70%",
    ),
    (
        "RpgCrafting.stepper",
        "the quantity stepper's well",
        "text-lg font-bold rounded-field bg-well inset-ring-hairline inset-ring-border",
    ),
    (
        "RpgCrafting.stepper-value",
        "the quantity figure",
        "tabular-nums",
    ),
    (
        "RpgCrafting.tier-rail",
        "the rarity-coloured leading edge of a row in the crafting panel",
        "group-data-tier-uncommon/row:bg-uncommon group-data-tier-rare/row:bg-rare group-data-tier-epic/row:bg-epic group-data-tier-legendary/row:bg-legendary group-data-tier-mythic/row:bg-mythic",
    ),
    (
        "RpgCrafting.title",
        "the crafting panel's title",
        "font-display text-base font-bold leading-tight text-fg",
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
        "a small capitalised kicker over a title or column in the item card",
        "text-sm font-bold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "RpgItemCard.kind",
        "the rarity and kind kicker",
        "text-sm font-bold tracking-kicker uppercase text-common group-data-tier-uncommon/card:text-uncommon group-data-tier-rare/card:text-rare group-data-tier-epic/card:text-epic group-data-tier-legendary/card:text-legendary group-data-tier-mythic/card:text-mythic",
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
        "a name in the item card",
        "text-fg text-shadow-lift text-shadow-border-strong group-data-tier-uncommon/card:text-uncommon group-data-tier-uncommon/card:text-shadow-uncommon group-data-tier-rare/card:text-rare group-data-tier-rare/card:text-shadow-rare group-data-tier-epic/card:text-epic group-data-tier-epic/card:text-shadow-epic group-data-tier-legendary/card:text-legendary group-data-tier-legendary/card:text-shadow-legendary group-data-tier-mythic/card:text-mythic group-data-tier-mythic/card:text-shadow-mythic font-display text-2xl",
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
        "a count in the loot window",
        "tabular-nums text-fg font-bold group-data-not-available/row:text-fg-subtle",
    ),
    (
        "RpgLoot.description",
        "a description line in the loot window",
        "text-caption text-fg-muted",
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
        "text-xs font-semibold tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "RpgLoot.name",
        "a name in the loot window",
        "text-fg group-data-tier-uncommon/row:text-uncommon group-data-tier-rare/row:text-rare group-data-tier-epic/row:text-epic group-data-tier-legendary/row:text-legendary group-data-tier-mythic/row:text-mythic group-data-not-available/row:text-fg-subtle",
    ),
    (
        "RpgLoot.root",
        "the loot window's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgLoot.row",
        "a row of the loot window: ink, hover and motion",
        "hover:bg-surface-hover transition duration-control",
    ),
    (
        "RpgLoot.sheen",
        "the sheen across the top of the loot window",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "RpgLoot.tier-rail",
        "the rarity-coloured leading edge of a row in the loot window",
        "group-focus-within/row:bg-hud-accent group-data-tier-uncommon/row:bg-uncommon group-data-tier-rare/row:bg-rare group-data-tier-epic/row:bg-epic group-data-tier-legendary/row:bg-legendary group-data-tier-mythic/row:bg-mythic",
    ),
    (
        "RpgLoot.title",
        "the loot window's title",
        "font-display text-base font-bold leading-tight text-fg",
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
        "tracking-xs text-fg-muted",
    ),
    (
        "RpgQuestLog.group-label",
        "a quest group's label",
        "font-semibold text-caption text-gold tracking-label uppercase group-data-done/heading:text-fg-subtle",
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
        "RpgQuestLog.name",
        "a name in the quest log",
        "font-semibold group-data-done/row:text-fg-subtle group-data-done/row:line-through",
    ),
    (
        "RpgQuestLog.quest",
        "a quest row: ink, hover and motion",
        "text-fg transition duration-control rounded-control hover:bg-surface-hover active:bg-surface-hover",
    ),
    (
        "RpgQuestLog.quest-state",
        "a quest row's states over the pack's row",
        "data-selected:text-fg data-selected:inset-shadow-bar data-selected:inset-shadow-hud-accent data-done:text-fg-subtle",
    ),
    (
        "RpgQuestLog.root",
        "the quest log's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgQuestLog.title",
        "the quest log's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "RpgTrade.after",
        "what is left after the trade",
        "text-caption text-fg-muted",
    ),
    (
        "RpgTrade.description",
        "a description line in the trade window",
        "text-caption text-fg-muted",
    ),
    (
        "RpgTrade.detail",
        "a detail line in the trade window",
        "border-t border-border-muted",
    ),
    (
        "RpgTrade.detail-name",
        "the chosen good's name",
        "font-semibold text-fg group-data-tier-uncommon/row:text-uncommon group-data-tier-rare/row:text-rare group-data-tier-epic/row:text-epic group-data-tier-legendary/row:text-legendary group-data-tier-mythic/row:text-mythic",
    ),
    (
        "RpgTrade.error",
        "an error message in the trade window",
        "text-danger inset-shadow-bar inset-shadow-danger",
    ),
    (
        "RpgTrade.gold",
        "the gold figure in the trade window",
        "tabular-nums",
    ),
    (
        "RpgTrade.header",
        "the trade window's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "RpgTrade.hint",
        "a hint line in the trade window",
        "text-caption text-fg-muted",
    ),
    ("RpgTrade.icon", "the trade window's icons", "text-fg"),
    (
        "RpgTrade.icon-well",
        "the well an icon sits in, in the trade window",
        "group-data-not-available/row:opacity-dim",
    ),
    (
        "RpgTrade.key-cap",
        "the key cap of a binding hint in the trade window",
        "leading-none",
    ),
    (
        "RpgTrade.kicker",
        "a small capitalised kicker over a title or column in the trade window",
        "text-xs font-semibold tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "RpgTrade.mode",
        "the buy and sell switch's track",
        "bg-tile-pressed inset-ring-hairline inset-ring-border rounded-control",
    ),
    (
        "RpgTrade.mode-option",
        "the buy or sell option of the mode switch",
        "text-fg-muted rounded-control data-on:text-fg data-on:bg-raised-hi data-on:inset-shadow-lit",
    ),
    (
        "RpgTrade.name",
        "a name in the trade window",
        "text-fg font-semibold group-data-tier-uncommon/row:text-uncommon group-data-tier-rare/row:text-rare group-data-tier-epic/row:text-epic group-data-tier-legendary/row:text-legendary group-data-tier-mythic/row:text-mythic",
    ),
    (
        "RpgTrade.price",
        "a price in the trade window",
        "text-fg font-bold group-data-not-available/row:text-danger",
    ),
    ("RpgTrade.price-value", "a price figure", "tabular-nums"),
    (
        "RpgTrade.reason",
        "why an action is refused, in the trade window",
        "text-danger",
    ),
    (
        "RpgTrade.root",
        "the trade window's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "RpgTrade.row",
        "a row of the trade window: ink, hover and motion",
        "inset-shadow-bar inset-shadow-transparent transition duration-control hover:bg-surface-hover focus-visible:inset-shadow-hud-accent",
    ),
    (
        "RpgTrade.row-state",
        "a row of the trade window: its states over the pack's row",
        "group-data-tier-uncommon/row:inset-shadow-uncommon group-data-tier-rare/row:inset-shadow-rare group-data-tier-epic/row:inset-shadow-epic group-data-tier-legendary/row:inset-shadow-legendary group-data-tier-mythic/row:inset-shadow-mythic disabled:shadow-none disabled:text-fg-subtle",
    ),
    (
        "RpgTrade.sheen",
        "the sheen across the top of the trade window",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "RpgTrade.stock",
        "how many the merchant has",
        "text-caption text-fg-muted",
    ),
    (
        "RpgTrade.title",
        "the trade window's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "RpgTrade.total",
        "the total price",
        "tabular-nums text-fg text-xl font-bold",
    ),
    (
        "RpgTrade.total-label",
        "the total's label",
        "text-xs font-semibold tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "RpgTrade.was",
        "a struck-through former price in the trade window",
        "line-through text-fg-muted font-semibold tabular-nums",
    ),
    ("SplitView.pane", "a pane's corners", "rounded-control"),
    (
        "TooltipCard.body",
        "the tooltip card's body text",
        "text-base leading-normal text-fg-muted",
    ),
    (
        "TooltipCard.compare-title",
        "the equipped item's title",
        "font-semibold text-xs leading-snug text-fg-subtle tracking-label uppercase",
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
        "text-caption leading-snug text-fg-subtle",
    ),
    (
        "TooltipCard.hint",
        "a hint line in the tooltip card",
        "font-semibold text-caption text-fg transition duration-control",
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
        "tabular-nums text-fg text-base font-bold",
    ),
    (
        "TooltipCard.subtitle",
        "the tooltip card's subtitle",
        "font-semibold text-xs leading-snug text-fg-muted tracking-label uppercase",
    ),
    (
        "TooltipCard.tier",
        "the rarity ink of the card's header",
        "data-common:text-common data-uncommon:text-uncommon data-rare:text-rare data-epic:text-epic data-legendary:text-legendary data-mythic:text-mythic",
    ),
    (
        "TooltipCard.title",
        "the tooltip card's title",
        "font-display text-lg font-bold leading-snug",
    ),
    (
        "TooltipCard.wash",
        "the rarity wash behind the header",
        "bg-linear-to-b from-current to-transparent opacity-veil",
    ),
    (
        "Tree.chevron",
        "a chevron in the tree",
        "transition duration-control",
    ),
    (
        "Tree.guide",
        "the indent guide of a nested row",
        "bg-border",
    ),
    (
        "Tree.label",
        "a node's label, bolder when selected",
        "group-data-selected/row:font-semibold",
    ),
    (
        "Tree.row",
        "a row of the tree: ink, hover and motion",
        "text-fg-muted hover:bg-surface-hover focus:bg-surface-hover data-selected:text-fg data-selected:bg-surface-hover data-selected:inset-shadow-bar data-selected:inset-shadow-accent",
    ),
];
