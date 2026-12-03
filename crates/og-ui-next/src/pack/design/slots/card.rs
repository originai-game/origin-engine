//! Card games: card faces, hand, piles, collection, deck list and rewards.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "CardCollection.frame",
        "the collection's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "CardCollection.header",
        "the collection's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "CardCollection.title",
        "the collection's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "CardCollection.filter-count",
        "a filter tab's card count",
        "text-sm font-bold tabular-nums opacity-soft",
    ),
    (
        "CardCollection.card",
        "a card in the grid: its lift on hover and press",
        "rounded-card transition duration-control hover:-translate-y-xxs hover:scale-lift active:scale-press focus-visible:ring-regular focus-visible:ring-focus",
    ),
    (
        "CardCollection.card.selected",
        "the card shown in detail: a gold rim and glow",
        "ring-thick ring-gold shadow-glow-md shadow-gold/50",
    ),
    (
        "CardCollection.card.locked",
        "a card not owned: held still",
        "hover:translate-y-0 hover:scale-100",
    ),
    (
        "CardCollection.lock-veil",
        "the veil over a card not owned",
        "rounded-card bg-scrim",
    ),
    (
        "CardCollection.lock",
        "the lock medallion on a card not owned",
        "clip-octagon bg-linear-to-b from-raised-hi to-raised-lo surface-bevel text-gold shadow-raise",
    ),
    (
        "CardCollection.owned",
        "the copies owned on a gold medallion",
        "clip-hex bg-linear-to-b from-gold-hi to-gold-fill text-gold-fill-fg surface-bevel shadow-glow-sm shadow-gold/50 font-display text-base font-bold tabular-nums",
    ),
    (
        "CardCollection.deck-count",
        "the copies in the deck under a card",
        "w-full font-display text-sm font-bold uppercase tracking-md corner-cut rounded-control bg-well text-fg-muted",
    ),
    (
        "CardCollection.deck-count.in-deck",
        "the deck count when copies are in the deck: lit",
        "bg-accent text-accent-fg shadow-glow-sm shadow-accent/40",
    ),
    (
        "CardCollection.reason",
        "why a card cannot be added",
        "text-sm font-bold text-danger",
    ),
    (
        "CardDeckList.frame",
        "the deck list's ink when disabled",
        "disabled:text-fg-subtle",
    ),
    (
        "CardDeckList.header",
        "the deck list's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "CardDeckList.title",
        "the deck's name",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "CardDeckList.size-label",
        "the deck size caption",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "CardDeckList.size",
        "the deck size against its limit; red when over",
        "font-display text-3xl font-bold tabular-nums leading-none text-fg group-data-over/size:text-danger",
    ),
    (
        "CardDeckList.meter",
        "the deck size meter's track",
        "rounded-capsule bg-track shadow-sunk",
    ),
    (
        "CardDeckList.meter-fill",
        "the deck size meter's fill",
        "rounded-capsule bg-linear-to-r from-accent-lo to-accent-hi transition-layout duration-base",
    ),
    (
        "CardDeckList.meter-fill.over",
        "the meter's fill when over the limit",
        "from-danger-lo to-danger-hi",
    ),
    (
        "CardDeckList.curve",
        "the mana curve's well",
        "rounded-card bg-well shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "CardDeckList.curve-bar",
        "a mana curve bar",
        "rounded-t-control bg-linear-to-t from-accent-lo to-accent-hi shadow-glow-sm shadow-accent/30 transition-layout duration-base",
    ),
    (
        "CardDeckList.curve-count",
        "a curve bar's count",
        "text-sm font-bold tabular-nums text-fg",
    ),
    (
        "CardDeckList.curve-cost",
        "a curve bar's cost",
        "font-display text-base font-bold tabular-nums text-fg-muted",
    ),
    (
        "CardDeckList.entry",
        "a card strip: plate and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:brightness-110",
    ),
    (
        "CardDeckList.entry.selected",
        "the strip shown in detail",
        "inset-ring-regular inset-ring-gold shadow-glow-sm shadow-gold/40",
    ),
    (
        "CardDeckList.edge",
        "a strip's start edge, by rarity",
        "bg-common",
    ),
    (
        "CardDeckList.edge.common",
        "a strip's start edge, common",
        "bg-common",
    ),
    (
        "CardDeckList.edge.uncommon",
        "a strip's start edge, uncommon",
        "bg-uncommon",
    ),
    (
        "CardDeckList.edge.rare",
        "a strip's start edge, rare",
        "bg-rare",
    ),
    (
        "CardDeckList.edge.epic",
        "a strip's start edge, epic",
        "bg-epic",
    ),
    (
        "CardDeckList.edge.legendary",
        "a strip's start edge, legendary",
        "bg-legendary",
    ),
    (
        "CardDeckList.edge.mythic",
        "a strip's start edge, mythic",
        "bg-mythic",
    ),
    (
        "CardDeckList.type-wash",
        "the wash of the card type's colour across a strip's end",
        "bg-linear-to-l from-fg/10 to-transparent",
    ),
    (
        "CardDeckList.type-wash.attack",
        "an attack strip's wash",
        "from-danger/25",
    ),
    (
        "CardDeckList.type-wash.skill",
        "a skill strip's wash",
        "from-info/25",
    ),
    (
        "CardDeckList.type-wash.power",
        "a power strip's wash",
        "from-epic/25",
    ),
    (
        "CardDeckList.type-wash.curse",
        "a curse strip's wash",
        "from-shade-deep/40",
    ),
    (
        "CardDeckList.cost",
        "a strip's cost gem",
        "clip-octagon bg-linear-to-b from-hud-accent-hi to-hud-accent text-hud-accent-fg surface-bevel font-display text-lg font-bold tabular-nums",
    ),
    (
        "CardDeckList.name",
        "a strip's card name",
        "font-display text-lg font-bold leading-tight text-fg",
    ),
    (
        "CardDeckList.copies",
        "a strip's copy count",
        "font-display text-2xl font-bold tabular-nums text-gold",
    ),
    (
        "CardDeckList.empty",
        "the empty deck's message",
        "text-lg font-semibold text-fg-muted",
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
        "rounded-control bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border-strong group-data-empty/stack:bg-none group-data-empty/stack:bg-transparent group-data-empty/stack:shadow-none group-data-empty/stack:inset-ring-regular group-data-empty/stack:inset-ring-border",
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
