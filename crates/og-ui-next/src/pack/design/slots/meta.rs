//! Meta screens: achievements, chat, quests, daily rewards, friends, inbox, news, pass, profile, reveal and shop.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Achievements.claim",
        "the claim button's entrance in the achievements list",
        "animate-pop",
    ),
    (
        "Achievements.claimed",
        "the claimed stamp in the achievements list",
        "animate-stamp",
    ),
    (
        "Achievements.description",
        "a description line in the achievements list",
        "text-caption text-fg-muted",
    ),
    (
        "Achievements.header",
        "the achievements list's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "Achievements.icon-well",
        "the well an icon sits in, in the achievements list",
        "rounded-card text-fg-muted group-data-claimed/row:opacity-muted",
    ),
    (
        "Achievements.locked",
        "a locked entry in the achievements list",
        "opacity-dim",
    ),
    (
        "Achievements.name",
        "a name in the achievements list",
        "text-fg font-bold text-base group-data-state-locked/row:text-fg-muted",
    ),
    (
        "Achievements.progress",
        "a progress bar in the achievements list",
        "bg-layer-3",
    ),
    (
        "Achievements.progress-text",
        "a progress figure in the achievements list",
        "text-caption font-bold tabular-nums text-fg",
    ),
    (
        "Achievements.rarity",
        "the share of players who hold it",
        "text-lg font-bold tabular-nums text-fg group-data-tier-legendary/rarity:text-gold",
    ),
    (
        "Achievements.rarity-label",
        "the players caption under a rarity figure",
        "text-2xs tracking-label uppercase text-fg-subtle",
    ),
    (
        "Achievements.root",
        "the achievements list's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Achievements.row",
        "a row of the achievements list: ink, hover and motion",
        "text-fg transition duration-control hover:bg-surface-hover",
    ),
    (
        "Achievements.status",
        "a status line in the achievements list",
        "tracking-xs text-caption text-fg-muted data-state-unlocked:text-success",
    ),
    (
        "Achievements.summary",
        "the achievements list's summary",
        "text-display-lg font-bold tabular-nums text-fg leading-flat @max-reflow/achievements-body:text-display-sm",
    ),
    (
        "Achievements.title",
        "the achievements list's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Chat.author",
        "a message's author",
        "tracking-xs text-info font-bold data-kind-own:text-gold",
    ),
    ("Chat.channel", "a channel's name", "font-bold"),
    ("Chat.notice", "a notice line", "tracking-xs text-warn"),
    (
        "Chat.root",
        "the chat's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Chat.system",
        "the system sender's name",
        "tracking-xs text-fg-muted font-bold",
    ),
    (
        "Chat.system-icon",
        "the mark of a system message",
        "text-gold",
    ),
    (
        "Chat.text",
        "message text in the chat",
        "text-fg group-data-kind-own/message:bg-surface-hover group-data-kind-system/message:text-fg-muted data-bubble:bg-layer-2 data-bubble:rounded-card",
    ),
    (
        "Chat.time",
        "a message's time",
        "text-caption text-fg-subtle tabular-nums",
    ),
    (
        "Chat.unread",
        "an unread count on a channel",
        "tabular-nums",
    ),
    (
        "DailyQuests.claim",
        "the claim button's entrance in the daily quests",
        "animate-pop",
    ),
    (
        "DailyQuests.claimed",
        "the claimed stamp in the daily quests",
        "animate-stamp",
    ),
    (
        "DailyQuests.header",
        "the daily quests's header strip and its rule",
        "border-b border-border-muted",
    ),
    ("DailyQuests.icon", "the daily quests's icons", "text-fg"),
    (
        "DailyQuests.icon-well",
        "the well an icon sits in, in the daily quests",
        "group-data-state-claimed/row:opacity-muted",
    ),
    (
        "DailyQuests.icon.done",
        "the daily quests's icons once done",
        "text-gold",
    ),
    (
        "DailyQuests.name",
        "a name in the daily quests",
        "text-fg font-semibold text-lg group-data-state-claimed/row:text-fg-subtle",
    ),
    (
        "DailyQuests.progress",
        "a progress bar in the daily quests",
        "group-data-state-claimed/row:opacity-muted",
    ),
    (
        "DailyQuests.progress-text",
        "a progress figure in the daily quests",
        "font-bold tabular-nums text-fg group-data-state-done/progress:text-gold group-data-state-claimed/row:text-fg-subtle",
    ),
    (
        "DailyQuests.reward",
        "a reward in the daily quests",
        "text-fg",
    ),
    (
        "DailyQuests.reward-amount",
        "a reward's amount in the daily quests",
        "text-xl font-bold tabular-nums",
    ),
    (
        "DailyQuests.reward-ink",
        "the ink of a quest's reward in the daily quests",
        "group-data-state-claimed/row:text-fg-subtle",
    ),
    (
        "DailyQuests.reward-ink.done",
        "the ink of a quest's reward in the daily quests once done",
        "text-gold",
    ),
    (
        "DailyQuests.root",
        "the daily quests's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "DailyQuests.row",
        "a row of the daily quests: ink, hover and motion",
        "text-fg transition duration-control hover:bg-surface-hover",
    ),
    (
        "DailyQuests.title",
        "the daily quests's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "DailyRewards.amount",
        "an amount in the daily rewards",
        "text-lg font-bold tabular-nums text-fg group-data-state-claimed/cell:text-fg-muted group-data-state-missed/cell:text-fg-muted",
    ),
    (
        "DailyRewards.art",
        "a day's art",
        "group-data-state-claimed/cell:opacity-dim group-data-state-missed/cell:opacity-dim",
    ),
    (
        "DailyRewards.cell",
        "a cell of the daily rewards",
        "transition duration-control",
    ),
    (
        "DailyRewards.cell-state",
        "a day cell's milestone, today and claimable looks",
        "data-milestone:inset-ring-regular data-milestone:inset-ring-epic data-state-today:inset-ring-regular data-state-today:inset-ring-gold data-claimable:hover:bg-surface-hover data-claimable:active:scale-press",
    ),
    (
        "DailyRewards.day",
        "a day of the daily rewards",
        "bg-well group-data-milestone/cell:bg-epic group-data-milestone/cell:text-epic-fg group-data-state-today/cell:bg-gold-fill group-data-state-today/cell:text-gold-fill-fg",
    ),
    (
        "DailyRewards.day-label",
        "a day's label",
        "tracking-label uppercase font-bold text-caption",
    ),
    (
        "DailyRewards.header",
        "the daily rewards's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "DailyRewards.icon",
        "the daily rewards's icons",
        "text-fg group-data-milestone/cell:text-epic-hi group-data-state-today/cell:text-gold",
    ),
    (
        "DailyRewards.refresh",
        "the reset line",
        "tracking-xs text-fg-muted",
    ),
    (
        "DailyRewards.refresh-time",
        "the time until the next reset",
        "text-fg",
    ),
    (
        "DailyRewards.root",
        "the daily rewards's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "DailyRewards.stamp",
        "the claimed stamp on a day",
        "bg-success text-success-fg shadow-plate ring-thick ring-fill -rotate-8 rounded-capsule animate-stamp",
    ),
    (
        "DailyRewards.status",
        "a status line in the daily rewards",
        "tracking-label uppercase font-bold text-caption text-fg-subtle bg-well group-data-state-claimed/cell:bg-success group-data-state-claimed/cell:text-success-fg group-data-state-missed/cell:bg-danger group-data-state-missed/cell:text-danger-fg group-data-state-today/cell:bg-gold-fill group-data-state-today/cell:text-gold-fill-fg",
    ),
    (
        "DailyRewards.title",
        "the daily rewards's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Friends.activity",
        "a friend's activity",
        "text-caption text-fg-muted",
    ),
    (
        "Friends.avatar",
        "a friend's avatar ink and corners",
        "text-fg rounded-full",
    ),
    (
        "Friends.friend",
        "a friend row: ink and motion",
        "text-fg transition duration-control hover:bg-transparent",
    ),
    (
        "Friends.header",
        "the friends list's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "Friends.name",
        "a name in the friends list",
        "font-semibold text-lg text-fg",
    ),
    (
        "Friends.note",
        "a friend request's note",
        "text-caption text-fg-muted",
    ),
    ("Friends.presence", "a friend's avatar, by presence", ""),
    (
        "Friends.presence-dot",
        "the presence mark on a friend's avatar",
        "",
    ),
    (
        "Friends.presence-dot.away",
        "the presence mark on a friend's avatar while away or offline",
        "bg-warn",
    ),
    (
        "Friends.presence-dot.ingame",
        "the presence mark on a friend's avatar while in game",
        "bg-info",
    ),
    (
        "Friends.presence-dot.offline",
        "the presence mark on a friend's avatar while offline",
        "bg-fg-subtle opacity-dim",
    ),
    (
        "Friends.presence-dot.online",
        "the presence mark on a friend's avatar while online",
        "bg-success",
    ),
    (
        "Friends.presence-ink",
        "a friend's presence in words",
        "text-fg-muted",
    ),
    (
        "Friends.presence-ink.away",
        "a friend's presence in words while away or offline",
        "text-warn",
    ),
    (
        "Friends.presence-ink.ingame",
        "a friend's presence in words while in game",
        "text-info",
    ),
    (
        "Friends.presence-ink.online",
        "a friend's presence in words while online",
        "text-success",
    ),
    (
        "Friends.presence.away",
        "a friend's avatar, by presence while away or offline",
        "opacity-dim",
    ),
    (
        "Friends.request",
        "a friend request row",
        "text-fg transition duration-control",
    ),
    (
        "Friends.request-avatar",
        "a friend request's avatar",
        "text-gold rounded-full",
    ),
    (
        "Friends.root",
        "the friends list's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Friends.section",
        "a section heading in the friends list",
        "tracking-label uppercase text-gold font-bold text-caption",
    ),
    (
        "Friends.status",
        "a status line in the friends list",
        "tracking-xs font-bold",
    ),
    (
        "Friends.status-dot",
        "the ring round a friend's presence mark",
        "rotate-45 inset-ring-hairline inset-ring-surface",
    ),
    (
        "Friends.title",
        "the friends list's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Inbox.attachment",
        "an attachment's ink",
        "text-gold font-bold",
    ),
    (
        "Inbox.attachment-amount",
        "an attachment's amount",
        "tabular-nums",
    ),
    ("Inbox.attachment-icon", "an attachment's icon", "text-gold"),
    (
        "Inbox.attachment-mark",
        "the attachment mark on a message",
        "text-gold",
    ),
    (
        "Inbox.attachments-label",
        "the attachments label",
        "font-bold text-caption tracking-label uppercase text-fg-muted",
    ),
    ("Inbox.body", "the inbox's body text", "text-fg-muted"),
    (
        "Inbox.date",
        "a date in the inbox",
        "text-caption text-fg-muted",
    ),
    (
        "Inbox.detail-subject",
        "the open message's subject",
        "font-bold text-lg text-fg",
    ),
    (
        "Inbox.header",
        "the inbox's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "Inbox.message",
        "a message row: ink, hover and motion",
        "text-fg transition duration-control hover:bg-surface-hover disabled:text-fg-subtle",
    ),
    (
        "Inbox.preview",
        "a message's preview line",
        "text-caption text-fg-muted",
    ),
    (
        "Inbox.root",
        "the inbox's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Inbox.sender",
        "a message's sender",
        "text-caption text-fg-muted",
    ),
    ("Inbox.subject", "a message's subject", "font-bold text-lg"),
    (
        "Inbox.subject-ink",
        "a message's subject ink, brighter while unread",
        "text-fg-muted",
    ),
    (
        "Inbox.subject-ink.unread",
        "a message's subject ink, brighter while unread while unread",
        "text-fg",
    ),
    (
        "Inbox.title",
        "the inbox's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    ("News.body", "the news feed's body text", "text-fg-muted"),
    (
        "News.date",
        "a date in the news feed",
        "text-caption text-fg-subtle",
    ),
    (
        "News.entry",
        "an entry of the news feed: ink and motion",
        "transition duration-control",
    ),
    (
        "News.entry-title",
        "an entry's title",
        "font-bold text-xl leading-6.5 text-fg",
    ),
    (
        "News.header",
        "the news feed's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "News.heading",
        "a heading in the news feed",
        "tracking-xs text-fg-muted",
    ),
    (
        "News.image",
        "a picture in the news feed",
        "rounded-card bg-layer-2",
    ),
    (
        "News.root",
        "the news feed's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "News.summary",
        "the news feed's summary",
        "text-caption text-fg-muted",
    ),
    (
        "News.title",
        "the news feed's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "PassTrack.free",
        "the free track's label",
        "font-bold text-fg-muted border-s-thick border-fg-subtle",
    ),
    (
        "PassTrack.header",
        "the season pass's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "PassTrack.kicker",
        "a small capitalised kicker over a title or column in the season pass",
        "text-xs font-semibold tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "PassTrack.level",
        "the level figure in the season pass",
        "text-title font-bold text-accent-fg bg-accent rounded-card shadow-glow-sm",
    ),
    (
        "PassTrack.locked",
        "a locked entry in the season pass",
        "text-caption text-fg-subtle",
    ),
    (
        "PassTrack.premium",
        "the premium track's label",
        "font-bold text-gold border-s-thick border-gold",
    ),
    (
        "PassTrack.progress",
        "the progress figure",
        "tabular-nums text-fg font-bold",
    ),
    (
        "PassTrack.progress-label",
        "the progress label",
        "font-semibold text-xs leading-4.5 text-fg-subtle tracking-kicker uppercase",
    ),
    (
        "PassTrack.reward-amount",
        "a reward's amount in the season pass",
        "font-bold text-fg tabular-nums",
    ),
    (
        "PassTrack.reward-detail",
        "a reward's detail line",
        "text-xs text-fg-muted",
    ),
    (
        "PassTrack.reward-icon",
        "a reward's icon in the season pass",
        "text-fg",
    ),
    (
        "PassTrack.reward-icon.claimed",
        "a reward's icon in the season pass once claimed",
        "opacity-dim",
    ),
    (
        "PassTrack.reward-name",
        "a reward's name in the season pass",
        "text-fg font-semibold",
    ),
    (
        "PassTrack.root",
        "the season pass's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "PassTrack.sheen",
        "the sheen across the top of the season pass",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "PassTrack.title",
        "the season pass's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Profile.action",
        "an action button's type",
        "text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    (
        "Profile.action-reason",
        "why an action is refused",
        "text-caption leading-4.5 text-fg-muted",
    ),
    (
        "Profile.bio",
        "the player's bio",
        "text-reading leading-normal text-fg",
    ),
    (
        "Profile.handle",
        "the player's handle line",
        "text-caption leading-4.5 text-fg-muted",
    ),
    (
        "Profile.loading",
        "the loading message of the profile",
        "text-base text-fg-muted",
    ),
    (
        "Profile.name",
        "a name in the profile",
        "font-display text-3xl font-bold leading-flat tracking-sm uppercase text-fg @max-reflow/profile-body:text-xl",
    ),
    (
        "Profile.stat",
        "a stat tile's motion",
        "transition duration-control",
    ),
    (
        "Profile.stat-detail",
        "a stat's detail line",
        "text-caption leading-4.5 text-fg-muted",
    ),
    (
        "Profile.stat-label",
        "a stat's name in the profile",
        "font-semibold text-xs leading-snug text-fg-muted tracking-label uppercase",
    ),
    (
        "Profile.stat-value",
        "a stat's figure in the profile",
        "text-display-sm @max-reflow/profile-body:text-2xl text-fg leading-flat font-bold tabular-nums",
    ),
    (
        "Reveal.body",
        "the reward reveal's body text",
        "text-caption text-fg-muted",
    ),
    (
        "Reveal.emblem",
        "the emblem's well",
        "rounded-capsule bg-well inset-ring-regular inset-ring-gold shadow-glow",
    ),
    ("Reveal.emblem-icon", "the emblem's icon", "text-gold"),
    (
        "Reveal.header",
        "the reward reveal's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "Reveal.kicker",
        "a small capitalised kicker over a title or column in the reward reveal",
        "text-xs font-semibold tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "Reveal.new-dot",
        "the dot marking something new in the reward reveal",
        "bg-accent shadow-glow-sm ring-regular ring-surface rounded-capsule",
    ),
    (
        "Reveal.reward",
        "a reward in the reward reveal",
        "transition duration-control hover:bg-transparent hover:shadow-none",
    ),
    (
        "Reveal.reward-amount",
        "a reward's amount in the reward reveal",
        "tabular-nums",
    ),
    (
        "Reveal.reward-icon",
        "a reward's icon in the reward reveal",
        "text-fg",
    ),
    (
        "Reveal.reward-name",
        "a reward's name in the reward reveal",
        "text-fg font-semibold",
    ),
    (
        "Reveal.reward-tier",
        "a reward's rarity in words",
        "text-xs font-bold tracking-kicker uppercase text-fg-muted group-data-tier-uncommon/reward:text-uncommon group-data-tier-rare/reward:text-rare group-data-tier-epic/reward:text-epic group-data-tier-legendary/reward:text-legendary group-data-tier-mythic/reward:text-mythic text-shadow-tag",
    ),
    (
        "Reveal.root",
        "the reward reveal's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Reveal.sheen",
        "the sheen across the top of the reward reveal",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "Reveal.title",
        "the reward reveal's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Shop.amount",
        "an amount in the shop",
        "tabular-nums font-bold",
    ),
    ("Shop.error-icon", "the error's icon", "text-danger"),
    (
        "Shop.header",
        "the shop's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "Shop.key-cap",
        "the key cap of a binding hint in the shop",
        "leading-none",
    ),
    (
        "Shop.kicker",
        "a small capitalised kicker over a title or column in the shop",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "Shop.offer",
        "an offer's motion",
        "transition duration-control",
    ),
    (
        "Shop.offer-art",
        "an offer's art well",
        "text-fg-muted rounded-card",
    ),
    (
        "Shop.offer-badge",
        "an offer's badge figure",
        "tabular-nums",
    ),
    (
        "Shop.offer-detail",
        "an offer's detail line",
        "text-caption text-fg-muted",
    ),
    (
        "Shop.offer-glow",
        "an offer's rarity glow",
        "opacity-faint bg-linear-to-b from-common to-transparent group-data-tier-uncommon/offer:from-uncommon group-data-tier-rare/offer:from-rare group-data-tier-epic/offer:from-epic group-data-tier-legendary/offer:from-legendary group-data-tier-mythic/offer:from-mythic",
    ),
    (
        "Shop.offer-hover",
        "an offer's hover ground in the shop",
        "",
    ),
    (
        "Shop.offer-hover.buyable",
        "an offer's hover ground in the shop while it can be bought",
        "hover:bg-surface-hover",
    ),
    (
        "Shop.offer-name",
        "an offer's name",
        "text-fg text-base font-bold leading-tight group-data-refused/offer:text-fg-muted",
    ),
    (
        "Shop.offer-picture",
        "an offer's icon or picture in the shop",
        "",
    ),
    (
        "Shop.offer-picture.refused",
        "an offer's icon or picture in the shop while it cannot be bought",
        "opacity-dim",
    ),
    (
        "Shop.price",
        "a price in the shop",
        "text-base text-fg data-short:text-danger",
    ),
    (
        "Shop.price-row",
        "a price row and its rule in the shop",
        "border-t border-border-muted",
    ),
    (
        "Shop.root",
        "the shop's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Shop.selected-ring",
        "the ring round the selected offer",
        "rounded-card inset-ring-regular inset-ring-accent",
    ),
    (
        "Shop.title",
        "the shop's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "Shop.wallet-amount",
        "a wallet currency's amount",
        "tabular-nums text-fg font-bold",
    ),
    ("Shop.wallet-icon", "a wallet currency's icon", "text-gold"),
    (
        "Shop.was",
        "a struck-through former price in the shop",
        "line-through text-fg-muted text-caption font-semibold",
    ),
    (
        "ShopConfirm.amount",
        "an amount in the purchase confirmation",
        "tabular-nums text-fg font-bold",
    ),
    (
        "ShopConfirm.balance",
        "the balance after buying",
        "font-bold tabular-nums",
    ),
    (
        "ShopConfirm.balance-label",
        "the balance label",
        "font-semibold text-xs leading-4.5 text-fg-subtle tracking-kicker uppercase",
    ),
    (
        "ShopConfirm.detail",
        "a detail line in the purchase confirmation",
        "text-fg-muted",
    ),
    (
        "ShopConfirm.error",
        "an error message in the purchase confirmation",
        "rounded-control bg-danger text-danger-fg inset-shadow-bar inset-shadow-danger",
    ),
    (
        "ShopConfirm.header",
        "the purchase confirmation's header strip and its rule",
        "border-b border-border-muted",
    ),
    (
        "ShopConfirm.icon",
        "the purchase confirmation's icons",
        "text-fg",
    ),
    (
        "ShopConfirm.missing",
        "the amount still missing",
        "font-bold tabular-nums text-danger",
    ),
    (
        "ShopConfirm.name",
        "a name in the purchase confirmation",
        "text-fg text-xl font-bold",
    ),
    (
        "ShopConfirm.price",
        "a price in the purchase confirmation",
        "text-2xl text-fg group-data-short/entry:text-danger",
    ),
    (
        "ShopConfirm.price-label",
        "the price label",
        "font-semibold text-xs leading-4.5 text-fg-subtle tracking-kicker uppercase",
    ),
    (
        "ShopConfirm.price-row",
        "a price row and its rule in the purchase confirmation",
        "data-later:border-t data-later:border-material-control-hover",
    ),
    (
        "ShopConfirm.reason",
        "why an action is refused, in the purchase confirmation",
        "text-danger",
    ),
    (
        "ShopConfirm.root",
        "the purchase confirmation's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "ShopConfirm.sheen",
        "the sheen across the top of the purchase confirmation",
        "bg-linear-to-r from-sheen to-transparent to-70%",
    ),
    (
        "ShopConfirm.short-label",
        "the shortfall kicker",
        "text-xs font-semibold tracking-kicker uppercase text-danger",
    ),
    (
        "ShopConfirm.title",
        "the purchase confirmation's title",
        "font-display text-xs font-semibold leading-tight tracking-kicker uppercase text-fg-subtle",
    ),
    (
        "ShopConfirm.was",
        "a struck-through former price in the purchase confirmation",
        "line-through text-fg-muted text-reading font-semibold",
    ),
];
