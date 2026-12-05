//! Rhythm games: lanes, judgements, gauge, score HUD, song select and results.

pub const SLOTS: &[(&str, &str, &str)] = &[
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
];
