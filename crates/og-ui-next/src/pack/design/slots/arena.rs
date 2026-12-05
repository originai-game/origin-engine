//! Arena: draft, lobby, player cards, ready, roster, round HUD, scoreboard, spectator, versus and vote.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "ArenaLobby.button-label",
        "a lobby button's label",
        "text-2xl font-bold uppercase",
    ),
    (
        "ArenaLobby.countdown",
        "the time before the match starts",
        "font-display text-display-2xl leading-none font-bold tabular-nums text-gold text-shadow-lift @max-reflow/lobby-body:text-display-md",
    ),
    (
        "ArenaLobby.countdown-label",
        "the countdown's caption",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "ArenaLobby.countdown-plate",
        "the countdown's plate",
        "py-2 px-6 rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel surface-brackets shadow-plate",
    ),
    (
        "ArenaLobby.detail",
        "the match's line",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "ArenaLobby.heading",
        "the lobby's heading",
        "font-display text-display-lg leading-none font-bold uppercase italic text-fg text-shadow-lift @max-reflow/lobby-body:text-display-sm",
    ),
    (
        "ArenaLobby.keycap",
        "a key cap's glyph",
        "text-xl leading-none",
    ),
    (
        "ArenaLobby.list",
        "the seats' scrolling edge fade",
        "mask-scroll-y",
    ),
    ("ArenaLobby.root", "the lobby's ground and ink", "text-fg"),
    (
        "ArenaLobby.team",
        "a team column's name",
        "font-display text-3xl leading-tight font-bold uppercase pb-1 truncate",
    ),
    (
        "ArenaLobby.team.a",
        "the first team's name",
        "text-team1 inset-shadow-underline inset-shadow-team1",
    ),
    (
        "ArenaLobby.team.b",
        "the second team's name",
        "text-team2 inset-shadow-underline inset-shadow-team2",
    ),
    ("ArenaLobby.team.none", "a roster without teams", ""),
    (
        "ArenaLobby.vs",
        "the VS between the team columns",
        "font-display text-display-lg leading-none font-bold italic text-gold text-shadow-lift @max-reflow/lobby-body:text-display-sm",
    ),
    (
        "ArenaPlayerCard.emblem",
        "the rank's hex emblem",
        "clip-hex bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "ArenaPlayerCard.emblem-icon",
        "the rank emblem's glyph",
        "text-gold-fg",
    ),
    (
        "ArenaPlayerCard.frame",
        "a player's seat card: a bevelled plate with a cut corner that lifts under the pointer",
        "min-h-xxl py-2 px-3 rounded-card corner-cut bg-linear-to-r from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-rim transition duration-control data-compact:py-3 data-compact:px-2",
    ),
    (
        "ArenaPlayerCard.frame.local",
        "the local player's card: washed and lit in the accent",
        "from-accent/30 to-plate-lo inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/50",
    ),
    (
        "ArenaPlayerCard.frame.open",
        "an empty seat: a dim searching plate that breathes",
        "bg-none bg-well/60 shadow-none inset-ring-border-muted animate-breathe",
    ),
    (
        "ArenaPlayerCard.light",
        "the ready light at a portrait's corner",
        "rounded-full ring-thick ring-bg transition duration-control",
    ),
    (
        "ArenaPlayerCard.light.declined",
        "a declined light",
        "bg-danger shadow-glow-sm shadow-danger",
    ),
    (
        "ArenaPlayerCard.light.offline",
        "an offline light",
        "bg-track",
    ),
    (
        "ArenaPlayerCard.light.ready",
        "a lit ready light",
        "bg-success shadow-glow-md shadow-success",
    ),
    (
        "ArenaPlayerCard.light.waiting",
        "a waiting light",
        "bg-fg-subtle",
    ),
    (
        "ArenaPlayerCard.name",
        "a player's name",
        "font-display text-2xl leading-tight font-bold text-fg text-shadow-soft",
    ),
    (
        "ArenaPlayerCard.portrait",
        "a portrait's rim, cut into an octagon",
        "p-1 clip-octagon bg-linear-to-b from-rim-strong to-rim-soft",
    ),
    (
        "ArenaPlayerCard.portrait-ground",
        "the ground behind a portrait",
        "clip-octagon bg-radial from-plate-hi to-well",
    ),
    (
        "ArenaPlayerCard.portrait-icon",
        "a player's fallback glyph",
        "text-fg",
    ),
    (
        "ArenaPlayerCard.portrait.a",
        "a first-team portrait's rim",
        "from-team1 to-team1/40 shadow-glow-sm shadow-team1/60",
    ),
    (
        "ArenaPlayerCard.portrait.b",
        "a second-team portrait's rim",
        "from-team2 to-team2/40 shadow-glow-sm shadow-team2/60",
    ),
    (
        "ArenaPlayerCard.portrait.none",
        "a portrait's rim without a side",
        "",
    ),
    (
        "ArenaPlayerCard.rank",
        "a player's rank",
        "text-sm leading-tight font-bold text-gold",
    ),
    (
        "ArenaPlayerCard.searching",
        "an empty seat's Searching word",
        "text-lg leading-tight font-semibold italic text-fg-muted animate-pulse",
    ),
    (
        "ArenaPlayerCard.searching-icon",
        "an empty seat's glyph",
        "text-fg-subtle opacity-muted",
    ),
    (
        "ArenaPlayerCard.state",
        "the ready state in words",
        "font-display text-lg leading-none font-bold uppercase italic",
    ),
    (
        "ArenaPlayerCard.state.declined",
        "Declined in words",
        "text-danger",
    ),
    (
        "ArenaPlayerCard.state.offline",
        "Disconnected in words",
        "text-fg-subtle",
    ),
    (
        "ArenaPlayerCard.state.ready",
        "Ready in words",
        "text-success text-shadow-soft",
    ),
    (
        "ArenaPlayerCard.state.waiting",
        "Not ready or Waiting in words",
        "text-fg-muted",
    ),
    (
        "ArenaPlayerCard.tag",
        "a Host or You tag",
        "py-0.5 px-1.5 rounded-control text-xs leading-none font-bold uppercase",
    ),
    (
        "ArenaPlayerCard.tag.host",
        "the Host tag",
        "bg-gold/20 text-gold inset-ring-hairline inset-ring-gold/60",
    ),
    (
        "ArenaPlayerCard.tag.you",
        "the You tag",
        "bg-accent text-accent-fill-fg",
    ),
    (
        "ArenaRoundHud.bar",
        "a team's bar",
        "rounded-capsule shadow-glow-sm",
    ),
    (
        "ArenaRoundHud.bar-a",
        "the first team's bar ink",
        "bg-team1 shadow-team1",
    ),
    (
        "ArenaRoundHud.bar-b",
        "the second team's bar ink",
        "bg-team2 shadow-team2",
    ),
    (
        "ArenaRoundHud.detail",
        "the outcome's detail",
        "text-sm font-bold tracking-kicker uppercase",
    ),
    (
        "ArenaRoundHud.name",
        "a team's name",
        "text-lg leading-tight font-bold uppercase text-stage-fg text-shadow-tag group-data-compact/round-hud:text-sm",
    ),
    (
        "ArenaRoundHud.outcome",
        "the round outcome; data-lost: and data-draw: by result",
        "font-display text-8xl @max-reflow/round-hud-body:text-5xl leading-none font-bold italic uppercase tracking-xs text-gold bg-linear-to-b from-gold-hi to-gold bg-clip-text text-shadow-tag data-lost:text-danger data-lost:from-danger-hi data-lost:to-danger data-draw:text-fg data-draw:from-fg data-draw:to-fg-muted",
    ),
    (
        "ArenaRoundHud.outcome-plate",
        "the round outcome's stamp",
        "animate-stamp",
    ),
    (
        "ArenaRoundHud.round",
        "the round and how many",
        "font-display text-2xl leading-tight font-bold uppercase text-fg text-shadow-tag group-data-compact/round-hud:text-base",
    ),
    ("ArenaRoundHud.root", "the round readout's ink", "text-fg"),
    (
        "ArenaRoundHud.score",
        "a team's score",
        "font-display text-display-2xl leading-none font-bold italic tabular-nums text-shadow-lift @max-reflow/round-hud-body:text-display-sm group-data-compact/round-hud:text-display-sm",
    ),
    (
        "ArenaRoundHud.score-a",
        "the first team's score ink",
        "text-team1",
    ),
    (
        "ArenaRoundHud.score-b",
        "the second team's score ink",
        "text-team2",
    ),
    (
        "ArenaRoundHud.you",
        "the tag marking the player's team",
        "text-sm leading-normal font-bold uppercase text-hud-accent-fg rounded-control bg-hud-accent",
    ),
    (
        "ArenaScoreboard.band",
        "a team's band",
        "p-2 rounded-card corner-cut surface-bevel shadow-panel",
    ),
    (
        "ArenaScoreboard.band-head",
        "a band's head: the team score and name",
        "pb-2 px-2",
    ),
    (
        "ArenaScoreboard.band-head.a",
        "the first team's head ink",
        "text-team1 inset-shadow-underline inset-shadow-team1",
    ),
    (
        "ArenaScoreboard.band-head.b",
        "the second team's head ink",
        "text-team2 inset-shadow-underline inset-shadow-team2",
    ),
    (
        "ArenaScoreboard.band.a",
        "the first team's band",
        "bg-linear-to-r from-team1/30 via-plate-lo to-plate-lo",
    ),
    (
        "ArenaScoreboard.band.b",
        "the second team's band",
        "bg-linear-to-r from-team2/30 via-plate-lo to-plate-lo",
    ),
    (
        "ArenaScoreboard.caption",
        "a column's head (K, D, A, Score)",
        "text-base font-bold text-fg-muted",
    ),
    (
        "ArenaScoreboard.heading",
        "the scoreboard's heading",
        "font-display text-display-sm leading-tight font-bold uppercase text-fg text-shadow-lift",
    ),
    (
        "ArenaScoreboard.list",
        "the bands' scrolling edge fade",
        "mask-scroll-y",
    ),
    (
        "ArenaScoreboard.name",
        "a player's name",
        "font-display text-2xl leading-tight font-bold text-fg",
    ),
    (
        "ArenaScoreboard.portrait",
        "a player's portrait",
        "clip-octagon bg-radial from-plate-hi to-well",
    ),
    (
        "ArenaScoreboard.portrait-icon",
        "a player's fallback glyph",
        "text-fg",
    ),
    (
        "ArenaScoreboard.portrait.a",
        "a first-team portrait",
        "from-team1/50",
    ),
    (
        "ArenaScoreboard.portrait.b",
        "a second-team portrait",
        "from-team2/50",
    ),
    ("ArenaScoreboard.root", "the scoreboard's ink", "text-fg"),
    (
        "ArenaScoreboard.row",
        "a player's strip",
        "py-1 px-2 rounded-control bg-plate-lo/70 inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "ArenaScoreboard.row.local",
        "the local player's strip: washed and lit in the accent",
        "bg-linear-to-r from-accent/35 to-accent/5 inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/50",
    ),
    (
        "ArenaScoreboard.row.out",
        "a disconnected player's strip: solid but greyed and darkened",
        "grayscale brightness-70",
    ),
    (
        "ArenaScoreboard.score",
        "a player's score",
        "font-display text-3xl leading-none font-bold tabular-nums text-gold",
    ),
    (
        "ArenaScoreboard.stat",
        "a kill, death or assist count",
        "font-display text-3xl leading-none font-bold tabular-nums text-fg",
    ),
    (
        "ArenaScoreboard.stat.deaths",
        "a death count",
        "text-fg-muted",
    ),
    (
        "ArenaScoreboard.tag",
        "a You or Disconnected tag",
        "text-xs leading-tight font-bold uppercase",
    ),
    (
        "ArenaScoreboard.tag.out",
        "the Disconnected tag",
        "text-danger",
    ),
    ("ArenaScoreboard.tag.you", "the You tag", "text-accent-ink"),
    (
        "ArenaScoreboard.team",
        "a team's name",
        "font-display text-2xl leading-tight font-bold uppercase",
    ),
    (
        "ArenaScoreboard.team-score",
        "a team's score",
        "font-display text-display-xl leading-none font-bold italic tabular-nums text-shadow-lift",
    ),
];
