//! Arena: draft, lobby, ready, roster, round HUD, scoreboard, spectator, versus and vote.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "ArenaDraft.keycap",
        "a key cap's glyph",
        "text-xl leading-none",
    ),
    (
        "ArenaDraft.confirm",
        "the confirm button's label type",
        "text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    (
        "ArenaDraft.portrait-icon.banned",
        "a banned slot's glyph",
        "text-fg-muted opacity-dim",
    ),
    ("ArenaDraft.portrait-icon.open", "a slot's glyph", "text-fg"),
    (
        "ArenaDraft.portrait-image.banned",
        "a banned slot's picture",
        "opacity-dim",
    ),
    (
        "ArenaDraft.ban-mark",
        "the cross over a banned slot",
        "text-danger",
    ),
    ("ArenaDraft.ink.a", "the first team's ink", "text-team1"),
    ("ArenaDraft.ink.b", "the second team's ink", "text-team2"),
    (
        "ArenaDraft.rule.a",
        "the first team's heading rule",
        "inset-shadow-underline inset-shadow-team1",
    ),
    (
        "ArenaDraft.rule.b",
        "the second team's heading rule",
        "inset-shadow-underline inset-shadow-team2",
    ),
    (
        "ArenaDraft.edge.a",
        "the first team's active pick edge",
        "border-s-thick border-team1",
    ),
    (
        "ArenaDraft.edge.b",
        "the second team's active pick edge",
        "border-s-thick border-team2",
    ),
    (
        "ArenaDraft.team",
        "a team's name",
        "text-lg leading-tight font-bold tracking-sm uppercase",
    ),
    (
        "ArenaDraft.section",
        "the bans or picks heading",
        "text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaDraft.ban-name",
        "a banned character's name",
        "text-caption leading-tight text-fg-muted",
    ),
    (
        "ArenaDraft.pick-name",
        "a pick's name",
        "text-reading leading-tight font-bold",
    ),
    (
        "ArenaDraft.pick-name.open",
        "an open pick's ink",
        "text-fg-muted",
    ),
    (
        "ArenaDraft.pick-name.chosen",
        "a chosen pick's ink",
        "text-fg",
    ),
    (
        "ArenaDraft.player",
        "a pick's player",
        "text-caption text-fg-muted",
    ),
    (
        "ArenaDraft.heading",
        "the draft's heading",
        "text-title leading-tight font-bold tracking-sm uppercase text-fg",
    ),
    (
        "ArenaDraft.turn",
        "whose turn it is",
        "text-caption font-semibold text-fg",
    ),
    (
        "ArenaDraft.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "ArenaDraft.confirm-label",
        "the confirm button's label",
        "text-caption font-bold tracking-label uppercase",
    ),
    (
        "ArenaLobby.button",
        "a lobby button's label type",
        "text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    (
        "ArenaLobby.keycap",
        "a key cap's glyph",
        "text-xl leading-none",
    ),
    (
        "ArenaLobby.heading",
        "the lobby's heading",
        "text-title leading-tight font-bold uppercase tracking-sm text-fg",
    ),
    (
        "ArenaLobby.detail",
        "the lobby's detail",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "ArenaLobby.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "ArenaLobby.portrait.open",
        "an open seat's portrait",
        "opacity-dim",
    ),
    (
        "ArenaLobby.portrait-ground",
        "a seat portrait's ground",
        "rounded-card bg-well",
    ),
    (
        "ArenaLobby.portrait-icon.open",
        "an open seat's glyph",
        "text-fg-muted",
    ),
    (
        "ArenaLobby.portrait-icon.taken",
        "a taken seat's glyph",
        "text-fg",
    ),
    (
        "ArenaLobby.name",
        "a seat's name",
        "text-reading leading-tight font-bold",
    ),
    (
        "ArenaLobby.name.open",
        "an open seat's name ink",
        "text-fg-muted",
    ),
    (
        "ArenaLobby.name.taken",
        "a taken seat's name ink",
        "text-fg",
    ),
    (
        "ArenaLobby.state",
        "a seat's ready state",
        "text-caption font-bold tracking-label uppercase",
    ),
    (
        "ArenaLobby.state.ready",
        "a ready seat's state ink",
        "text-success",
    ),
    (
        "ArenaLobby.state.waiting",
        "a seat not ready yet",
        "text-fg-muted",
    ),
    (
        "ArenaLobby.button-label",
        "a lobby button's label",
        "text-caption font-bold tracking-label uppercase",
    ),
    (
        "ArenaReady.button",
        "a ready-check button's label type",
        "text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    ("ArenaReady.root", "the ready check's ink", "text-fg"),
    (
        "ArenaReady.heading",
        "the ready check's heading",
        "text-title @max-reflow/ready-body:text-base leading-tight font-bold uppercase tracking-sm text-fg",
    ),
    (
        "ArenaReady.detail",
        "the ready check's detail",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "ArenaReady.time",
        "the time left",
        "text-7xl @max-reflow/ready-body:text-4xl leading-none font-bold tabular-nums text-gold",
    ),
    (
        "ArenaReady.closed",
        "the closed caption",
        "text-caption font-bold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaReady.row",
        "a player's row; data-ready: and data-declined: by answer",
        "data-ready:border-l-thick data-ready:border-success data-declined:border-l-thick data-declined:border-danger",
    ),
    (
        "ArenaReady.name",
        "a player's name; data-offline: is offline",
        "text-reading font-semibold text-fg data-offline:text-fg-muted",
    ),
    (
        "ArenaReady.state",
        "a player's answer",
        "text-caption leading-snug font-bold tracking-label uppercase text-fg-muted data-ready:text-success data-declined:text-danger",
    ),
    (
        "ArenaReady.note",
        "the loading or empty note",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "ArenaRoster.heading",
        "the roster's heading",
        "text-title @max-reflow/roster-body:text-base leading-tight font-bold uppercase tracking-sm text-fg",
    ),
    (
        "ArenaRoster.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "ArenaRoster.card",
        "a character card",
        "transition duration-control hover:bg-surface-hover",
    ),
    (
        "ArenaRoster.card.disabled",
        "a locked or taken card's ink",
        "text-fg-muted",
    ),
    ("ArenaRoster.card.open", "a card's ink", "text-fg"),
    (
        "ArenaRoster.icon.disabled",
        "a locked or taken character's glyph",
        "text-fg-muted",
    ),
    ("ArenaRoster.icon.open", "a character's glyph", "text-fg"),
    (
        "ArenaRoster.image.disabled",
        "a locked or taken character's picture",
        "opacity-dim",
    ),
    (
        "ArenaRoster.slot",
        "a player's slot tag on a card",
        "text-xs leading-normal font-bold",
    ),
    (
        "ArenaRoster.name",
        "a character's name",
        "text-reading leading-tight font-bold text-inherit",
    ),
    (
        "ArenaRoster.chosen",
        "the chosen character's name",
        "text-3xl @max-reflow/roster-body:text-xl leading-tight font-bold uppercase text-fg group-data-compact/roster:text-xl",
    ),
    (
        "ArenaRoster.role",
        "the chosen character's role",
        "text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaRoundHud.name",
        "a team's name",
        "text-2xs leading-tight font-bold uppercase tracking-label text-fg-muted text-shadow-tag",
    ),
    (
        "ArenaRoundHud.score",
        "a team's score",
        "font-display text-display-md leading-none font-bold italic tabular-nums text-shadow-tag @max-reflow/round-hud-body:text-2xl group-data-compact/round-hud:text-2xl",
    ),
    (
        "ArenaRoundHud.you",
        "the tag marking the player's team",
        "text-2xs leading-normal font-bold tracking-label uppercase text-hud-accent-fg rounded-control bg-hud-accent",
    ),
    (
        "ArenaRoundHud.bar",
        "a team's bar",
        "rounded-capsule shadow-glow-sm",
    ),
    ("ArenaRoundHud.root", "the round readout's ink", "text-fg"),
    (
        "ArenaRoundHud.score-a",
        "the first team's score ink",
        "text-team1",
    ),
    (
        "ArenaRoundHud.bar-a",
        "the first team's bar ink",
        "bg-team1 shadow-team1",
    ),
    (
        "ArenaRoundHud.score-b",
        "the second team's score ink",
        "text-team2",
    ),
    (
        "ArenaRoundHud.bar-b",
        "the second team's bar ink",
        "bg-team2 shadow-team2",
    ),
    (
        "ArenaRoundHud.outcome-plate",
        "the round outcome's stamp",
        "animate-stamp",
    ),
    (
        "ArenaRoundHud.outcome",
        "the round outcome; data-lost: and data-draw: by result",
        "font-display text-8xl @max-reflow/round-hud-body:text-5xl leading-none font-bold italic uppercase tracking-xs text-gold bg-linear-to-b from-gold-hi to-gold bg-clip-text text-shadow-tag data-lost:text-danger data-lost:from-danger-hi data-lost:to-danger data-draw:text-fg data-draw:from-fg data-draw:to-fg-muted",
    ),
    (
        "ArenaRoundHud.detail",
        "the outcome's detail",
        "text-sm font-bold tracking-kicker uppercase",
    ),
    (
        "ArenaScoreboard.caption",
        "a column's caption",
        "text-xs font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaScoreboard.stat",
        "a stat cell",
        "text-sm font-bold tabular-nums",
    ),
    (
        "ArenaScoreboard.ink.a",
        "the first team's ink",
        "text-team1",
    ),
    (
        "ArenaScoreboard.ink.b",
        "the second team's ink",
        "text-team2",
    ),
    (
        "ArenaScoreboard.rule.a",
        "the first team's heading rule",
        "inset-shadow-underline inset-shadow-team1",
    ),
    (
        "ArenaScoreboard.rule.b",
        "the second team's heading rule",
        "inset-shadow-underline inset-shadow-team2",
    ),
    (
        "ArenaScoreboard.edge.a",
        "the first team's local row edge",
        "border-s-thick border-team1",
    ),
    (
        "ArenaScoreboard.edge.b",
        "the second team's local row edge",
        "border-s-thick border-team2",
    ),
    (
        "ArenaScoreboard.team",
        "a team's name",
        "text-base leading-tight font-bold tracking-sm uppercase text-fg",
    ),
    (
        "ArenaScoreboard.team-score",
        "a team's score",
        "font-display text-display-sm leading-none font-bold italic tabular-nums",
    ),
    (
        "ArenaScoreboard.name",
        "a player's name",
        "text-sm font-semibold text-inherit",
    ),
    (
        "ArenaScoreboard.score",
        "a player's score",
        "text-base font-bold tabular-nums",
    ),
    (
        "ArenaScoreboard.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "ArenaSpectator.button",
        "a spectator button's label type",
        "text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    (
        "ArenaSpectator.heading",
        "the spectator's heading",
        "text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaSpectator.detail",
        "the spectator's detail",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "ArenaSpectator.target",
        "the followed player's name",
        "text-title @max-reflow/spectator-body:text-base group-data-compact/spectator:text-base leading-tight font-bold uppercase tracking-sm text-fg",
    ),
    (
        "ArenaSpectator.player",
        "a player to follow, under the pointer",
        "hover:bg-surface-hover",
    ),
    (
        "ArenaSpectator.player-state",
        "a player's disabled state",
        "disabled:text-fg-muted transition duration-control",
    ),
    (
        "ArenaSpectator.name",
        "a player's name",
        "text-reading leading-tight font-bold text-fg",
    ),
    (
        "ArenaSpectator.team",
        "a player's team",
        "text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaSpectator.player-detail",
        "a player's detail",
        "text-caption text-fg-muted",
    ),
    (
        "ArenaSpectator.current",
        "the followed caption",
        "text-caption text-fg-muted",
    ),
    (
        "ArenaSpectator.note",
        "the loading or empty note",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "ArenaVersus.name",
        "a fighter's name",
        "text-lg leading-tight font-bold text-fg",
    ),
    (
        "ArenaVersus.caption",
        "a fighter's caption",
        "text-caption leading-snug font-semibold text-fg-muted",
    ),
    ("ArenaVersus.ink.a", "the first team's ink", "text-team1"),
    ("ArenaVersus.ink.b", "the second team's ink", "text-team2"),
    (
        "ArenaVersus.rule.a",
        "the first team's heading glow",
        "inset-shadow-underline inset-shadow-team1",
    ),
    (
        "ArenaVersus.rule.b",
        "the second team's heading glow",
        "inset-shadow-underline inset-shadow-team2",
    ),
    (
        "ArenaVersus.row.a",
        "the first team's fighter row edge",
        "border-s-thick border-team1",
    ),
    (
        "ArenaVersus.row.b",
        "the second team's fighter row edge",
        "border-e-thick border-team2",
    ),
    (
        "ArenaVersus.team",
        "a team's name",
        "text-display-md leading-tight font-bold uppercase tracking-sm group-data-compact/versus:text-title",
    ),
    (
        "ArenaVersus.waiting",
        "the waiting note",
        "text-base text-fg-muted",
    ),
    (
        "ArenaVersus.portrait-ground",
        "a fighter portrait's ground",
        "rounded-card bg-well",
    ),
    ("ArenaVersus.portrait-icon", "a fighter's glyph", "text-fg"),
    (
        "ArenaVersus.character",
        "a fighter's character",
        "group-data-local/fighter:text-fg",
    ),
    (
        "ArenaVersus.rank",
        "a fighter's rank",
        "text-caption leading-snug font-semibold text-gold",
    ),
    (
        "ArenaVersus.rank-local",
        "the local fighter's rank ink",
        "group-data-local/fighter:text-fg",
    ),
    (
        "ArenaVersus.badge",
        "the versus badge's rim",
        "rounded-panel bg-gold shadow-glow-lg shadow-gold",
    ),
    (
        "ArenaVersus.badge-face",
        "the versus badge's face",
        "rounded-card bg-gold-fg",
    ),
    (
        "ArenaVersus.badge-clip",
        "the versus badge's glow clip",
        "rounded-card",
    ),
    (
        "ArenaVersus.badge-glow",
        "the glow on the versus badge",
        "nine-glow bg-gold opacity-dim",
    ),
    (
        "ArenaVersus.vs",
        "the versus word",
        "text-display-lg leading-none font-bold italic text-gold @max-reflow/versus-body:text-display-sm",
    ),
    ("ArenaVote.root", "the vote's ink", "text-fg"),
    (
        "ArenaVote.heading",
        "the vote's heading",
        "text-title leading-tight font-bold uppercase tracking-sm text-fg",
    ),
    (
        "ArenaVote.detail",
        "the vote's detail",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "ArenaVote.time",
        "the time left",
        "text-title leading-tight font-bold tabular-nums text-gold",
    ),
    (
        "ArenaVote.closed",
        "the closed caption",
        "text-xs leading-normal font-bold tracking-label uppercase text-fg-muted",
    ),
    (
        "ArenaVote.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "ArenaVote.option",
        "an option; data-selected: is the player's vote",
        "hover:bg-surface-hover data-selected:border-s-thick data-selected:border-accent disabled:text-fg-muted transition duration-control",
    ),
    ("ArenaVote.icon", "an option's glyph", "text-fg"),
    (
        "ArenaVote.name",
        "an option's name",
        "text-lg leading-tight font-bold text-fg",
    ),
    (
        "ArenaVote.option-detail",
        "an option's detail",
        "text-caption text-fg-muted",
    ),
    (
        "ArenaVote.tally",
        "an option's votes",
        "text-base font-bold tabular-nums text-fg",
    ),
    (
        "ArenaVote.note",
        "the loading note",
        "text-caption font-semibold text-fg-muted",
    ),
];
