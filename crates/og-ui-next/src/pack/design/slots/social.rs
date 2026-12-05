//! Players and services: the lobby, player cards, the scoreboard, chat, friends, the inbox, news and the profile.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Lobby.button-label",
        "a lobby button's label",
        "text-2xl font-bold uppercase",
    ),
    (
        "Lobby.countdown",
        "the time before the match starts",
        "font-display text-display-2xl leading-none font-bold tabular-nums text-gold text-shadow-lift @max-reflow/lobby-body:text-display-md",
    ),
    (
        "Lobby.countdown-label",
        "the countdown's caption",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "Lobby.countdown-plate",
        "the countdown's plate",
        "py-2 px-6 rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel surface-brackets shadow-plate",
    ),
    (
        "Lobby.detail",
        "the match's line",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "Lobby.heading",
        "the lobby's heading",
        "font-display text-display-lg leading-none font-bold uppercase italic text-fg text-shadow-lift @max-reflow/lobby-body:text-display-sm",
    ),
    ("Lobby.keycap", "a key cap's glyph", "text-xl leading-none"),
    (
        "Lobby.list",
        "the seats' scrolling edge fade",
        "mask-scroll-y",
    ),
    ("Lobby.root", "the lobby's ground and ink", "text-fg"),
    (
        "Lobby.team",
        "a team column's name",
        "font-display text-3xl leading-tight font-bold uppercase pb-1 truncate",
    ),
    (
        "Lobby.team.a",
        "the first team's name",
        "text-team1 inset-shadow-underline inset-shadow-team1",
    ),
    (
        "Lobby.team.b",
        "the second team's name",
        "text-team2 inset-shadow-underline inset-shadow-team2",
    ),
    ("Lobby.team.none", "a roster without teams", ""),
    (
        "Lobby.vs",
        "the VS between the team columns",
        "font-display text-display-lg leading-none font-bold italic text-gold text-shadow-lift @max-reflow/lobby-body:text-display-sm",
    ),
    (
        "PlayerCard.emblem",
        "the rank's hex emblem",
        "clip-hex bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "PlayerCard.emblem-icon",
        "the rank emblem's glyph",
        "text-gold-fg",
    ),
    (
        "PlayerCard.frame",
        "a player's seat card: a bevelled plate with a cut corner that lifts under the pointer",
        "min-h-xxl py-2 px-3 rounded-card corner-cut bg-linear-to-r from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-rim transition duration-control data-compact:py-3 data-compact:px-2",
    ),
    (
        "PlayerCard.frame.local",
        "the local player's card: washed and lit in the accent",
        "from-accent/30 to-plate-lo inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/50",
    ),
    (
        "PlayerCard.frame.open",
        "an empty seat: a dim searching plate that breathes",
        "bg-none bg-well/60 shadow-none inset-ring-border-muted animate-breathe",
    ),
    (
        "PlayerCard.light",
        "the ready light at a portrait's corner",
        "rounded-full ring-thick ring-bg transition duration-control",
    ),
    (
        "PlayerCard.light.declined",
        "a declined light",
        "bg-danger shadow-glow-sm shadow-danger",
    ),
    ("PlayerCard.light.offline", "an offline light", "bg-track"),
    (
        "PlayerCard.light.ready",
        "a lit ready light",
        "bg-success shadow-glow-md shadow-success",
    ),
    (
        "PlayerCard.light.waiting",
        "a waiting light",
        "bg-fg-subtle",
    ),
    (
        "PlayerCard.name",
        "a player's name",
        "font-display text-2xl leading-tight font-bold text-fg text-shadow-soft",
    ),
    (
        "PlayerCard.portrait",
        "a portrait's rim, cut into an octagon",
        "p-1 clip-octagon bg-linear-to-b from-rim-strong to-rim-soft",
    ),
    (
        "PlayerCard.portrait-ground",
        "the ground behind a portrait",
        "clip-octagon bg-radial from-plate-hi to-well",
    ),
    (
        "PlayerCard.portrait-icon",
        "a player's fallback glyph",
        "text-fg",
    ),
    (
        "PlayerCard.portrait.a",
        "a first-team portrait's rim",
        "from-team1 to-team1/40 shadow-glow-sm shadow-team1/60",
    ),
    (
        "PlayerCard.portrait.b",
        "a second-team portrait's rim",
        "from-team2 to-team2/40 shadow-glow-sm shadow-team2/60",
    ),
    (
        "PlayerCard.portrait.none",
        "a portrait's rim without a side",
        "",
    ),
    (
        "PlayerCard.rank",
        "a player's rank",
        "text-sm leading-tight font-bold text-gold",
    ),
    (
        "PlayerCard.searching",
        "an empty seat's Searching word",
        "text-lg leading-tight font-semibold italic text-fg-muted animate-pulse",
    ),
    (
        "PlayerCard.searching-icon",
        "an empty seat's glyph",
        "text-fg-subtle opacity-muted",
    ),
    (
        "PlayerCard.state",
        "the ready state in words",
        "font-display text-lg leading-none font-bold uppercase italic",
    ),
    (
        "PlayerCard.state.declined",
        "Declined in words",
        "text-danger",
    ),
    (
        "PlayerCard.state.offline",
        "Disconnected in words",
        "text-fg-subtle",
    ),
    (
        "PlayerCard.state.ready",
        "Ready in words",
        "text-success text-shadow-soft",
    ),
    (
        "PlayerCard.state.waiting",
        "Not ready or Waiting in words",
        "text-fg-muted",
    ),
    (
        "PlayerCard.tag",
        "a Host or You tag",
        "py-0.5 px-1.5 rounded-control text-xs leading-none font-bold uppercase",
    ),
    (
        "PlayerCard.tag.host",
        "the Host tag",
        "bg-gold/20 text-gold inset-ring-hairline inset-ring-gold/60",
    ),
    (
        "PlayerCard.tag.you",
        "the You tag",
        "bg-accent text-accent-fill-fg",
    ),
    (
        "Scoreboard.band",
        "a team's band",
        "p-2 rounded-card corner-cut surface-bevel shadow-panel",
    ),
    (
        "Scoreboard.band-head",
        "a band's head: the team score and name",
        "pb-2 px-2",
    ),
    (
        "Scoreboard.band-head.a",
        "the first team's head ink",
        "text-team1 inset-shadow-underline inset-shadow-team1",
    ),
    (
        "Scoreboard.band-head.b",
        "the second team's head ink",
        "text-team2 inset-shadow-underline inset-shadow-team2",
    ),
    (
        "Scoreboard.band.a",
        "the first team's band",
        "bg-linear-to-r from-team1/30 via-plate-lo to-plate-lo",
    ),
    (
        "Scoreboard.band.b",
        "the second team's band",
        "bg-linear-to-r from-team2/30 via-plate-lo to-plate-lo",
    ),
    (
        "Scoreboard.caption",
        "a column's head (K, D, A, Score)",
        "text-base font-bold text-fg-muted",
    ),
    (
        "Scoreboard.heading",
        "the scoreboard's heading",
        "font-display text-display-sm leading-tight font-bold uppercase text-fg text-shadow-lift",
    ),
    (
        "Scoreboard.list",
        "the bands' scrolling edge fade",
        "mask-scroll-y",
    ),
    (
        "Scoreboard.name",
        "a player's name",
        "font-display text-2xl leading-tight font-bold text-fg",
    ),
    (
        "Scoreboard.portrait",
        "a player's portrait",
        "clip-octagon bg-radial from-plate-hi to-well",
    ),
    (
        "Scoreboard.portrait-icon",
        "a player's fallback glyph",
        "text-fg",
    ),
    (
        "Scoreboard.portrait.a",
        "a first-team portrait",
        "from-team1/50",
    ),
    (
        "Scoreboard.portrait.b",
        "a second-team portrait",
        "from-team2/50",
    ),
    ("Scoreboard.root", "the scoreboard's ink", "text-fg"),
    (
        "Scoreboard.row",
        "a player's strip",
        "py-1 px-2 rounded-control bg-plate-lo/70 inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Scoreboard.row.local",
        "the local player's strip: washed and lit in the accent",
        "bg-linear-to-r from-accent/35 to-accent/5 inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/50",
    ),
    (
        "Scoreboard.row.out",
        "a disconnected player's strip: solid but greyed and darkened",
        "grayscale brightness-70",
    ),
    (
        "Scoreboard.score",
        "a player's score",
        "font-display text-3xl leading-none font-bold tabular-nums text-gold",
    ),
    (
        "Scoreboard.stat",
        "a kill, death or assist count",
        "font-display text-3xl leading-none font-bold tabular-nums text-fg",
    ),
    ("Scoreboard.stat.deaths", "a death count", "text-fg-muted"),
    (
        "Scoreboard.tag",
        "a You or Disconnected tag",
        "text-xs leading-tight font-bold uppercase",
    ),
    ("Scoreboard.tag.out", "the Disconnected tag", "text-danger"),
    ("Scoreboard.tag.you", "the You tag", "text-accent-ink"),
    (
        "Scoreboard.team",
        "a team's name",
        "font-display text-2xl leading-tight font-bold uppercase",
    ),
    (
        "Scoreboard.team-score",
        "a team's score",
        "font-display text-display-xl leading-none font-bold italic tabular-nums text-shadow-lift",
    ),
    (
        "Chat.root",
        "the chat's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Chat.channel",
        "a channel tab's name",
        "font-display font-bold uppercase tracking-md",
    ),
    (
        "Chat.unread",
        "a channel's unread count",
        "rounded-capsule bg-gold text-gold-fg text-xs font-bold tabular-nums shadow-glow-sm shadow-gold/40",
    ),
    (
        "Chat.log",
        "the dark well the messages scroll in",
        "rounded-card bg-well shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Chat.portrait",
        "a sender's portrait socket",
        "bg-tile text-fg-muted",
    ),
    (
        "Chat.portrait.own",
        "the player's own portrait socket",
        "inset-ring-regular inset-ring-gold text-gold",
    ),
    (
        "Chat.author",
        "a sender's name",
        "font-display text-base font-bold text-info",
    ),
    ("Chat.author.own", "the player's own name", "text-gold"),
    (
        "Chat.time",
        "a message's time",
        "text-xs tabular-nums text-fg-subtle",
    ),
    (
        "Chat.bubble",
        "another player's message bubble",
        "text-base text-fg rounded-card bg-layer-3 inset-ring-hairline inset-ring-border",
    ),
    (
        "Chat.bubble.own",
        "the player's own message bubble",
        "bg-gold-surface inset-ring-gold-border",
    ),
    (
        "Chat.system",
        "a system line: a centred banner",
        "text-sm font-semibold text-gold corner-cut rounded-control bg-linear-to-r from-transparent via-plate-hi to-transparent",
    ),
    (
        "Chat.notice",
        "the notice strip over the field",
        "text-sm font-semibold rounded-control bg-warn-surface text-warn inset-ring-hairline inset-ring-warn-border",
    ),
    (
        "Friends.root",
        "the squad screen's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Friends.header",
        "the squad screen's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "Friends.title",
        "the squad screen's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "Friends.online",
        "the online count",
        "font-display text-lg font-bold tabular-nums text-success",
    ),
    (
        "Friends.section",
        "a section heading",
        "font-display text-xl font-bold uppercase tracking-md text-gold",
    ),
    (
        "Friends.request",
        "a friend request card: gold-edged",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong inset-ring-regular inset-ring-gold-border",
    ),
    (
        "Friends.request-avatar",
        "a requester's portrait",
        "text-gold",
    ),
    (
        "Friends.card",
        "a friend's portrait card: plate, hover and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:-translate-y-xxs hover:shadow-raise-hover",
    ),
    (
        "Friends.card.selected",
        "the chosen friend's card",
        "inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/40",
    ),
    (
        "Friends.card.away",
        "an away or offline friend's card: dimmed",
        "opacity-muted",
    ),
    ("Friends.avatar", "a friend's portrait ink", "text-fg-muted"),
    (
        "Friends.light",
        "a presence light on a portrait's rim",
        "rounded-full ring-regular ring-surface bg-fg-subtle",
    ),
    (
        "Friends.light.online",
        "the light while online",
        "bg-success shadow-glow-sm shadow-success/60",
    ),
    (
        "Friends.light.ingame",
        "the light while in game",
        "bg-info shadow-glow-sm shadow-info/60",
    ),
    ("Friends.light.away", "the light while away", "bg-warn"),
    (
        "Friends.light.offline",
        "the light while offline",
        "bg-fg-subtle",
    ),
    (
        "Friends.level",
        "a friend's level on the portrait's foot",
        "text-xs font-bold tabular-nums rounded-capsule bg-shade-deep text-gold inset-ring-hairline inset-ring-gold-border",
    ),
    (
        "Friends.name",
        "a name",
        "font-display text-lg font-bold leading-tight text-fg",
    ),
    ("Friends.note", "a request's note", "text-sm text-fg-muted"),
    (
        "Friends.status",
        "a friend's presence in words",
        "text-sm font-bold",
    ),
    (
        "Friends.presence-ink",
        "presence words while offline",
        "text-fg-subtle",
    ),
    (
        "Friends.presence-ink.online",
        "presence words while online",
        "text-success",
    ),
    (
        "Friends.presence-ink.ingame",
        "presence words while in game",
        "text-info",
    ),
    (
        "Friends.presence-ink.away",
        "presence words while away",
        "text-warn",
    ),
    (
        "Friends.activity",
        "what a friend is doing",
        "text-sm text-fg-muted",
    ),
    (
        "Friends.invited",
        "a pending invite",
        "text-sm font-bold uppercase tracking-md rounded-control bg-well text-fg-muted",
    ),
    (
        "Inbox.root",
        "the mailbox's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Inbox.header",
        "the mailbox's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "Inbox.title",
        "the mailbox's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "Inbox.summary",
        "the count or capacity",
        "text-base font-semibold tabular-nums text-fg-muted",
    ),
    (
        "Inbox.letter",
        "an envelope card: plate, hover and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:brightness-110",
    ),
    (
        "Inbox.letter.unread",
        "an unread envelope: gold-edged",
        "inset-ring-regular inset-ring-gold-border",
    ),
    (
        "Inbox.letter.selected",
        "the open letter's envelope",
        "inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/40",
    ),
    (
        "Inbox.seal",
        "an envelope's seal",
        "clip-octagon bg-tile text-fg-muted",
    ),
    (
        "Inbox.seal.unread",
        "an unread envelope's seal: gold wax",
        "bg-linear-to-b from-gold-hi to-gold-fill text-gold-fill-fg shadow-glow-sm shadow-gold/40",
    ),
    (
        "Inbox.subject",
        "a letter's subject",
        "font-display text-lg font-bold leading-tight",
    ),
    (
        "Inbox.subject-ink",
        "a read letter's subject ink",
        "text-fg-muted",
    ),
    (
        "Inbox.subject-ink.unread",
        "an unread letter's subject ink",
        "text-fg",
    ),
    ("Inbox.sender", "a letter's sender", "text-sm text-fg-muted"),
    (
        "Inbox.date",
        "a letter's date",
        "text-xs tabular-nums text-fg-subtle",
    ),
    (
        "Inbox.reward-tag",
        "the rewards-waiting tag on an envelope",
        "text-xs font-bold uppercase tracking-md corner-cut bg-gold text-gold-fg",
    ),
    (
        "Inbox.letter-open",
        "the open letter: a parchment card",
        "corner-cut rounded-card bg-linear-to-b from-surface-raised to-surface surface-grain surface-filigree shadow-panel inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "Inbox.detail-subject",
        "the open letter's subject",
        "font-display text-3xl font-bold leading-tight text-fg",
    ),
    (
        "Inbox.body",
        "the open letter's body",
        "text-reading leading-normal text-fg",
    ),
    (
        "Inbox.attachments",
        "the attachments tray",
        "rounded-card bg-well shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Inbox.attachments-label",
        "the attachments heading",
        "font-display text-lg font-bold uppercase tracking-md text-gold",
    ),
    ("Inbox.attachment", "an attachment tile", ""),
    (
        "Inbox.attachment.spent",
        "an attachment tile once claimed or expired",
        "grayscale opacity-dim",
    ),
    (
        "Inbox.attachment-amount",
        "an attachment's amount",
        "font-display text-xl font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "Inbox.attachment-name",
        "an attachment's name",
        "text-sm font-semibold text-fg",
    ),
    (
        "Inbox.stamp",
        "the claimed stamp on a letter",
        "font-display text-lg font-bold uppercase tracking-md bg-success text-success-fg shadow-plate ring-thick ring-success/40 -rotate-8 corner-cut animate-stamp",
    ),
    (
        "Inbox.stamp.expired",
        "the expired stamp on a letter",
        "bg-danger text-danger-fg ring-danger/40",
    ),
    (
        "News.root",
        "the news hub's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "News.header",
        "the news hub's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "News.title",
        "the news hub's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "News.hero",
        "the hero banner: its frame, hover and motion",
        "corner-cut rounded-panel bg-stage text-stage-fg surface-bevel shadow-panel inset-ring-regular inset-ring-gold-border transition duration-control hover:brightness-110",
    ),
    (
        "News.hero-light",
        "the hero banner's radial light",
        "bg-radial from-accent/40 via-accent/10 to-transparent to-80%",
    ),
    (
        "News.hero-shade",
        "the shade under the hero's words",
        "bg-linear-to-r from-stage via-stage/70 to-transparent",
    ),
    (
        "News.emblem",
        "an article's stand-in emblem",
        "text-stage-fg opacity-soft",
    ),
    (
        "News.kind",
        "an article's kind ribbon",
        "text-xs font-bold uppercase tracking-md corner-cut bg-accent text-accent-fg",
    ),
    (
        "News.kind.hero",
        "the hero's kind ribbon",
        "text-sm bg-gold text-gold-fg shadow-glow-sm shadow-gold/40",
    ),
    ("News.pin", "the pinned mark", "text-gold"),
    (
        "News.date",
        "an article's date",
        "text-sm tabular-nums text-stage-muted",
    ),
    (
        "News.hero-title",
        "the hero's title",
        "font-display text-display-md @max-md/news-body:text-3xl font-bold uppercase leading-flat text-stage-fg text-shadow-lift",
    ),
    (
        "News.hero-summary",
        "the hero's summary",
        "text-lg text-stage-fg",
    ),
    (
        "News.article",
        "the open article",
        "corner-cut rounded-card bg-well shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "News.article-title",
        "the open article's title",
        "font-display text-2xl font-bold text-fg",
    ),
    (
        "News.body",
        "the open article's body",
        "text-reading leading-normal text-fg",
    ),
    (
        "News.card",
        "an article card: plate, hover and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:-translate-y-xxs hover:shadow-raise-hover",
    ),
    (
        "News.card.selected",
        "the open article's card",
        "inset-ring-regular inset-ring-accent",
    ),
    (
        "News.card-art",
        "an article card's picture window",
        "bg-stage bg-radial from-accent/30 to-stage",
    ),
    (
        "News.unread",
        "an unread light",
        "rounded-full bg-gold shadow-glow-sm shadow-gold/60",
    ),
    (
        "News.entry-title",
        "an article card's title",
        "font-display text-xl font-bold leading-tight text-fg",
    ),
    (
        "News.summary",
        "an article card's summary",
        "text-sm text-fg-muted",
    ),
    (
        "Profile.root",
        "the player card's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Profile.banner",
        "the player card's banner",
        "corner-cut rounded-panel bg-linear-to-b from-plate-hi to-plate-lo surface-bevel surface-brackets shadow-plate inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "Profile.banner-light",
        "the light behind the portrait",
        "bg-radial from-accent/30 via-accent/8 to-transparent to-70%",
    ),
    (
        "Profile.name",
        "the player's name",
        "font-display text-display-md @max-reflow/profile-body:text-3xl font-bold uppercase leading-flat text-fg text-shadow-lift",
    ),
    (
        "Profile.handle",
        "the player's handle",
        "text-base tabular-nums text-fg-muted",
    ),
    (
        "Profile.bio",
        "the player's bio",
        "text-reading leading-normal text-fg",
    ),
    (
        "Profile.rank-emblem",
        "the rank emblem",
        "clip-octagon bg-linear-to-b from-gold-hi via-gold to-gold-fill text-gold-fill-fg surface-bevel surface-lip shadow-glow-md shadow-gold/50 inset-ring-regular inset-ring-gold-hi",
    ),
    (
        "Profile.rank",
        "the rank's title",
        "font-display text-2xl font-bold uppercase tracking-md text-gold",
    ),
    (
        "Profile.rank-detail",
        "the line under the rank",
        "text-sm text-fg-muted",
    ),
    (
        "Profile.stat",
        "a stat tile and its motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong transition duration-control",
    ),
    ("Profile.stat-icon", "a stat's icon", "text-gold"),
    (
        "Profile.stat-label",
        "a stat's name",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "Profile.stat-value",
        "a stat's figure",
        "font-display text-display-md @max-reflow/profile-body:text-3xl font-bold tabular-nums leading-flat text-fg",
    ),
    (
        "Profile.stat-detail",
        "a stat's detail line",
        "text-xs text-fg-subtle",
    ),
    (
        "Profile.action-reason",
        "why an action is refused",
        "text-xs text-fg-muted",
    ),
    (
        "Profile.loading",
        "the loading message",
        "text-base text-fg-muted",
    ),
];
