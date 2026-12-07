//! Card games: card faces, hand, piles, collection, deck list and rewards.

pub const SLOTS: &[(&str, &str)] = &[
    ("CardFace.frame", "text-fg"),
    (
        "CardFace.type",
        "data-type-attack:text-danger data-type-skill:text-info data-type-power:text-epic data-type-curse:text-fg-muted data-type-status:text-fg-muted data-type-relic:text-gold",
    ),
    (
        "CardFace.tint",
        "bg-linear-to-b from-current to-transparent to-32% opacity-faint",
    ),
    (
        "CardFace.icon",
        "text-fg group-data-dim/cardface:opacity-dim group-data-dim/cardface:grayscale",
    ),
    (
        "CardFace.art",
        "group-data-dim/cardface:opacity-dim group-data-dim/cardface:grayscale",
    ),
    (
        "CardFace.name",
        "@Type.title normal-case tracking-normal text-caption @max-xs/card-face-body:text-xs text-shadow-none leading-tight",
    ),
    (
        "CardFace.kind",
        "text-2xs leading-snug font-bold tracking-label uppercase text-fg-muted group-data-type-attack/cardface:text-danger group-data-type-skill/cardface:text-info group-data-type-power/cardface:text-epic group-data-type-curse/cardface:text-fg-muted",
    ),
    ("CardFace.text", "text-xs leading-snug text-fg"),
    ("CardFace.cost", ""),
    ("CardFace.cost-value", ""),
    ("CardHand.frame", "text-fg disabled:text-fg-subtle"),
    (
        "CardHand.empty",
        "@Type.stage text-stroke-2 text-sm font-semibold text-stage-muted",
    ),
    (
        "CardHand.slot",
        "hover:-translate-y-md hover:scale-lift transition-transform duration-fast ease-out",
    ),
    ("CardHand.card", "rounded-card transition duration-control"),
    (
        "CardHand.play",
        "@Surface.control.accent rounded-control @Type.label text-2xs",
    ),
    ("CardPiles.frame", "text-fg disabled:text-fg-subtle"),
    (
        "CardPiles.under",
        "@Surface.plate rounded-control opacity-dim",
    ),
    ("CardPiles.under-near", "@Surface.plate rounded-control"),
    ("CardPiles.top", "@Surface.plate rounded-control"),
    (
        "CardPiles.count",
        "@Type.figure text-base text-stroke-3 text-stroke-shadow text-stage-fg group-data-empty/stack:text-stage-muted",
    ),
    ("CardFace.frame.playable", "ring-regular ring-accent-border"),
    ("CardFace.veil", "bg-scrim/35"),
    ("CardFace.lock", "@Surface.well rounded-full shadow-edge"),
    ("CardFace.lock-icon", "text-danger"),
    ("CardFace.number", "font-bold text-accent-ink"),
    (
        "CardFace.cost.unplayable",
        "@Type.figure text-sm @Surface.well rounded-full text-danger",
    ),
    (
        "CardHand.card.selected",
        "ring-regular ring-accent shadow-slot-selected",
    ),
    (
        "CardHand.card.held",
        "ring-regular ring-border-strong shadow-lift",
    ),
    ("CardPiles.top.empty", "@Surface.well rounded-control"),
];
