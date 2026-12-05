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
        "text-caption @max-xs/card-face-body:text-xs font-bold leading-tight text-fg",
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
    (
        "CardFace.cost",
        "the card's cost figure",
        "text-base font-bold",
    ),
    ("CardFace.cost-value", "the cost's number", "tabular-nums"),
    (
        "CardHand.frame",
        "the hand's ink",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "CardHand.empty",
        "the empty hand's message",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "CardHand.slot",
        "a card's place in the hand: its lift on hover and selection",
        "hover:-translate-y-md hover:scale-lift transition-transform duration-fast ease-out",
    ),
    (
        "CardHand.card",
        "a card in the hand; ringed when selected",
        "rounded-card transition duration-control group-data-selected/card:ring-regular group-data-selected/card:ring-accent group-data-selected/card:shadow-glow-sm",
    ),
    (
        "CardHand.play",
        "the play button under the selected card",
        "shadow-overlay",
    ),
    (
        "CardPiles.frame",
        "the piles' ink",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "CardPiles.under",
        "the deepest card under a pile's top",
        "rounded-control bg-layer-2 inset-ring-hairline inset-ring-border",
    ),
    (
        "CardPiles.under-near",
        "the card just under a pile's top",
        "rounded-control bg-layer-3 inset-ring-hairline inset-ring-border",
    ),
    (
        "CardPiles.top",
        "a pile's top card; an empty pile is only an outline",
        "rounded-control bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border-strong group-data-empty/stack:bg-none group-data-empty/stack:bg-transparent group-data-empty/stack:shadow-none group-data-empty/stack:inset-ring-regular group-data-empty/stack:inset-ring-border",
    ),
    ("CardPiles.icon", "a pile's glyph", "text-fg-muted"),
    (
        "CardPiles.count",
        "a pile's count tag; red for the discard pile",
        "rounded-control bg-fg text-fg-inverse font-display text-base font-bold tabular-nums shadow-plate group-data-kind-discard/pile:bg-none group-data-kind-discard/pile:bg-danger group-data-empty/stack:bg-none group-data-empty/stack:text-fg-muted",
    ),
];
