//! Rhythm games: lanes, judgements, gauge, score HUD, song select and results.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "RhythmChain.plate",
        "the multiplier plate, popping in at each new multiplier",
        "animate-pop",
    ),
    (
        "RhythmChain.count",
        "the chain multiplier",
        "text-display-xl leading-flat italic text-hud-accent-ink text-shadow-lift",
    ),
    (
        "RhythmChain.meter",
        "the row of steps toward the next multiplier, leaning forward",
        "-skew-x-22",
    ),
    (
        "RhythmChain.track",
        "an unlit step",
        "rounded-control bg-track inset-ring-hairline inset-ring-rim",
    ),
    (
        "RhythmChain.fill",
        "a lit step",
        "rounded-control bg-linear-to-b from-hud-accent-hi to-hud-accent shadow-glow-sm shadow-hud-accent",
    ),
    (
        "RhythmDifficulty.frame",
        "the difficulty picker's ink",
        "text-fg text-shadow-tag",
    ),
    (
        "RhythmDifficulty.title",
        "the picker's heading",
        "text-xs font-semibold tracking-label uppercase text-fg",
    ),
    (
        "RhythmDifficulty.item",
        "a difficulty card: a bevelled plate, gold-rimmed when selected, greyed when locked",
        "rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:inset-ring-rim-strong data-selected:inset-ring-regular data-selected:inset-ring-gold data-selected:shadow-glow data-selected:shadow-gold/40 data-locked:grayscale",
    ),
    (
        "RhythmDifficulty.stripe",
        "the stripe across a card's top, in its tier's colour",
        "bg-info group-data-tier-easy/difficulty:bg-success group-data-tier-hard/difficulty:bg-warn group-data-tier-expert/difficulty:bg-danger group-data-tier-master/difficulty:bg-epic group-data-tier-special/difficulty:bg-gold",
    ),
    (
        "RhythmDifficulty.tier",
        "a card's tier name",
        "text-xs font-bold tracking-label uppercase",
    ),
    (
        "RhythmDifficulty.tier.locked",
        "a locked difficulty's tier name",
        "text-fg-muted",
    ),
    (
        "RhythmDifficulty.tier.open",
        "an open difficulty's tier name, in its tier's colour",
        "text-info group-data-tier-easy/difficulty:text-success group-data-tier-hard/difficulty:text-warn group-data-tier-expert/difficulty:text-danger group-data-tier-master/difficulty:text-epic group-data-tier-special/difficulty:text-gold group-data-selected/difficulty:text-fg",
    ),
    (
        "RhythmDifficulty.level",
        "a card's level number",
        "text-7xl @max-reflow/difficulty-body:text-3xl leading-none font-bold tabular-nums",
    ),
    (
        "RhythmDifficulty.level.locked",
        "a locked difficulty's level number",
        "text-fg-muted",
    ),
    (
        "RhythmDifficulty.level.open",
        "an open difficulty's level number",
        "text-fg",
    ),
    (
        "RhythmDifficulty.notes",
        "a card's note count",
        "text-base font-bold tabular-nums text-fg-muted",
    ),
    ("RhythmGauge.frame", "the gauge's ink", "text-fg"),
    (
        "RhythmGauge.value",
        "the fill in figures on the cap over the gauge",
        "px-2 py-0.5 rounded-control bg-stage/80 inset-ring-hairline inset-ring-stage-border font-display text-xl leading-tight font-bold tabular-nums text-stage-fg text-shadow-lift group-data-danger/gauge:text-danger group-data-ready/gauge:text-fever-ink",
    ),
    (
        "RhythmGauge.housing",
        "the bevelled housing round the gauge; data-danger rims it red, data-ready lights it",
        "rounded-control bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border-strong data-danger:inset-ring-foe data-danger:shadow-glow data-danger:shadow-foe data-ready:inset-ring-fever data-ready:shadow-glow-lg data-ready:shadow-fever",
    ),
    (
        "RhythmGauge.body",
        "the gauge's well",
        "rounded-block bg-linear-to-b from-well to-shade-deep shadow-sunk",
    ),
    (
        "RhythmGauge.fill",
        "the gauge's fill: green life, pink fever, red in danger",
        "bg-linear-to-t from-boon to-boon-ink shadow-glow-sm shadow-boon group-data-kind-fever/gauge:from-fever group-data-kind-fever/gauge:to-fever-ink group-data-kind-fever/gauge:shadow-fever group-data-danger/gauge:from-critical group-data-danger/gauge:to-danger-hi group-data-danger/gauge:shadow-critical",
    ),
    (
        "RhythmGauge.cell",
        "a cut between the gauge's ten cells",
        "bg-shade-deep",
    ),
    (
        "RhythmGauge.edge",
        "the glowing line riding the fill's edge",
        "bg-fg shadow-glow shadow-boon group-data-kind-fever/gauge:shadow-fever group-data-danger/gauge:shadow-critical",
    ),
    (
        "RhythmGauge.emblem",
        "the octagon emblem at the gauge's foot",
        "clip-octagon bg-linear-to-b from-boon to-plate-lo surface-bevel text-fg shadow-plate group-data-kind-fever/gauge:from-fever group-data-danger/gauge:from-critical",
    ),
    (
        "RhythmGauge.label",
        "the gauge's name",
        "group-data-kind-fever/gauge:text-fever-ink",
    ),
    (
        "RhythmGauge.danger",
        "Danger or Failed under the gauge; pulsing",
        "text-sm font-bold tracking-label uppercase text-danger animate-pulse",
    ),
    (
        "RhythmGauge.ready",
        "Ready under a full fever gauge",
        "text-sm font-bold tracking-label uppercase text-fever-ink",
    ),
    (
        "RhythmGauge.key",
        "the key cap that spends the charge",
        "text-sm font-bold bg-linear-to-b from-key-hi to-key-lo text-key-fg rounded-control shadow-key data-ready:bg-linear-to-b data-ready:from-hud-accent-hi data-ready:to-hud-accent data-ready:text-hud-accent-fg data-ready:shadow-glow-lg data-ready:inset-shadow-lip",
    ),
    (
        "RhythmJudgement.combo",
        "the combo count, large and slanted",
        "font-display text-8xl @max-reflow/judgement-body:text-7xl group-data-compact/judgement:text-7xl leading-flat font-bold tabular-nums italic text-fg bg-linear-to-b from-fg via-fg to-fg-muted bg-clip-text animate-beat",
    ),
    (
        "RhythmJudgement.pill",
        "the pill under a count or verdict",
        "rounded-capsule bg-stage/85 shadow-plate",
    ),
    (
        "RhythmJudgement.combo-label",
        "the word under the combo count; data-broken when the combo broke",
        "text-sm font-bold uppercase text-stage-fg tracking-kicker @max-reflow/judgement-body:tracking-label data-broken:text-stage-muted data-broken:tracking-label",
    ),
    (
        "RhythmJudgement.stamp",
        "the verdict stamping in",
        "animate-stamp",
    ),
    (
        "RhythmJudgement.verdict",
        "the verdict word (Perfect, Great, ...)",
        "font-display text-8xl @max-reflow/judgement-body:text-5xl group-data-compact/judgement:text-5xl leading-flat font-bold italic tracking-wide uppercase text-gold bg-linear-to-b from-gold-hi via-gold to-warn bg-clip-text",
    ),
    (
        "RhythmJudgement.verdict-grade",
        "the verdict's colour by grade (data-judgement-*)",
        "data-judgement-great:text-hud-accent-ink data-judgement-great:from-hud-accent-hi data-judgement-great:via-hud-accent-ink data-judgement-great:to-hud-accent data-judgement-good:text-boon-ink data-judgement-good:from-success-hi data-judgement-good:via-boon-ink data-judgement-good:to-boon data-judgement-bad:text-warn data-judgement-bad:from-warn-hi data-judgement-bad:via-warn data-judgement-bad:to-warn-lo data-judgement-miss:text-fg-muted data-judgement-miss:from-fg-muted data-judgement-miss:via-fg-muted data-judgement-miss:to-fg-subtle",
    ),
    (
        "RhythmJudgement.timing",
        "the Early or Late word under a verdict",
        "text-xs font-bold tracking-label uppercase text-stage-fg data-timing-early:text-info data-timing-late:text-warn",
    ),
    (
        "RhythmJudgement.offset",
        "the timing offset under a verdict",
        "text-sm font-bold tabular-nums text-stage-fg data-timing-early:text-info data-timing-late:text-warn",
    ),
    (
        "RhythmLaneKeys.key",
        "a lane's keycap: a bevelled cap that sinks and glows in the accent while held",
        "rounded-card bg-linear-to-b from-key-hi to-key-lo surface-bevel surface-lip shadow-key inset-ring-regular inset-ring-rim-strong transition duration-fast data-held:from-hud-accent-hi data-held:to-hud-accent data-held:translate-y-xxs data-held:shadow-glow-lg data-held:shadow-hud-accent data-held:inset-ring-hud-accent-hi",
    ),
    (
        "RhythmLaneKeys.glyph",
        "a keycap's key name",
        "font-display text-4xl @max-reflow/lane-keys-body:text-2xl group-data-compact/lane-keys:text-2xl leading-flat font-bold text-key-fg text-shadow-soft data-held:text-hud-accent-fg",
    ),
    (
        "RhythmLaneKeys.beam",
        "the lit beam rising from a held key",
        "bg-linear-to-t from-hud-accent/60 via-hud-accent/15 to-transparent opacity-0 transition duration-fast group-data-held/lane:opacity-100",
    ),
    (
        "RhythmScoreHud.score",
        "the running score",
        "text-8xl italic group-data-compact/score-hud:text-5xl",
    ),
    (
        "RhythmScoreHud.accuracy",
        "the accuracy figure",
        "font-display text-title font-bold tabular-nums",
    ),
    (
        "RhythmScoreHud.rank",
        "the rank letter",
        "font-display text-display-lg leading-none font-bold italic text-gold bg-linear-to-b from-gold-hi to-gold bg-clip-text text-shadow-tag",
    ),
    (
        "RhythmScoreHud.best",
        "the best score to beat",
        "text-sm font-bold tabular-nums text-fg-muted",
    ),
    (
        "RhythmScoreHud.delta",
        "the difference from the best score; data-trend-down when behind",
        "text-xs font-bold tabular-nums text-success data-trend-down:text-danger",
    ),
    ("RhythmSongPlate.frame", "the song plate's ink", "text-fg"),
    (
        "RhythmSongPlate.icon",
        "the music glyph in place of a missing jacket",
        "text-accent-ink",
    ),
    (
        "RhythmSongPlate.title",
        "the song's title",
        "text-title leading-tight font-bold text-fg",
    ),
    (
        "RhythmSongPlate.artist",
        "the song's artist",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "RhythmSongProgress.track",
        "the progress bar's track",
        "rounded-capsule bg-track surface-ticks shadow-plate inset-ring-hairline inset-ring-rim",
    ),
    (
        "RhythmSongProgress.fill",
        "the progress bar's lit fill",
        "rounded-capsule bg-linear-to-r from-hud-accent/50 to-hud-accent-hi shadow-glow shadow-hud-accent",
    ),
    (
        "RhythmSongProgress.head",
        "the glowing diamond at the playhead",
        "rotate-45 rounded-control bg-fg inset-ring-regular inset-ring-hud-accent shadow-glow shadow-hud-accent",
    ),
    (
        "RhythmSongProgress.elapsed",
        "the time played",
        "font-display text-2xl leading-flat font-bold tabular-nums text-stage-fg text-shadow-lift group-data-compact/song-progress:text-lg",
    ),
    (
        "RhythmSongProgress.total",
        "the song's length",
        "font-display text-xl leading-flat font-bold tabular-nums text-stage-fg/70 text-shadow-lift group-data-compact/song-progress:text-base",
    ),
    (
        "RhythmSongSelect.title",
        "the screen's heading",
        "font-display text-5xl @max-reflow/song-select-body:text-3xl leading-tight font-bold uppercase text-fg",
    ),
    (
        "RhythmSongSelect.item",
        "an album card: lifted and lit when selected, dimmed when locked",
        "rounded-card corner-cut bg-linear-to-r from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:inset-ring-rim-strong hover:translate-x-xxs data-selected:from-hud-accent/35 data-selected:to-plate-lo data-selected:inset-ring-regular data-selected:inset-ring-hud-accent data-selected:shadow-glow data-selected:shadow-hud-accent/40 data-locked:opacity-soft",
    ),
    (
        "RhythmSongSelect.cover",
        "an album card's jacket",
        "rounded-control bg-radial from-hud-accent/40 to-plate-lo shadow-plate inset-ring-hairline inset-ring-rim group-data-locked/song:grayscale",
    ),
    (
        "RhythmSongSelect.icon",
        "the music glyph standing in for missing jacket art",
        "text-hud-accent-ink",
    ),
    (
        "RhythmSongSelect.name",
        "a card's song title",
        "font-display text-xl leading-tight font-bold text-fg group-data-selected/song:text-2xl group-data-locked/song:text-fg-muted",
    ),
    (
        "RhythmSongSelect.artist",
        "a card's artist",
        "text-sm text-fg-muted",
    ),
    (
        "RhythmSongSelect.fresh",
        "the New tag",
        "px-2 py-0.5 rounded-capsule bg-hud-accent text-hud-accent-fg text-xs font-bold uppercase",
    ),
    (
        "RhythmSongSelect.locked",
        "the Locked tag",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "RhythmSongSelect.grade",
        "a card's best grade crest",
        "min-w-lg px-2 py-0.5 text-center rounded-control bg-linear-to-b from-gold-hi to-gold text-gold-fg font-display text-2xl font-bold italic shadow-glow-sm shadow-gold/50",
    ),
    (
        "RhythmSongSelect.playing-bar",
        "a bar of the playing indicator",
        "bg-current animate-pulse",
    ),
    (
        "RhythmSongSelect.jacket-frame",
        "the hero jacket's glowing frame",
        "rounded-sheet bg-linear-to-b from-sheen to-hud-accent shadow-glow-lg shadow-hud-accent/60 group-data-locked/detail:from-rim-strong group-data-locked/detail:to-rim group-data-locked/detail:shadow-none",
    ),
    (
        "RhythmSongSelect.jacket",
        "the hero jacket",
        "rounded-panel bg-radial from-hud-accent/40 via-plate-hi to-plate-lo group-data-locked/detail:grayscale",
    ),
    (
        "RhythmSongSelect.detail-title",
        "the hero's song title",
        "font-display text-display-xl @max-reflow/song-select-body:text-2xl leading-tight font-bold text-fg text-shadow-lift",
    ),
    (
        "RhythmSongSelect.detail-artist",
        "the hero's artist",
        "text-xl @max-reflow/song-select-body:text-sm text-fg-muted",
    ),
    (
        "RhythmSongSelect.fact",
        "a fact (BPM, length)",
        "font-display text-3xl leading-flat font-bold tabular-nums text-fg",
    ),
    (
        "RhythmSongSelect.fact-label",
        "a caption over a figure",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "RhythmSongSelect.chart",
        "a difficulty chip, in its kind's colour; data-checked lifts and rings it",
        "rounded-card corner-cut bg-plate-lo inset-ring-regular inset-ring-border text-fg transition duration-control hover:-translate-y-xxs data-kind-easy:bg-chart-easy data-kind-easy:text-chart-easy-fg data-kind-normal:bg-chart-normal data-kind-normal:text-chart-normal-fg data-kind-hard:bg-chart-hard data-kind-hard:text-chart-hard-fg data-kind-expert:bg-chart-expert data-kind-expert:text-chart-expert-fg data-kind-master:bg-chart-master data-kind-master:text-chart-master-fg data-checked:-translate-y-xs data-checked:inset-ring-thick data-checked:inset-ring-fg data-checked:shadow-glow data-locked:grayscale data-locked:opacity-soft",
    ),
    (
        "RhythmSongSelect.chart-level",
        "a chip's level",
        "font-display text-3xl leading-flat font-bold tabular-nums",
    ),
    (
        "RhythmSongSelect.chart-label",
        "a chip's difficulty name",
        "text-sm font-bold uppercase",
    ),
    (
        "RhythmSongSelect.best-plate",
        "the plate holding the best grade and score",
        "rounded-card bg-well/70 inset-ring-hairline inset-ring-gold-border/60",
    ),
    (
        "RhythmSongSelect.best-grade",
        "the best grade, large",
        "font-display text-6xl leading-flat font-bold italic text-gold text-shadow-lift",
    ),
    (
        "RhythmSongSelect.best",
        "the best score",
        "font-display text-3xl font-bold tabular-nums text-fg",
    ),
    (
        "RhythmSongSelect.cleared",
        "the Cleared tag",
        "px-2 py-0.5 rounded-capsule bg-success/20 text-success text-sm font-bold uppercase",
    ),
    (
        "RhythmSongSelect.preview-label",
        "an action's word",
        "text-lg font-bold uppercase",
    ),
    (
        "RhythmSongSelect.loading",
        "the loading message",
        "text-base",
    ),
    (
        "RhythmTiming.verdict",
        "a judgement's tile, lit in its colour",
        "rounded-control bg-linear-to-b from-plate-hi/80 to-plate-lo/80 inset-ring-hairline inset-ring-border border-t-regular border-current text-fg data-judgement-perfect:text-gold data-judgement-great:text-hud-accent-ink data-judgement-good:text-boon-ink data-judgement-bad:text-warn data-judgement-miss:text-fg-muted",
    ),
    (
        "RhythmTiming.word",
        "a judgement's word on its tile",
        "text-xs font-bold uppercase tracking-wide",
    ),
    (
        "RhythmTiming.offset",
        "how many of a judgement, big on its tile",
        "font-display text-2xl leading-flat font-bold tabular-nums text-shadow-lift group-data-compact/timing:text-lg",
    ),
    (
        "RhythmTiming.side",
        "Early and Late at the scale's ends",
        "text-xs font-bold uppercase tracking-wide text-fg-muted",
    ),
    (
        "RhythmTiming.track",
        "the early to late scale",
        "rounded-capsule bg-linear-to-r from-info/35 via-track to-warn/35 shadow-sunk inset-ring-hairline inset-ring-rim",
    ),
    (
        "RhythmTiming.center",
        "the notch on the beat",
        "rounded-capsule bg-gold shadow-glow-sm shadow-gold",
    ),
    (
        "RhythmTiming.marker",
        "a hit's tick on the scale, in its judgement's colour",
        "rounded-capsule bg-gold shadow-glow-sm shadow-current data-judgement-great:bg-hud-accent data-judgement-good:bg-boon data-judgement-bad:bg-warn data-judgement-miss:bg-fg-muted",
    ),
    (
        "RhythmResults.frame",
        "the results screen's ground",
        "rounded-panel bg-linear-to-b from-glass-hi to-glass-lo text-fg shadow-panel",
    ),
    (
        "RhythmResults.grade-ring",
        "the ring the grade is stamped into: gold for a clear, red for a fail",
        "rounded-full bg-radial from-gold/50 via-gold/15 to-plate-lo surface-bevel inset-ring-thick inset-ring-gold-hi ring-thick ring-gold/70 shadow-glow-lg shadow-gold animate-breathe group-data-not-cleared/results:from-danger/35 group-data-not-cleared/results:via-danger/10 group-data-not-cleared/results:inset-ring-danger group-data-not-cleared/results:ring-danger/60 group-data-not-cleared/results:shadow-danger/60",
    ),
    (
        "RhythmResults.grade",
        "the grade's huge letter",
        "font-display text-display-4xl leading-flat font-bold italic text-gold-hi text-shadow-lift group-data-not-cleared/results:text-danger @max-reflow/rhythm-results:text-7xl",
    ),
    (
        "RhythmResults.verdict",
        "Cleared or Failed",
        "font-display text-4xl font-bold uppercase text-success group-data-not-cleared/results:text-danger text-shadow-lift",
    ),
    (
        "RhythmResults.mark",
        "the Full combo or All perfect banner",
        "px-4 py-1 rounded-capsule bg-linear-to-b from-gold-hi to-gold text-gold-fg text-lg font-bold uppercase shadow-glow shadow-gold/60 animate-shimmer",
    ),
    (
        "RhythmResults.song",
        "the song's title",
        "font-display text-5xl @max-reflow/rhythm-results:text-3xl leading-tight font-bold text-fg",
    ),
    (
        "RhythmResults.label",
        "a caption over a figure",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "RhythmResults.score",
        "the score, rolling up",
        "font-display text-display-xl @max-reflow/rhythm-results:text-5xl leading-flat font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "RhythmResults.new-best",
        "the New best stamp",
        "px-3 py-1 rounded-control bg-gold text-gold-fg text-lg font-bold uppercase -rotate-6 shadow-glow shadow-gold/60",
    ),
    (
        "RhythmResults.previous",
        "the old best under the score",
        "text-base font-semibold tabular-nums text-fg-muted",
    ),
    (
        "RhythmResults.stat",
        "a stat tile (max combo, accuracy)",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border",
    ),
    (
        "RhythmResults.stat-value",
        "a stat tile's figure",
        "font-display text-5xl @max-reflow/rhythm-results:text-3xl leading-flat font-bold tabular-nums text-fg",
    ),
    (
        "RhythmResults.count-label",
        "a judgement's word, in its colour",
        "font-display text-xl font-bold uppercase group-data-judgement-perfect/count:text-gold group-data-judgement-great/count:text-info group-data-judgement-good/count:text-success group-data-judgement-bad/count:text-warn group-data-judgement-miss/count:text-danger",
    ),
    (
        "RhythmResults.bar",
        "a judgement bar's track",
        "rounded-capsule bg-track inset-ring-hairline inset-ring-rim",
    ),
    (
        "RhythmResults.bar-fill",
        "a judgement bar's fill, in its colour",
        "rounded-capsule bg-fg-muted group-data-judgement-perfect/count:bg-gold group-data-judgement-perfect/count:shadow-glow-sm group-data-judgement-perfect/count:shadow-gold group-data-judgement-great/count:bg-info group-data-judgement-good/count:bg-success group-data-judgement-bad/count:bg-warn group-data-judgement-miss/count:bg-danger",
    ),
    (
        "RhythmResults.count",
        "a judgement's count",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "RhythmResults.action",
        "an action's word",
        "text-lg font-bold uppercase",
    ),
];
