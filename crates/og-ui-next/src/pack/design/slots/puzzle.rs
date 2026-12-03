//! Puzzle games: level path, goals, boosters and summary.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "PuzzleBoosters.root",
        "a booster tray's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "PuzzleBoosters.socket",
        "a booster's round socket; lifted and ringed when armed",
        "bg-radial from-surface-raised to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border-strong rounded-full transition duration-control group-hover/booster:scale-lift group-data-armed/booster:shadow-glow-lg group-data-armed/booster:shadow-hud-accent group-data-armed/booster:inset-ring-thick group-data-armed/booster:inset-ring-hud-accent group-data-armed/booster:-translate-y-xs group-data-armed/booster:animate-pulse group-data-not-available/booster:grayscale group-data-not-available/booster:opacity-soft",
    ),
    (
        "PuzzleBoosters.art",
        "a booster's art in its socket",
        "text-fg text-shadow-tag",
    ),
    (
        "PuzzleBoosters.count",
        "how many of a booster the player holds",
        "font-display text-lg font-bold tabular-nums",
    ),
    (
        "PuzzleBoosters.name",
        "a booster's name under its socket",
        "text-fg text-sm font-bold group-data-armed/booster:text-hud-accent-ink group-data-not-available/booster:text-fg-muted",
    ),
    (
        "PuzzleGoals.root",
        "the in-level HUD's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "PuzzleGoals.counter",
        "the moves or time well; data-low: when the game says it runs low",
        "data-low:inset-ring-regular data-low:inset-ring-warn",
    ),
    (
        "PuzzleGoals.count",
        "the moves or time left",
        "text-display-lg group-data-low/goals:text-warn @max-reflow/goals-body:text-4xl group-data-compact/goals:text-4xl",
    ),
    (
        "PuzzleGoals.low",
        "the tag saying moves or time run low",
        "text-sm font-bold uppercase text-warn-fg bg-warn rounded-control animate-pulse",
    ),
    (
        "PuzzleGoals.empty",
        "what the goals say when there are none",
        "text-base text-fg-muted text-shadow-tag",
    ),
    ("PuzzleGoals.art", "a goal's art", "text-shadow-tag"),
    (
        "PuzzleGoals.tile",
        "a goal's big icon tile; quieter once met",
        "rounded-card corner-cut bg-radial from-surface-raised to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border-strong group-data-done/goal:opacity-soft",
    ),
    (
        "PuzzleGoals.check",
        "the check stamped on a met goal's tile",
        "rounded-full bg-success text-success-fg shadow-glow shadow-success inset-ring-regular inset-ring-success-border",
    ),
    (
        "PuzzleGoals.left",
        "what is left of a goal, on a counter at its tile's corner",
        "min-w-lg px-2 py-0.5 text-center rounded-capsule bg-linear-to-b from-plate-hi to-plate-lo inset-ring-regular inset-ring-border-strong shadow-plate font-display text-3xl leading-tight font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "PuzzleGoals.goal-label",
        "a goal's name under its count",
        "text-fg text-sm font-semibold text-shadow-tag",
    ),
    (
        "PuzzleGoals.score",
        "the score so far",
        "font-display text-4xl font-bold tabular-nums",
    ),
    (
        "PuzzleGoals.track",
        "the score bar's track",
        "bg-track shadow-sunk rounded-capsule",
    ),
    (
        "PuzzleGoals.fill",
        "the score bar's fill",
        "bg-linear-to-r from-gold to-gold-hi shadow-glow-sm shadow-gold rounded-capsule",
    ),
    (
        "PuzzleGoals.star",
        "a star mark on the score bar; data-lit: once reached",
        "text-fg-muted data-lit:text-gold data-lit:animate-pop",
    ),
    (
        "PuzzleGoals.star-art",
        "a star mark's art",
        "text-shadow-tag",
    ),
    (
        "PuzzleLevelPath.empty",
        "what a level path says when it has no levels",
        "text-base leading-4.5 text-fg bg-tile",
    ),
    (
        "PuzzleLevelPath.banner",
        "a chapter's ribbon banner, held at the top while its levels scroll",
        "px-6 py-3 rounded-card corner-cut bg-linear-to-b from-gold-hi via-gold to-gold-fill surface-bevel surface-lip shadow-panel inset-ring-regular inset-ring-gold-border",
    ),
    (
        "PuzzleLevelPath.chapter",
        "a chapter's name in its header",
        "font-display text-4xl font-bold leading-tight uppercase text-gold-fg text-shadow-soft @max-reflow/level-path-body:text-2xl",
    ),
    (
        "PuzzleLevelPath.chapter-stars",
        "a chapter's star count capsule",
        "text-base bg-shade/40 text-gold-fg transition duration-control rounded-capsule",
    ),
    (
        "PuzzleLevelPath.chapter-star",
        "a chapter's star icon",
        "text-gold-fg",
    ),
    (
        "PuzzleLevelPath.chapter-count",
        "a chapter's stars earned of its total",
        "font-display text-xl font-bold tabular-nums",
    ),
    (
        "PuzzleLevelPath.chapter-track",
        "a chapter's star line track",
        "rounded-capsule bg-shade/40",
    ),
    (
        "PuzzleLevelPath.chapter-fill",
        "a chapter's star line fill",
        "rounded-capsule bg-linear-to-r from-fg to-fg/80 shadow-glow-sm",
    ),
    (
        "PuzzleLevelPath.road",
        "a piece of road between levels; data-lit: up to the level to play",
        "bg-fg/70 shadow-plate ring-thick ring-shade-deep rounded-capsule surface-ticks data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent data-lit:shadow-glow-sm data-lit:shadow-gold/50",
    ),
    (
        "PuzzleLevelPath.node",
        "a level's disc by its state (data-state-current:, data-state-locked:, data-state-open:, data-selected:)",
        "text-fg bg-linear-to-b from-plate-hi to-plate-lo shadow-float inset-ring-regular inset-ring-border-strong transition duration-control rounded-capsule data-state-current:text-hud-accent-fg data-state-current:from-hud-accent-hi data-state-current:to-hud-accent data-state-current:shadow-glow-lg data-state-current:ring-beacon data-state-current:ring-entry-grain data-state-current:inset-ring-thick data-state-current:inset-ring-knob data-state-current:animate-pulse data-state-locked:grayscale data-state-locked:text-fg-muted data-state-locked:from-layer-2 data-state-locked:to-layer-1 data-state-locked:shadow-plate data-state-locked:inset-ring-regular data-state-locked:inset-ring-border data-state-open:shadow-float data-state-open:inset-ring-thick data-state-open:inset-ring-hud-accent hover:shadow-float hover:inset-ring-regular hover:inset-ring-border-strong data-selected:inset-shadow-lit data-selected:ring-marker data-selected:ring-knob data-selected:inset-ring-regular data-selected:inset-ring-border-strong focus-visible:ring-marker focus-visible:ring-rim-strong focus-visible:inset-ring-regular focus-visible:inset-ring-border-strong",
    ),
    (
        "PuzzleLevelPath.number",
        "a level's number on its disc",
        "font-display text-5xl leading-flat font-bold tabular-nums text-shadow-lift text-shadow-bg group-data-state-current/node:text-7xl group-data-state-current/node:text-shadow-none",
    ),
    (
        "PuzzleLevelPath.lock",
        "a locked node's lock",
        "text-fg-muted",
    ),
    (
        "PuzzleLevelPath.stars",
        "the capsule of stars at a done level's foot",
        "bg-linear-to-b from-plate-hi to-plate-lo shadow-plate rounded-capsule",
    ),
    (
        "PuzzleLevelPath.star",
        "a done level's star; data-lit: when earned",
        "text-fg-muted data-lit:text-gold",
    ),
    (
        "PuzzleLevelPath.tag",
        "the Open or Selected word under a level",
        "font-bold text-sm leading-loose text-fg uppercase bg-tile rounded-control",
    ),
    (
        "PuzzleLevelPath.play",
        "the Play plate under the level to play",
        "font-display font-bold uppercase text-2xl text-gold-fg bg-linear-to-b from-gold-hi to-gold rounded-capsule shadow-glow shadow-gold/60 animate-pulse",
    ),
    (
        "PuzzleSummary.root",
        "how a level's summary panel moves",
        "transition duration-control",
    ),
    (
        "PuzzleSummary.result",
        "the won or failed heading of a level's summary",
        "font-display text-display-sm font-bold leading-tight tracking-sm uppercase text-gold-hi group-data-result-lose/band:text-danger",
    ),
    (
        "PuzzleSummary.level",
        "the level's name in its summary",
        "font-semibold text-xs leading-4.5 text-fg-muted tracking-label uppercase",
    ),
    (
        "PuzzleSummary.star",
        "a summary's star; data-lit: when awarded",
        "text-fg-subtle data-lit:text-gold",
    ),
    (
        "PuzzleSummary.stars",
        "the stars awarded, in words",
        "font-semibold text-xs leading-4.5 text-fg-muted tracking-label uppercase",
    ),
    (
        "PuzzleSummary.record",
        "the new-best badge",
        "font-bold text-xs leading-4.5 tabular-nums rounded-control bg-gold text-gold-fg transition duration-control tracking-label uppercase",
    ),
    (
        "PuzzleSummary.breakdown",
        "the score breakdown's well",
        "rounded-card bg-tile inset-shadow-lit inset-ring-hairline inset-ring-border",
    ),
    (
        "PuzzleSummary.row",
        "a row of the score breakdown",
        "text-fg transition duration-control rounded-control",
    ),
    (
        "PuzzleSummary.row-label",
        "a breakdown row's label",
        "text-fg",
    ),
    (
        "PuzzleSummary.row-value",
        "a breakdown row's value",
        "tabular-nums text-fg text-base font-bold",
    ),
    (
        "PuzzleSummary.total",
        "the breakdown's total row",
        "text-fg transition duration-control border-t border-border-muted rounded-control",
    ),
    (
        "PuzzleSummary.total-label",
        "the total row's label",
        "text-fg font-bold",
    ),
    (
        "PuzzleSummary.total-value",
        "the total score",
        "tabular-nums text-gold text-title font-bold",
    ),
];
