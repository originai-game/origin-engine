//! Players and services: the lobby, player cards, the scoreboard, chat, friends, the inbox, news and the profile.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Lobby.countdown",
        "the time before the match starts",
        "@Type.figure text-3xl",
    ),
    (
        "Lobby.countdown-label",
        "the countdown's caption",
        "@Type.kicker text-fg-muted",
    ),
    ("Lobby.team", "a team column's name", "@Type.label text-lg"),
    ("Lobby.team.a", "the first team's name", "text-team1"),
    ("Lobby.team.b", "the second team's name", "text-team2"),
    (
        "Lobby.vs",
        "the VS crest between the team columns",
        "@Type.title text-2xl text-accent-ink",
    ),
    (
        "PlayerCard.frame",
        "a player's seat card: a bevelled plate with a cut corner that lifts under the pointer",
        "@Surface.plate min-h-xl py-2 ps-2 pe-4 transition duration-control data-compact:py-3 data-compact:px-2",
    ),
    (
        "PlayerCard.frame.local",
        "the local player's card: washed and lit in the accent",
        "@Surface.row.selected bg-layer-2",
    ),
    (
        "PlayerCard.frame.open",
        "an empty seat: a dim searching plate that breathes",
        "bg-none @Surface.well inset-ring-0",
    ),
    (
        "PlayerCard.name",
        "a player's name",
        "@Type.label text-xl text-fg",
    ),
    (
        "PlayerCard.portrait",
        "a portrait's rim, cut into an octagon",
        "@Surface.slot",
    ),
    (
        "PlayerCard.portrait.a",
        "a first-team portrait's rim",
        "border-gradient-[linear-gradient(180deg,var(--color-team1),var(--color-border-muted))]",
    ),
    (
        "PlayerCard.portrait.b",
        "a second-team portrait's rim",
        "border-gradient-[linear-gradient(180deg,var(--color-team2),var(--color-border-muted))]",
    ),
    (
        "PlayerCard.portrait.none",
        "a portrait's rim without a side",
        "",
    ),
    (
        "PlayerCard.rank",
        "a player's rank",
        "@Type.kicker text-fg-muted",
    ),
    (
        "PlayerCard.searching",
        "an empty seat's Searching word",
        "@Type.label text-base text-fg-subtle animate-pulse",
    ),
    (
        "PlayerCard.searching-icon",
        "an empty seat's glyph",
        "text-fg-subtle opacity-muted",
    ),
    (
        "PlayerCard.state",
        "the ready state in words",
        "@Type.label text-base",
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
    ("PlayerCard.state.ready", "Ready in words", "text-fg"),
    (
        "PlayerCard.state.waiting",
        "Not ready or Waiting in words",
        "text-fg-muted",
    ),
    (
        "Scoreboard.band-head",
        "a band's head: the team score and name",
        "px-2 py-1.5 rounded-control",
    ),
    (
        "Scoreboard.band-head.a",
        "the first team's head ink",
        "bg-linear-to-r from-team1/25 to-transparent",
    ),
    (
        "Scoreboard.band-head.b",
        "the second team's head ink",
        "bg-linear-to-r from-team2/25 to-transparent",
    ),
    (
        "Scoreboard.caption",
        "a column's head (K, D, A, Score)",
        "@Type.kicker text-fg-muted",
    ),
    (
        "Scoreboard.name",
        "a player's name",
        "@Type.label text-lg text-fg",
    ),
    (
        "Scoreboard.portrait",
        "a player's portrait",
        "@Surface.slot",
    ),
    (
        "Scoreboard.portrait.a",
        "a first-team portrait",
        "border-gradient-[linear-gradient(180deg,var(--color-team1),var(--color-border-muted))]",
    ),
    (
        "Scoreboard.portrait.b",
        "a second-team portrait",
        "border-gradient-[linear-gradient(180deg,var(--color-team2),var(--color-border-muted))]",
    ),
    (
        "Scoreboard.row",
        "a player's strip",
        "@Surface.row px-2 py-1",
    ),
    (
        "Scoreboard.row.local",
        "the local player's strip: washed and lit in the accent",
        "@Surface.row.selected",
    ),
    (
        "Scoreboard.row.out",
        "a disconnected player's strip: solid but greyed and darkened",
        "grayscale opacity-muted",
    ),
    (
        "Scoreboard.score",
        "a player's score",
        "@Type.figure text-xl",
    ),
    (
        "Scoreboard.stat",
        "a kill, death or assist count",
        "@Type.figure text-xl",
    ),
    ("Scoreboard.stat.deaths", "a death count", "text-fg-muted"),
    (
        "Scoreboard.tag",
        "a You or Disconnected tag",
        "@Type.kicker",
    ),
    ("Scoreboard.tag.out", "the Disconnected tag", "text-danger"),
    ("Scoreboard.tag.you", "the You tag", "text-accent-ink"),
    ("Scoreboard.team", "a team's name", "@Type.label text-lg"),
    (
        "Scoreboard.team-score",
        "a team's score",
        "@Type.figure text-title",
    ),
    (
        "Chat.channel",
        "a channel tab's name",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "Chat.channel.stage",
        "a line's channel tag in an overlay chat, over the scene",
        "text-stage-muted",
    ),
    (
        "Chat.log",
        "the dark well the messages scroll in",
        "@Surface.well",
    ),
    (
        "Chat.author",
        "a sender's name",
        "@Type.label text-base text-info",
    ),
    (
        "Chat.author.own",
        "the player's own name",
        "text-accent-ink",
    ),
    (
        "Chat.author.stage",
        "a sender's name in an overlay chat, over the scene",
        "text-stage-info",
    ),
    (
        "Chat.author.stage-own",
        "the player's own name in an overlay chat, over the scene",
        "text-accent",
    ),
    (
        "Chat.time",
        "a message's time",
        "text-xs tabular-nums text-fg-subtle",
    ),
    (
        "Chat.time.stage",
        "a line's time in an overlay chat, over the scene",
        "text-stage-muted",
    ),
    (
        "Chat.system",
        "a system line: a centred banner",
        "@Type.kicker text-fg-muted leading-normal",
    ),
    (
        "Chat.system.stage",
        "a system line in an overlay chat, over the scene",
        "text-stage-muted",
    ),
    (
        "Chat.notice",
        "the notice strip over the field",
        "@Type.kicker text-warn",
    ),
    (
        "Friends.level",
        "a friend's level on the portrait's foot",
        "@Surface.tag @Type.figure text-xs",
    ),
    ("Friends.name", "a name", "@Type.label text-lg text-fg"),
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
        "@Type.kicker text-fg-muted",
    ),
    (
        "Inbox.seal",
        "an envelope's seal",
        "@Surface.mark opacity-0",
    ),
    (
        "Inbox.seal.unread",
        "an unread envelope's seal: gold wax",
        "opacity-100",
    ),
    ("Inbox.subject", "a letter's subject", "@Type.label text-lg"),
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
    (
        "Inbox.sender",
        "a letter's sender",
        "@Type.kicker text-fg-muted",
    ),
    (
        "Inbox.date",
        "a letter's date",
        "text-xs tabular-nums text-fg-muted",
    ),
    (
        "Inbox.detail-subject",
        "the open letter's subject",
        "@Type.label text-2xl text-fg",
    ),
    (
        "Inbox.body",
        "the open letter's body",
        "text-reading leading-normal text-fg",
    ),
    (
        "Inbox.attachment-amount",
        "an attachment's amount",
        "@Type.figure text-base @Type.stage",
    ),
    (
        "Inbox.attachment-name",
        "an attachment's name",
        "text-sm text-fg-muted",
    ),
    (
        "Inbox.stamp",
        "the claimed stamp on a letter",
        "@Type.kicker text-success",
    ),
    (
        "Inbox.stamp.expired",
        "the expired stamp on a letter",
        "text-danger",
    ),
    (
        "News.hero",
        "the hero banner: its frame, hover and motion",
        "@Surface.plate transition duration-control hover:brightness-110",
    ),
    (
        "News.hero-light",
        "the hero banner's radial light",
        "bg-radial from-accent/30 via-accent/8 to-transparent to-80%",
    ),
    (
        "News.hero-shade",
        "the shade under the hero's words",
        "bg-linear-to-t from-layer-2 via-layer-2/80 to-transparent",
    ),
    (
        "News.emblem",
        "an article's stand-in emblem",
        "text-fg opacity-soft",
    ),
    (
        "News.hero-title",
        "the hero's title",
        "@Type.label text-3xl text-fg text-shadow-lift",
    ),
    (
        "News.hero-summary",
        "the hero's summary",
        "text-base text-fg-muted",
    ),
    (
        "News.article-title",
        "the open article's title",
        "@Type.label text-2xl text-fg",
    ),
    (
        "News.body",
        "the open article's body",
        "text-reading leading-normal text-fg",
    ),
    ("News.unread", "an unread light", "@Surface.mark opacity-0"),
    (
        "News.entry-title",
        "an article card's title",
        "@Type.label text-lg text-fg",
    ),
    (
        "Profile.bio",
        "the player's bio",
        "text-base leading-normal text-fg-muted",
    ),
    (
        "Profile.rank",
        "the rank's title",
        "@Type.label text-xl text-fg",
    ),
    ("Profile.stat-label", "a stat's name", "text-base text-fg"),
    (
        "Profile.stat-value",
        "a stat's figure",
        "@Type.figure text-2xl",
    ),
    (
        "Profile.stat-detail",
        "a stat's detail line",
        "text-xs text-fg-muted",
    ),
    (
        "Profile.action-reason",
        "why an action is refused",
        "text-sm text-fg-muted",
    ),
    (
        "Profile.loading",
        "the loading message",
        "@Type.kicker text-fg-muted",
    ),
    (
        "PlayerCard.portrait.open",
        "an open seat's portrait: no socket, the well shows through",
        "border-0 bg-transparent shadow-none",
    ),
    (
        "PlayerCard.host-icon",
        "the crown on the host's emblem",
        "text-accent-fg",
    ),
    (
        "PlayerCard.mark",
        "the ready mark: a diamond, gilt once the player is ready",
        "@Surface.mark",
    ),
    (
        "PlayerCard.mark.ready",
        "the mark of a ready player: gilt",
        "@Surface.mark.gilt",
    ),
    (
        "PlayerCard.mark.waiting",
        "the mark of a player not ready yet: unlit",
        "bg-fg-subtle",
    ),
    (
        "PlayerCard.mark.declined",
        "the mark of a player who declined",
        "bg-danger",
    ),
    (
        "PlayerCard.mark.offline",
        "the mark of a player who left: dark",
        "bg-track",
    ),
    (
        "Lobby.team-mark",
        "the diamond before a team's name, in its colour",
        "@Surface.mark",
    ),
    ("Lobby.team-mark.a", "the first team's diamond", "bg-team1"),
    ("Lobby.team-mark.b", "the second team's diamond", "bg-team2"),
    (
        "Lobby.team-count",
        "a team's taken seats over its seats",
        "@Type.figure text-base text-fg-muted",
    ),
    (
        "Lobby.vs-mark",
        "the accent diamonds round the VS between the columns",
        "@Surface.mark bg-accent shadow-glow-sm",
    ),
    (
        "Lobby.ready-count",
        "the foot band's count of ready players",
        "@Type.label text-base text-fg-muted",
    ),
    (
        "Scoreboard.team.a",
        "the first team's name, in its colour",
        "text-team1",
    ),
    (
        "Scoreboard.team.b",
        "the second team's name, in its colour",
        "text-team2",
    ),
    (
        "Scoreboard.team-mark",
        "the diamond before a team's name",
        "@Surface.mark",
    ),
    (
        "Scoreboard.team-mark.a",
        "the first team's diamond",
        "bg-team1",
    ),
    (
        "Scoreboard.team-mark.b",
        "the second team's diamond",
        "bg-team2",
    ),
    (
        "Scoreboard.place",
        "a row's place in its team",
        "@Type.figure text-base text-fg-muted",
    ),
    (
        "Scoreboard.score.mvp",
        "the match's best player's score: gold",
        "text-accent-ink",
    ),
    (
        "Scoreboard.team-score.a",
        "the first team's score on the band, in its colour",
        "text-team1",
    ),
    (
        "Scoreboard.team-score.b",
        "the second team's score on the band, in its colour",
        "text-team2",
    ),
    (
        "Scoreboard.versus-mark",
        "the steel diamond between the two team scores",
        "@Surface.mark bg-border",
    ),
    (
        "Friends.section-count",
        "how many friends a section holds, after its kicker",
        "@Type.figure text-xs text-fg-muted",
    ),
    (
        "Friends.row",
        "a friend or a request as a list row",
        "@Surface.row px-2 py-1.5 hover:bg-hover",
    ),
    (
        "Friends.row.selected",
        "the chosen friend's row: the selection bar",
        "@Surface.row.selected",
    ),
    (
        "Friends.row.away",
        "an away or offline friend's row: dimmed",
        "opacity-muted",
    ),
    (
        "Friends.portrait",
        "a friend's portrait socket",
        "@Surface.slot text-fg-muted",
    ),
    (
        "Friends.mark",
        "the presence mark before its word: a diamond in presence's colour",
        "@Surface.mark bg-fg-subtle",
    ),
    (
        "Friends.mark.online",
        "the mark of a friend online",
        "bg-success",
    ),
    (
        "Friends.mark.ingame",
        "the mark of a friend in a game",
        "bg-info",
    ),
    ("Friends.mark.away", "the mark of a friend away", "bg-warn"),
    (
        "Friends.mark.offline",
        "the mark of a friend offline",
        "bg-fg-subtle",
    ),
    (
        "Chat.line",
        "one line of the log: time, channel, sender and words in one paragraph",
        "text-base leading-normal text-fg",
    ),
    (
        "Inbox.row",
        "a letter as a list row",
        "@Surface.row px-2 py-2 hover:bg-hover",
    ),
    (
        "Inbox.row.selected",
        "the open letter's row: the selection bar",
        "@Surface.row.selected",
    ),
    (
        "Inbox.socket",
        "a small socket on a letter's row for each reward it carries, rimmed in the reward's rarity",
        "@Surface.slot rounded-sm border-thin",
    ),
    (
        "Inbox.state",
        "a letter's reward state in a word",
        "@Type.kicker",
    ),
    (
        "Inbox.state.ready",
        "rewards waiting to be claimed",
        "text-accent-ink",
    ),
    (
        "Inbox.state.claimed",
        "rewards already claimed",
        "text-fg-muted",
    ),
    (
        "Inbox.state.expired",
        "rewards no longer to be had",
        "text-danger",
    ),
    (
        "Inbox.detail-sender",
        "the open letter's sender and date over its subject",
        "@Type.kicker text-fg-muted",
    ),
    (
        "Inbox.stamp-mark",
        "the diamond before Claimed",
        "@Surface.mark bg-success",
    ),
    (
        "Inbox.stamp-mark.expired",
        "the diamond before Attachments expired",
        "bg-danger",
    ),
    (
        "News.pip",
        "a page pip on the featured plate: one per article",
        "@Surface.track",
    ),
    (
        "News.pip.on",
        "the open article's pip: lit",
        "@Surface.fill",
    ),
    (
        "News.row",
        "an article as a list row beside the featured plate",
        "@Surface.row px-2 py-1.5 hover:bg-hover",
    ),
    (
        "News.row.selected",
        "the open article's row: the selection bar",
        "@Surface.row.selected",
    ),
    (
        "News.unread.on",
        "the unread diamond of an article not read yet",
        "opacity-100",
    ),
    ("Profile.portrait", "the portrait's socket", "@Surface.slot"),
    (
        "Profile.portrait.gold",
        "the socket of a gold frame",
        "@Surface.slot.selected",
    ),
    (
        "Profile.portrait.epic",
        "the socket of an epic frame",
        "@Surface.rim.epic",
    ),
    (
        "Profile.portrait.legendary",
        "the socket of a legendary frame",
        "@Surface.rim.legendary",
    ),
    (
        "Profile.portrait.mythic",
        "the socket of a mythic frame",
        "@Surface.rim.mythic",
    ),
    (
        "Profile.level",
        "the level on a tab at the portrait's foot",
        "@Surface.tag @Type.figure text-base",
    ),
    (
        "Profile.mark",
        "the presence mark before its word",
        "@Surface.mark bg-fg-subtle",
    ),
    (
        "Profile.mark.online",
        "the mark of a player online",
        "bg-success",
    ),
    ("Profile.mark.away", "the mark of a player away", "bg-warn"),
    (
        "Profile.mark.busy",
        "the mark of a player busy",
        "bg-danger",
    ),
    (
        "Profile.mark.offline",
        "the mark of a player offline",
        "bg-fg-subtle",
    ),
    ("Profile.presence-ink", "presence's colour", "text-fg-muted"),
    (
        "Profile.presence-ink.online",
        "online's colour",
        "text-success",
    ),
    ("Profile.presence-ink.away", "away's colour", "text-warn"),
    ("Profile.presence-ink.busy", "busy's colour", "text-danger"),
    (
        "Profile.rank-icon",
        "the rank's icon on its gilt emblem",
        "text-accent-fg",
    ),
    (
        "News.hero-foot",
        "the featured plate's words under its picture, on the shade the picture fades into",
        "bg-layer-2",
    ),
    (
        "Chat.log.stage",
        "the log over the scene: no well, a scrim that fades into it",
        "bg-transparent shadow-none rounded-none @Surface.scrim",
    ),
    (
        "Chat.line.stage",
        "a line over the scene: stage type",
        "@Type.stage",
    ),
    (
        "Chat.notice.stage",
        "the notice over the scene",
        "@Type.stage text-stage-warn",
    ),
];
