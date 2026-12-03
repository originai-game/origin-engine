//! Card games: card faces, hand, piles, collection, deck list and rewards.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "CardCollection.frame",
        "the collection's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "CardCollection.header",
        "the collection's header bar and its rule",
        "border-b border-border-muted",
    ),
    (
        "CardCollection.title",
        "the collection's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "CardCollection.filters",
        "the filter bar's rule",
        "border-b border-border-muted",
    ),
    (
        "CardCollection.filter",
        "a filter tab; data-selected is the one applied",
        "text-fg-muted data-selected:text-fg",
    ),
    (
        "CardCollection.filter-count",
        "a filter's card count",
        "tabular-nums",
    ),
    (
        "CardCollection.card",
        "a card in the grid; data-selected rings it, data-locked holds it still",
        "text-fg transition duration-control data-selected:inset-ring-regular data-selected:inset-ring-accent active:inset-ring-regular active:inset-ring-accent disabled:text-fg-subtle data-locked:scale-100",
    ),
    (
        "CardCollection.owned",
        "how many copies are owned",
        "tabular-nums",
    ),
    (
        "CardCollection.deck-count",
        "how many copies are in the deck, under a card",
        "text-xs font-bold",
    ),
    (
        "CardCollection.reason",
        "why a card cannot be added",
        "text-xs font-bold text-danger",
    ),
    (
        "CardCollection.in-deck",
        "the deck count on its chip, when copies are in the deck",
        "rounded-capsule text-info",
    ),
    (
        "CardCollection.not-in-deck",
        "the deck count when no copy is in the deck",
        "text-fg-muted",
    ),
    (
        "CardDeckList.frame",
        "the deck list's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "CardDeckList.header",
        "the deck list's header bar and its rule",
        "border-b border-border-muted",
    ),
    (
        "CardDeckList.title",
        "the deck's title",
        "font-display text-base font-bold leading-tight text-fg",
    ),
    (
        "CardDeckList.size-label",
        "the deck size caption",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "CardDeckList.size",
        "the deck size against its limit; red when over",
        "text-lg font-bold text-fg group-data-over/size:text-danger",
    ),
    (
        "CardDeckList.meter",
        "the deck size meter's track",
        "bg-track shadow-sunk",
    ),
    (
        "CardDeckList.meter-fill",
        "the deck size meter's fill; data-tone-danger when over",
        "bg-hud-accent data-tone-danger:text-danger data-tone-danger:bg-none data-tone-danger:bg-danger",
    ),
    (
        "CardDeckList.entry",
        "a deck entry, its ink by card type (data-type-*)",
        "text-rim-strong transition duration-control rounded-control data-type-attack:text-danger data-type-skill:text-info data-type-power:text-epic data-type-curse:text-fg-subtle",
    ),
    (
        "CardDeckList.cost",
        "an entry's cost",
        "bg-linear-to-b from-hud-accent-hi to-hud-accent text-hud-accent-fg font-bold",
    ),
    ("CardDeckList.name", "an entry's name", "font-semibold"),
    ("CardDeckList.copies", "an entry's copy count", "font-bold"),
    (
        "CardDeckList.step",
        "the less and more buttons beside an entry",
        "bg-raised-lo inset-ring-hairline inset-ring-border text-fg disabled:text-fg-muted",
    ),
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
        "rounded-control bg-layer-2 inset-ring-regular inset-ring-border group-data-empty/stack:bg-none group-data-empty/stack:bg-transparent group-data-empty/stack:inset-ring-regular group-data-empty/stack:inset-ring-border",
    ),
    ("CardPiles.icon", "a pile's glyph", "text-fg-muted"),
    (
        "CardPiles.count",
        "a pile's count tag; red for the discard pile",
        "rounded-control bg-fg text-fg-inverse font-display text-base font-bold tabular-nums shadow-plate group-data-kind-discard/pile:bg-none group-data-kind-discard/pile:bg-danger group-data-empty/stack:bg-none group-data-empty/stack:text-fg-muted",
    ),
    (
        "CardReward.frame",
        "the reward screen's ink",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "CardReward.kicker",
        "the line over the reward title",
        "text-xs font-semibold tracking-kicker uppercase text-fg-muted",
    ),
    (
        "CardReward.title",
        "the reward title",
        "font-display text-xl font-bold leading-tight text-fg",
    ),
    (
        "CardReward.relic-art",
        "a relic's art well",
        "bg-tile-pressed",
    ),
    ("CardReward.relic-icon", "a relic's glyph", "text-gold"),
    (
        "CardReward.relic-kind",
        "a relic's type line",
        "text-2xs font-bold tracking-label uppercase text-gold",
    ),
    (
        "CardReward.relic-name",
        "a relic's name",
        "text-base font-bold",
    ),
    (
        "CardReward.relic-text",
        "a relic's description",
        "text-caption",
    ),
];
