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
        "text-display-sm italic text-hud-accent-ink @max-reflow/chain-body:text-xl",
    ),
    (
        "RhythmChain.meter",
        "the row of steps toward the next multiplier, leaning forward",
        "-skew-x-22",
    ),
    ("RhythmChain.track", "an unlit step", "bg-track"),
    (
        "RhythmChain.fill",
        "a lit step",
        "bg-hud-accent shadow-glow-sm",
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
        "a difficulty card: its hover and motion",
        "transition duration-control hover:bg-surface-hover",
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
        "RhythmGauge.body",
        "the gauge's leaning body; data-danger pulses its rim, data-ready glows",
        "-skew-y-12 group-data-side-end/gauge:skew-y-12 bg-linear-to-b from-well to-shade-deep shadow-plate ring ring-rim data-danger:shadow-glow data-danger:shadow-foe data-danger:ring data-danger:ring-foe data-danger:animate-pulse data-ready:shadow-glow-lg data-ready:inset-ring-hairline data-ready:inset-ring-border",
    ),
    (
        "RhythmGauge.fill",
        "the gauge's fill: life green, fever pink, danger red",
        "bg-linear-to-t from-boon to-boon-ink shadow-glow-sm shadow-boon group-data-kind-fever/gauge:from-fever group-data-kind-fever/gauge:to-fever-ink group-data-kind-fever/gauge:shadow-fever group-data-danger/gauge:from-critical group-data-danger/gauge:to-danger-hi group-data-danger/gauge:shadow-critical",
    ),
    (
        "RhythmGauge.cell",
        "a line cutting the gauge into cells",
        "bg-shade-deep",
    ),
    (
        "RhythmGauge.label",
        "the gauge's name under it, tinted for fever",
        "group-data-kind-fever/gauge:text-fever-ink",
    ),
    (
        "RhythmGauge.danger",
        "the Danger and Failed words under the gauge",
        "text-xs font-bold tracking-label uppercase text-danger",
    ),
    (
        "RhythmGauge.ready",
        "the Ready word under a full fever gauge",
        "text-xs font-bold tracking-label uppercase text-fever-ink",
    ),
    (
        "RhythmGauge.key",
        "the key cap that spends the charge; data-ready lights it",
        "text-xs font-bold bg-linear-to-b from-key-hi to-key-lo text-key-fg rounded-control shadow-key data-ready:bg-linear-to-b data-ready:from-hud-accent-hi data-ready:to-hud-accent data-ready:text-hud-accent-fg data-ready:shadow-glow-lg data-ready:inset-shadow-lip",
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
        "a lane's key cap; data-held while pressed",
        "bg-linear-to-b from-key-hi to-key-lo rounded-control shadow-key data-held:bg-linear-to-b data-held:from-hud-accent-hi data-held:to-hud-accent data-held:shadow-glow-lg data-held:inset-shadow-lip",
    ),
    (
        "RhythmLaneKeys.glyph",
        "the key cap's letter",
        "text-base @max-reflow/lane-keys-body:text-caption group-data-compact/lane-keys:text-caption font-bold text-key-fg data-held:text-hud-accent-fg",
    ),
    (
        "RhythmScoreHud.score",
        "the running score",
        "text-8xl italic @max-reflow/score-hud-body:text-5xl group-data-compact/score-hud:text-5xl",
    ),
    (
        "RhythmScoreHud.accuracy",
        "the accuracy figure",
        "font-display text-title @max-reflow/score-hud-body:text-base font-bold tabular-nums",
    ),
    (
        "RhythmScoreHud.rank",
        "the rank letter",
        "font-display text-display-lg @max-reflow/score-hud-body:text-title leading-none font-bold italic text-gold bg-linear-to-b from-gold-hi to-gold bg-clip-text text-shadow-tag",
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
        "text-title @max-reflow/song-plate-body:text-base leading-tight font-bold text-fg",
    ),
    (
        "RhythmSongPlate.artist",
        "the song's artist",
        "text-base @max-reflow/song-plate-body:text-caption font-semibold text-fg-muted",
    ),
    (
        "RhythmSongProgress.track",
        "the progress bar's track",
        "bg-track shadow-plate",
    ),
    (
        "RhythmSongProgress.fill",
        "the progress bar's lit fill",
        "bg-linear-to-r from-hud-accent/40 to-hud-accent shadow-glow shadow-hud-accent",
    ),
    (
        "RhythmSongProgress.head",
        "the glowing dot at the playhead",
        "rounded-full bg-fg shadow-glow-sm shadow-hud-accent",
    ),
    (
        "RhythmSongProgress.elapsed",
        "the time played",
        "text-caption font-bold tabular-nums text-fg",
    ),
    (
        "RhythmSongProgress.total",
        "the song's length",
        "text-caption font-bold tabular-nums text-fg-muted",
    ),
    (
        "RhythmSongSelect.title",
        "the song list's heading",
        "text-display-lg @max-reflow/song-select-body:text-title leading-tight font-bold tracking-label uppercase text-fg",
    ),
    (
        "RhythmSongSelect.item",
        "a song row: its hover and motion",
        "transition duration-control hover:bg-surface-hover",
    ),
    (
        "RhythmSongSelect.icon",
        "the music glyph in place of a missing jacket",
        "text-hud-accent-ink",
    ),
    (
        "RhythmSongSelect.name",
        "a song row's title, larger when selected",
        "text-xl @max-reflow/song-select-body:text-base leading-tight font-semibold group-data-selected/song:text-3xl @max-reflow/song-select-body:group-data-selected/song:text-base group-data-selected/song:font-bold",
    ),
    (
        "RhythmSongSelect.name.locked",
        "a locked song's title",
        "text-fg-muted",
    ),
    (
        "RhythmSongSelect.name.open",
        "an open song's title",
        "text-fg",
    ),
    (
        "RhythmSongSelect.artist",
        "a song row's artist",
        "text-caption text-fg-muted",
    ),
    (
        "RhythmSongSelect.playing-bar",
        "a bar of the equaliser shown while a song previews",
        "bg-current animate-pulse",
    ),
    (
        "RhythmSongSelect.level",
        "a song row's level number",
        "text-title @max-reflow/song-select-body:text-base leading-none font-bold tabular-nums",
    ),
    (
        "RhythmSongSelect.level.locked",
        "a locked song's level number",
        "text-fg-muted",
    ),
    (
        "RhythmSongSelect.level.open",
        "an open song's level number",
        "text-fg",
    ),
    (
        "RhythmSongSelect.jacket-frame",
        "the selected song's jacket frame; dimmed when the song is locked",
        "rounded-sheet bg-linear-to-b from-sheen to-hud-accent shadow-glow group-data-locked/detail:from-rim-strong group-data-locked/detail:via-rim group-data-locked/detail:to-rim-soft group-data-locked/detail:shadow-none",
    ),
    (
        "RhythmSongSelect.jacket",
        "the jacket's well",
        "rounded-panel bg-glass",
    ),
    (
        "RhythmSongSelect.jacket-art",
        "the jacket's picture",
        "rounded-panel",
    ),
    (
        "RhythmSongSelect.jacket-shade",
        "the shade over a locked song's jacket",
        "rounded-panel bg-shade-deep opacity-0 group-data-locked/detail:opacity-100",
    ),
    (
        "RhythmSongSelect.detail-title",
        "the selected song's title",
        "text-display-xl @max-reflow/song-select-body:text-title leading-tight font-bold text-fg",
    ),
    (
        "RhythmSongSelect.detail-artist",
        "the selected song's artist",
        "text-base @max-reflow/song-select-body:text-caption text-fg-muted",
    ),
    (
        "RhythmSongSelect.fact-label",
        "the name of a song fact (BPM, length)",
        "text-xs font-semibold tracking-label uppercase text-fg-muted",
    ),
    (
        "RhythmSongSelect.fact",
        "a song fact's value",
        "text-display-md @max-reflow/song-select-body:text-base leading-flat font-bold tabular-nums",
    ),
    (
        "RhythmSongSelect.preview",
        "the preview button; dimmed when disabled",
        "disabled:opacity-dim",
    ),
    (
        "RhythmSongSelect.preview-glyph",
        "the preview button's input glyph",
        "text-title leading-none",
    ),
    (
        "RhythmSongSelect.preview-label",
        "the preview button's word",
        "text-caption font-bold tracking-label uppercase",
    ),
    (
        "RhythmSongSelect.loading",
        "the loading message",
        "text-base",
    ),
    (
        "RhythmSongSelect.cover-locked",
        "a locked song's cover in the list, dimmed",
        "opacity-dim",
    ),
    (
        "RhythmTiming.verdict",
        "the verdict line, coloured by grade (data-judgement-*)",
        "text-fg text-shadow-tag data-judgement-perfect:text-gold data-judgement-great:text-hud-accent-ink data-judgement-good:text-boon-ink data-judgement-bad:text-warn data-judgement-miss:text-fg-muted",
    ),
    (
        "RhythmTiming.word",
        "the verdict word",
        "text-base @max-reflow/timing-body:text-caption group-data-compact/timing:text-caption font-bold",
    ),
    (
        "RhythmTiming.offset",
        "the timing offset in milliseconds",
        "text-base @max-reflow/timing-body:text-caption group-data-compact/timing:text-caption font-bold tabular-nums",
    ),
    (
        "RhythmTiming.track",
        "the timing bar: early to late",
        "bg-linear-to-r from-info/25 via-track to-warn/25 ring ring-rim",
    ),
    (
        "RhythmTiming.center",
        "the on-beat mark at the bar's centre",
        "bg-sheen",
    ),
    (
        "RhythmTiming.marker",
        "the mark of the last hit, coloured by grade",
        "bg-gold data-judgement-great:bg-hud-accent data-judgement-good:bg-boon data-judgement-bad:bg-warn data-judgement-miss:bg-fg-muted",
    ),
];
