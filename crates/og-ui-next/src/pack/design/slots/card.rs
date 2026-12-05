//! Card games: card faces, hand, piles, collection, deck list and rewards.

pub const SLOTS: &[(&str, &str, &str)] = &[
    ("CardFace.frame", "the card's ink", "text-fg"),
    (
        "CardFace.type",
        "the card's ink by type (data-type-*)",
        "data-type-attack:text-danger data-type-skill:text-info data-type-power:text-epic data-type-curse:text-fg-muted data-type-status:text-fg-muted data-type-relic:text-gold",
    ),
    (
        "CardFace.tint",
        "the wash of the type's colour down from the card's top",
        "bg-linear-to-b from-current to-transparent to-32% opacity-faint",
    ),
    (
        "CardFace.icon",
        "the card's glyph in place of art; dimmed and greyed when data-dim",
        "text-fg group-data-dim/cardface:opacity-dim group-data-dim/cardface:grayscale",
    ),
    (
        "CardFace.art",
        "the card's art; dimmed and greyed when data-dim",
        "group-data-dim/cardface:opacity-dim group-data-dim/cardface:grayscale",
    ),
    (
        "CardFace.name",
        "the card's name",
        "font-display text-caption @max-xs/card-face-body:text-xs font-bold leading-tight text-fg",
    ),
    (
        "CardFace.kind",
        "the card's type line, in its type's colour",
        "text-2xs leading-snug font-bold tracking-label uppercase text-fg-muted group-data-type-attack/cardface:text-danger group-data-type-skill/cardface:text-info group-data-type-power/cardface:text-epic group-data-type-curse/cardface:text-fg-muted",
    ),
    (
        "CardFace.text",
        "the card's rules text",
        "text-xs leading-snug text-fg",
    ),
    ("CardFace.cost", "the card's cost figure", ""),
    ("CardFace.cost-value", "the cost's number", ""),
    (
        "CardHand.frame",
        "the hand's ink",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "CardHand.empty",
        "the empty hand's message",
        "@Type.stage text-stroke-2 text-sm font-semibold text-stage-muted",
    ),
    (
        "CardHand.slot",
        "a card's place in the hand: its lift on hover and selection",
        "hover:-translate-y-md hover:scale-lift transition-transform duration-fast ease-out",
    ),
    (
        "CardHand.card",
        "a card in the hand; ringed when selected",
        "rounded-card transition duration-control",
    ),
    (
        "CardHand.play",
        "the play button under the selected card",
        "@Surface.face.accent rounded-control @Type.label text-2xs",
    ),
    (
        "CardPiles.frame",
        "the piles' ink",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "CardPiles.under",
        "the deepest card under a pile's top",
        "@Surface.plate rounded-control opacity-dim",
    ),
    (
        "CardPiles.under-near",
        "the card just under a pile's top",
        "@Surface.plate rounded-control",
    ),
    (
        "CardPiles.top",
        "a pile's top card; an empty pile is only an outline",
        "@Surface.plate rounded-control",
    ),
    ("CardPiles.icon", "a pile's glyph", "text-fg-muted"),
    (
        "CardPiles.count",
        "a pile's count tag; red for the discard pile",
        "@Type.figure text-base text-stroke-3 text-stroke-outline text-stage-fg group-data-empty/stack:text-stage-muted",
    ),
    (
        "CardFace.frame.playable",
        "a card the game says can be played: its rim lit in the accent",
        "ring-regular ring-accent-border",
    ),
    (
        "CardFace.veil",
        "the shade over the art of a card that cannot be played",
        "bg-scrim/35",
    ),
    (
        "CardFace.lock",
        "the socket of the lock on a card that cannot be played",
        "rounded-full bg-well shadow-edge",
    ),
    (
        "CardFace.lock-icon",
        "the lock on a card that cannot be played",
        "text-danger",
    ),
    (
        "CardFace.number",
        "a number in the rules text",
        "font-bold text-accent-ink",
    ),
    (
        "CardFace.cost.unplayable",
        "the cost gem of a card that cannot be played",
        "@Type.figure text-sm @Surface.well rounded-full text-danger",
    ),
    (
        "CardHand.card.selected",
        "the picked-up card that can be played: a gilt ring and its glow",
        "ring-regular ring-accent shadow-slot-selected",
    ),
    (
        "CardHand.card.held",
        "the picked-up card that cannot be played",
        "ring-regular ring-border-strong shadow-lift",
    ),
    (
        "CardPiles.top.empty",
        "an empty pile: a sunk outline where its card would be",
        "@Surface.well rounded-control",
    ),
];
