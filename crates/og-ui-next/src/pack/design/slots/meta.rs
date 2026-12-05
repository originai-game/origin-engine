//! Meta screens: achievements, chat, quests, daily rewards, friends, inbox, news, pass, profile, reveal and shop.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Reveal.root",
        "the reward ceremony's own ink and states, over its stage",
        "text-stage-fg disabled:text-stage-muted",
    ),
    (
        "Reveal.stage",
        "the dark spotlight stage behind the ceremony",
        "rounded-panel bg-stage bg-radial from-stage-raised via-stage to-stage",
    ),
    (
        "Reveal.kicker",
        "where the rewards come from",
        "text-base font-semibold text-stage-muted",
    ),
    (
        "Reveal.title",
        "the ceremony's title",
        "font-display text-display-sm font-bold uppercase tracking-md leading-tight text-stage-fg text-shadow-lift",
    ),
    (
        "Reveal.body",
        "the line under the sealed prize",
        "text-lg text-stage-muted",
    ),
    (
        "Reveal.status",
        "the opening or loading words",
        "font-display text-2xl font-bold uppercase tracking-md text-gold animate-pulse",
    ),
    (
        "Reveal.rays",
        "the turning rays behind the prize",
        "rounded-full bg-conic from-gold/30 via-transparent via-8% to-transparent opacity-soft animate-[spin_20000ms]",
    ),
    (
        "Reveal.glow",
        "the radial light behind the prize, by its rarity",
        "rounded-full bg-radial from-gold/45 via-gold/12 to-transparent to-70%",
    ),
    (
        "Reveal.glow.common",
        "the radial light behind the prize, by its rarity, common",
        "from-common/45 via-common/12",
    ),
    (
        "Reveal.glow.uncommon",
        "the radial light behind the prize, by its rarity, uncommon",
        "from-uncommon/45 via-uncommon/12",
    ),
    (
        "Reveal.glow.rare",
        "the radial light behind the prize, by its rarity, rare",
        "from-rare/45 via-rare/12",
    ),
    (
        "Reveal.glow.epic",
        "the radial light behind the prize, by its rarity, epic",
        "from-epic/45 via-epic/12",
    ),
    (
        "Reveal.glow.legendary",
        "the radial light behind the prize, by its rarity, legendary",
        "from-legendary/45 via-legendary/12",
    ),
    (
        "Reveal.glow.mythic",
        "the radial light behind the prize, by its rarity, mythic",
        "from-mythic/45 via-mythic/12",
    ),
    (
        "Reveal.emblem",
        "the prize medallion, by its rarity",
        "clip-octagon bg-linear-to-b from-gold/60 to-shade-deep surface-bevel surface-lip inset-ring-thick inset-ring-gold shadow-glow-lg shadow-gold/55 text-stage-fg",
    ),
    (
        "Reveal.emblem.common",
        "the prize medallion, by its rarity, common",
        "from-common/60 inset-ring-common shadow-common/55",
    ),
    (
        "Reveal.emblem.uncommon",
        "the prize medallion, by its rarity, uncommon",
        "from-uncommon/60 inset-ring-uncommon shadow-uncommon/55",
    ),
    (
        "Reveal.emblem.rare",
        "the prize medallion, by its rarity, rare",
        "from-rare/60 inset-ring-rare shadow-rare/55",
    ),
    (
        "Reveal.emblem.epic",
        "the prize medallion, by its rarity, epic",
        "from-epic/60 inset-ring-epic shadow-epic/55",
    ),
    (
        "Reveal.emblem.legendary",
        "the prize medallion, by its rarity, legendary",
        "from-legendary/60 inset-ring-legendary shadow-legendary/55",
    ),
    (
        "Reveal.emblem.mythic",
        "the prize medallion, by its rarity, mythic",
        "from-mythic/60 inset-ring-mythic shadow-mythic/55",
    ),
    (
        "Reveal.emblem-idle",
        "the prize waiting to be opened",
        "animate-breathe",
    ),
    (
        "Reveal.emblem-charge",
        "the prize charging and bursting open",
        "animate-charge",
    ),
    ("Reveal.emblem-icon", "the prize's icon", "text-stage-fg"),
    (
        "Reveal.reward",
        "a reward card's press target and motion",
        "transition duration-control hover:-translate-y-xxs hover:bg-transparent hover:shadow-none",
    ),
    (
        "Reveal.card",
        "a reward card: an opaque dark card so its art reads on any theme",
        "corner-cut rounded-card bg-linear-to-b from-stage-raised to-stage-surface surface-bevel shadow-float",
    ),
    (
        "Reveal.card-glow",
        "the light rising in a reward card, by its rarity",
        "bg-linear-to-t from-common/30 via-transparent to-transparent",
    ),
    (
        "Reveal.card-glow.common",
        "the light rising in a reward card, by its rarity, common",
        "from-common/45",
    ),
    (
        "Reveal.card-glow.uncommon",
        "the light rising in a reward card, by its rarity, uncommon",
        "from-uncommon/45",
    ),
    (
        "Reveal.card-glow.rare",
        "the light rising in a reward card, by its rarity, rare",
        "from-rare/45",
    ),
    (
        "Reveal.card-glow.epic",
        "the light rising in a reward card, by its rarity, epic",
        "from-epic/45",
    ),
    (
        "Reveal.card-glow.legendary",
        "the light rising in a reward card, by its rarity, legendary",
        "from-legendary/45",
    ),
    (
        "Reveal.card-glow.mythic",
        "the light rising in a reward card, by its rarity, mythic",
        "from-mythic/45",
    ),
    (
        "Reveal.card-foot",
        "a reward card's name strip",
        "bg-shade-deep/60",
    ),
    ("Reveal.reward-icon", "a reward's icon", "text-stage-fg"),
    (
        "Reveal.reward-amount",
        "a reward's amount",
        "font-display text-3xl font-bold tabular-nums text-stage-fg text-shadow-lift",
    ),
    (
        "Reveal.reward-name",
        "a reward's name",
        "font-display text-lg font-bold leading-tight text-stage-fg",
    ),
    (
        "Reveal.reward-tier",
        "a reward's rarity in words",
        "text-sm font-bold uppercase tracking-md text-stage-muted text-shadow-lift",
    ),
    (
        "Reveal.reward-tier.common",
        "a reward's rarity in words, common",
        "text-common",
    ),
    (
        "Reveal.reward-tier.uncommon",
        "a reward's rarity in words, uncommon",
        "text-uncommon",
    ),
    (
        "Reveal.reward-tier.rare",
        "a reward's rarity in words, rare",
        "text-rare",
    ),
    (
        "Reveal.reward-tier.epic",
        "a reward's rarity in words, epic",
        "text-epic",
    ),
    (
        "Reveal.reward-tier.legendary",
        "a reward's rarity in words, legendary",
        "text-legendary",
    ),
    (
        "Reveal.reward-tier.mythic",
        "a reward's rarity in words, mythic",
        "text-mythic",
    ),
    (
        "Reveal.new",
        "the New banner on a fresh reward",
        "font-display text-sm font-bold uppercase tracking-md corner-cut bg-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "Reveal.total",
        "the game's total under the rewards",
        "font-display text-3xl font-bold tabular-nums text-gold text-shadow-lift",
    ),
    (
        "Shop.root",
        "the storefront's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Shop.header",
        "the storefront's header and its rule",
        "border-b-regular border-accent/40",
    ),
    (
        "Shop.kicker",
        "the place the shop belongs to",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "Shop.title",
        "the storefront's title",
        "font-display text-3xl font-bold uppercase tracking-md leading-tight text-fg text-shadow-lift",
    ),
    (
        "Shop.refresh",
        "the rotation clock",
        "text-sm font-semibold tabular-nums text-fg-muted",
    ),
    ("Shop.wallet-icon", "a wallet currency's icon", "text-gold"),
    (
        "Shop.wallet-amount",
        "a wallet currency's amount",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "Shop.offer",
        "an offer card's motion",
        "transition duration-control hover:-translate-y-xxs",
    ),
    ("Shop.offer-hover", "an offer card's hover ground", ""),
    (
        "Shop.offer-hover.buyable",
        "an offer card's hover ground while it can be bought",
        "hover:shadow-raise-hover hover:brightness-105",
    ),
    (
        "Shop.offer-art",
        "an offer's art window",
        "rounded-card text-fg",
    ),
    (
        "Shop.offer-glow",
        "an offer's rarity light, rising from the art's foot",
        "bg-linear-to-t from-common to-transparent opacity-soft group-data-tier-uncommon/offer:from-uncommon group-data-tier-rare/offer:from-rare group-data-tier-epic/offer:from-epic group-data-tier-legendary/offer:from-legendary group-data-tier-mythic/offer:from-mythic",
    ),
    ("Shop.offer-picture", "an offer's icon or picture", ""),
    (
        "Shop.offer-picture.refused",
        "an offer's picture while it cannot be bought",
        "grayscale opacity-dim",
    ),
    (
        "Shop.offer-badge",
        "an offer's corner badge",
        "font-display font-bold uppercase tracking-md tabular-nums",
    ),
    (
        "Shop.offer-name",
        "an offer's name",
        "font-display text-xl font-bold leading-tight text-fg group-data-refused/offer:text-fg-muted",
    ),
    (
        "Shop.featured-name",
        "a featured offer's name",
        "font-display text-3xl font-bold uppercase leading-tight text-fg",
    ),
    (
        "Shop.offer-detail",
        "an offer's detail line",
        "text-sm text-fg-muted",
    ),
    (
        "Shop.price-row",
        "an offer's price row and its rule",
        "border-t border-border-muted",
    ),
    ("Shop.price", "a price", "text-fg data-short:text-danger"),
    (
        "Shop.amount",
        "a price's figure",
        "font-display text-2xl font-bold tabular-nums",
    ),
    (
        "Shop.amount.featured",
        "a featured offer's price figure",
        "text-3xl",
    ),
    (
        "Shop.was",
        "a struck-through former price",
        "line-through text-base font-semibold text-fg-muted",
    ),
    (
        "Shop.selected-ring",
        "the ring round the selected offer",
        "rounded-card inset-ring-regular inset-ring-accent shadow-glow-sm shadow-accent/40",
    ),
    ("Shop.error-icon", "the error's icon", "text-danger"),
    ("Shop.error", "the error's words", "text-lg text-fg"),
];
