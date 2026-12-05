//! Puzzle games: level path, goals, boosters and summary.

pub const SLOTS: &[(&str, &str, &str)] = &[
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
        "text-fg bg-linear-to-b from-layer-2 to-layer-1 surface-bevel shadow-float inset-ring-regular inset-ring-border-strong transition duration-control rounded-capsule data-state-current:text-hud-accent-fg data-state-current:from-hud-accent-hi data-state-current:to-hud-accent data-state-current:shadow-glow-lg data-state-current:ring-beacon data-state-current:ring-entry-grain data-state-current:inset-ring-thick data-state-current:inset-ring-knob data-state-current:animate-breathe data-state-locked:grayscale data-state-locked:text-fg-muted data-state-locked:from-layer-2 data-state-locked:to-layer-1 data-state-locked:shadow-plate data-state-locked:inset-ring-regular data-state-locked:inset-ring-border data-state-open:shadow-float data-state-open:inset-ring-thick data-state-open:inset-ring-hud-accent hover:shadow-float hover:inset-ring-regular hover:inset-ring-border-strong data-selected:inset-shadow-lit data-selected:ring-marker data-selected:ring-knob data-selected:inset-ring-regular data-selected:inset-ring-border-strong focus-visible:ring-marker focus-visible:ring-rim-strong focus-visible:inset-ring-regular focus-visible:inset-ring-border-strong",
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
        "font-display font-bold uppercase text-2xl text-gold-fg bg-linear-to-b from-gold-hi to-gold rounded-capsule shadow-glow shadow-gold/60 animate-breathe",
    ),
];
