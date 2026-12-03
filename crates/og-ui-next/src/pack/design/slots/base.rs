//! Base pieces: avatars, cards, currency, empty and error states, tiles, list items, pips, ribbons, loaders and ratings.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Avatar.root",
        "the avatar's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    ("Avatar.portrait", "the portrait's clip", "rounded-full"),
    (
        "Avatar.placeholder",
        "the stand-in icon when there is no picture",
        "text-fg-muted",
    ),
    (
        "Avatar.ring",
        "the awarded frame lit round the portrait",
        "rounded-full ring-thick ring-rim-strong",
    ),
    (
        "Avatar.ring.gold",
        "a gold awarded frame",
        "ring-gold shadow-glow-sm shadow-gold/50",
    ),
    (
        "Avatar.ring.epic",
        "an epic awarded frame",
        "ring-epic shadow-glow-md shadow-epic/55",
    ),
    (
        "Avatar.ring.legendary",
        "a legendary awarded frame",
        "ring-legendary shadow-glow-md shadow-legendary/60",
    ),
    (
        "Avatar.ring.mythic",
        "a mythic awarded frame",
        "ring-mythic shadow-glow-lg shadow-mythic/60",
    ),
    (
        "Avatar.light",
        "the status light on the portrait's rim",
        "rounded-full ring-regular ring-surface bg-fg-subtle",
    ),
    (
        "Avatar.light.online",
        "the status light while online",
        "bg-success shadow-glow-sm shadow-success/60",
    ),
    (
        "Avatar.light.away",
        "the status light while away",
        "bg-warn",
    ),
    (
        "Avatar.light.busy",
        "the status light while busy",
        "bg-danger",
    ),
    (
        "Avatar.light.offline",
        "the status light while offline",
        "bg-fg-subtle",
    ),
    (
        "Avatar.level",
        "the level on a gold hex badge across the portrait's foot",
        "clip-hex bg-linear-to-b from-gold-hi to-gold-fill text-gold-fill-fg surface-bevel shadow-glow-sm shadow-gold/50 font-display text-lg font-bold tabular-nums",
    ),
    (
        "Avatar.name",
        "the name under the portrait",
        "font-display text-lg font-bold leading-tight text-fg",
    ),
    (
        "Avatar.status",
        "presence in words",
        "text-sm font-semibold",
    ),
    (
        "Avatar.status-ink",
        "presence words while offline",
        "text-fg-muted",
    ),
    (
        "Avatar.status-ink.online",
        "presence words while online",
        "text-success",
    ),
    (
        "Avatar.status-ink.away",
        "presence words while away",
        "text-warn",
    ),
    (
        "Avatar.status-ink.busy",
        "presence words while busy",
        "text-danger",
    ),
    (
        "Avatar.loading",
        "the loading words",
        "text-sm text-fg-muted",
    ),
    (
        "Card.root",
        "the card's own ink and states, over its frame",
        "disabled:text-fg-subtle transition duration-control hover:-translate-y-xxs",
    ),
    (
        "Card.button",
        "the card's press target when it opens",
        "rounded-panel focus-visible:inset-ring-regular focus-visible:inset-ring-focus",
    ),
    ("Card.image", "the card's art window", "bg-tile"),
    (
        "Card.glow",
        "the light rising in the card's art, by rarity",
        "bg-linear-to-t from-transparent via-transparent to-transparent",
    ),
    (
        "Card.glow.common",
        "the light rising in the card's art, by rarity, common",
        "from-common/45",
    ),
    (
        "Card.glow.uncommon",
        "the light rising in the card's art, by rarity, uncommon",
        "from-uncommon/45",
    ),
    (
        "Card.glow.rare",
        "the light rising in the card's art, by rarity, rare",
        "from-rare/45",
    ),
    (
        "Card.glow.epic",
        "the light rising in the card's art, by rarity, epic",
        "from-epic/45",
    ),
    (
        "Card.glow.legendary",
        "the light rising in the card's art, by rarity, legendary",
        "from-legendary/45",
    ),
    (
        "Card.glow.mythic",
        "the light rising in the card's art, by rarity, mythic",
        "from-mythic/45",
    ),
    ("Card.icon", "the card's icon in place of art", "text-fg"),
    (
        "Card.shade",
        "the shade under the title at the art's foot",
        "bg-linear-to-t from-shade-deep to-transparent",
    ),
    (
        "Card.title",
        "the card's title over its art",
        "font-display text-2xl font-bold uppercase leading-tight text-fg text-shadow-lift",
    ),
    (
        "Card.badge",
        "the corner banner",
        "font-display text-sm font-bold uppercase tracking-md corner-cut bg-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "Card.body",
        "the card's body text",
        "text-base text-fg-muted",
    ),
    (
        "Currency.root",
        "the currency readout's own ink and states, over its plate",
        "disabled:text-fg-subtle",
    ),
    (
        "Currency.icon-well",
        "the coin socket overlapping the plate's start",
        "rounded-full bg-linear-to-b from-raised-hi to-raised-lo surface-bevel shadow-raise inset-ring-hairline inset-ring-gold-border",
    ),
    (
        "Currency.name",
        "the resource's name",
        "text-xs font-semibold text-fg-muted",
    ),
    (
        "Currency.amount",
        "the amount",
        "font-display text-2xl font-bold tabular-nums leading-none text-fg",
    ),
    (
        "Currency.capacity",
        "the capacity",
        "text-sm tabular-nums text-fg-muted",
    ),
    (
        "Currency.full",
        "the Full tag",
        "text-xs font-bold uppercase tracking-md corner-cut bg-warn text-warn-fg animate-pop",
    ),
    (
        "Currency.rate",
        "the earning rate chip",
        "text-sm font-semibold rounded-control bg-raised-lo text-success inset-ring-hairline inset-ring-border",
    ),
    (
        "Currency.status",
        "Loading or Unavailable",
        "text-lg font-semibold text-fg-muted",
    ),
    (
        "EmptyState.root",
        "the empty state's own ink, bevelled plate and entrance",
        "text-fg bg-linear-to-b from-plate-hi/90 to-plate-lo/90 surface-bevel shadow-plate disabled:text-fg-subtle transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "EmptyState.glow",
        "the soft light behind the emblem",
        "rounded-full bg-radial from-accent/25 via-accent/6 to-transparent to-70%",
    ),
    (
        "EmptyState.icon-well",
        "the emblem's octagon medallion",
        "clip-octagon bg-linear-to-b from-raised-hi to-raised-lo surface-bevel surface-lip shadow-raise",
    ),
    ("EmptyState.icon", "the emblem's icon", "text-fg-muted"),
    (
        "EmptyState.title",
        "the empty state's title",
        "font-display text-3xl font-bold uppercase tracking-md text-fg",
    ),
    (
        "EmptyState.body",
        "why the area is empty",
        "text-lg text-fg-muted",
    ),
    (
        "EmptyState.hint",
        "the next step, quieter",
        "text-base text-fg-subtle",
    ),
    (
        "ErrorState.root",
        "the error state's own ink, bevelled plate and entrance",
        "text-fg bg-linear-to-b from-plate-hi/90 to-plate-lo/90 surface-bevel shadow-plate disabled:text-fg-subtle transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "ErrorState.glow",
        "the red light behind the warning",
        "rounded-full bg-radial from-danger/30 via-danger/8 to-transparent to-70%",
    ),
    (
        "ErrorState.icon-well",
        "the crimson warning medallion",
        "clip-octagon bg-linear-to-b from-danger-hi to-danger-lo surface-bevel surface-lip shadow-glow-md shadow-danger/45",
    ),
    (
        "ErrorState.icon",
        "the warning's icon",
        "text-danger-fill-fg",
    ),
    (
        "ErrorState.title",
        "the error state's title",
        "font-display text-3xl font-bold uppercase tracking-md text-fg",
    ),
    (
        "ErrorState.body",
        "the game's explanation",
        "text-lg text-fg-muted",
    ),
    (
        "ErrorState.code",
        "the support code",
        "text-sm font-semibold tabular-nums rounded-control bg-well text-fg-muted",
    ),
    (
        "GameTile.tile",
        "the tile's hover, focus and motion",
        "transition duration-control hover:brightness-110 hover:-translate-y-xxs focus-visible:inset-ring-regular focus-visible:inset-ring-focus",
    ),
    (
        "GameTile.tile-state",
        "the tile's active, empty, locked and disabled looks over the pack's tile",
        "data-active:ring-regular data-active:ring-accent data-active:shadow-glow-sm data-active:shadow-accent/50 data-empty:bg-well data-empty:shadow-sunk data-locked:opacity-quiet disabled:opacity-muted",
    ),
    (
        "GameTile.glow",
        "the rarity's light rising from the tile's foot",
        "bg-linear-to-t from-transparent to-transparent",
    ),
    (
        "GameTile.glow.common",
        "the rarity's light rising from the tile's foot, common",
        "from-common/40",
    ),
    (
        "GameTile.glow.uncommon",
        "the rarity's light rising from the tile's foot, uncommon",
        "from-uncommon/40",
    ),
    (
        "GameTile.glow.rare",
        "the rarity's light rising from the tile's foot, rare",
        "from-rare/40",
    ),
    (
        "GameTile.glow.epic",
        "the rarity's light rising from the tile's foot, epic",
        "from-epic/40",
    ),
    (
        "GameTile.glow.legendary",
        "the rarity's light rising from the tile's foot, legendary",
        "from-legendary/40",
    ),
    (
        "GameTile.glow.mythic",
        "the rarity's light rising from the tile's foot, mythic",
        "from-mythic/40",
    ),
    (
        "GameTile.empty-well",
        "an empty slot's recessed well",
        "rounded-control bg-well shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "GameTile.placeholder",
        "the faint silhouette in an empty slot",
        "text-fg-subtle opacity-faint",
    ),
    (
        "GameTile.face-veil",
        "the face while it cools down or cannot be afforded",
        "",
    ),
    (
        "GameTile.face-veil.veiled",
        "the face while cooling down or unaffordable",
        "opacity-veil",
    ),
    ("GameTile.face-tint", "the face's tint", ""),
    (
        "GameTile.face-tint.disabled",
        "the face while disabled",
        "grayscale",
    ),
    (
        "GameTile.cooldown-text",
        "the cooldown figure",
        "tabular-nums",
    ),
    (
        "GameTile.lock-veil",
        "the veil over a locked tile",
        "bg-scrim/50",
    ),
    (
        "GameTile.lock-icon",
        "the lock over a locked tile",
        "text-gold",
    ),
    (
        "GameTile.hotkey",
        "the hotkey glyph",
        "font-display text-sm font-bold tabular-nums leading-none",
    ),
    (
        "GameTile.charges",
        "the charges figure",
        "tabular-nums leading-none",
    ),
    (
        "GameTile.equipped",
        "the gold equipped mark",
        "clip-hex bg-linear-to-b from-gold-hi to-gold-fill text-gold-fill-fg font-display text-sm font-bold shadow-glow-sm shadow-gold/50",
    ),
    (
        "GameTile.cost",
        "a cost figure",
        "tabular-nums leading-none",
    ),
    ("GameTile.cost-ink", "the cost badge's ink", ""),
    (
        "GameTile.cost-ink.unaffordable",
        "the cost badge's ink while unaffordable",
        "text-danger",
    ),
    (
        "GameTile.count",
        "a stack count",
        "font-display text-sm font-bold tabular-nums leading-none",
    ),
    (
        "GameTile.reticle",
        "the selection reticle's corners",
        "border-gold-hi",
    ),
    (
        "GameTile.caption",
        "the tile's caption",
        "text-sm font-semibold text-fg",
    ),
    (
        "ListItem.row",
        "a list entry: a bevelled plate, hover and motion",
        "corner-cut rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong text-fg transition duration-control hover:brightness-110 aria-pressed:bg-linear-to-b disabled:opacity-muted",
    ),
    (
        "ListItem.row.selected",
        "the chosen entry: a lit gold rim",
        "inset-ring-regular inset-ring-gold aria-pressed:inset-ring-gold shadow-glow-sm shadow-gold/40",
    ),
    (
        "ListItem.edge",
        "the entry's start edge, by rarity",
        "bg-transparent",
    ),
    (
        "ListItem.edge.common",
        "the entry's start edge, by rarity, common",
        "bg-common",
    ),
    (
        "ListItem.edge.uncommon",
        "the entry's start edge, by rarity, uncommon",
        "bg-uncommon",
    ),
    (
        "ListItem.edge.rare",
        "the entry's start edge, by rarity, rare",
        "bg-rare",
    ),
    (
        "ListItem.edge.epic",
        "the entry's start edge, by rarity, epic",
        "bg-epic",
    ),
    (
        "ListItem.edge.legendary",
        "the entry's start edge, by rarity, legendary",
        "bg-legendary",
    ),
    (
        "ListItem.edge.mythic",
        "the entry's start edge, by rarity, mythic",
        "bg-mythic",
    ),
    ("ListItem.image", "the entry's portrait socket", "text-fg"),
    (
        "ListItem.title",
        "the entry's name",
        "font-display text-xl font-bold leading-tight text-fg",
    ),
    (
        "ListItem.subtitle",
        "the entry's subtitle",
        "text-sm leading-snug text-fg-muted",
    ),
    (
        "ListItem.badge",
        "the entry's tag",
        "text-xs font-bold uppercase tracking-md corner-cut bg-gold text-gold-fg",
    ),
    (
        "ListItem.value",
        "the entry's figure",
        "font-display text-2xl font-bold tabular-nums text-fg",
    ),
    (
        "ListItem.check",
        "the chosen mark",
        "rounded-full bg-gold text-gold-fg animate-pop",
    ),
    (
        "Pips.root",
        "the pips' own ink and states",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Pips.icon",
        "the pips' icons",
        "group-data-off/pips:text-fg-muted",
    ),
    (
        "Pips.empty",
        "the pips' empty message",
        "text-sm text-fg-muted",
    ),
    (
        "Pips.loading",
        "the pips' loading message",
        "text-sm text-fg-muted",
    ),
    (
        "Pips.disabled",
        "the disabled chip",
        "text-sm rounded-capsule bg-raised-lo inset-ring-hairline inset-ring-border text-fg",
    ),
    (
        "Pips.disabled-text",
        "the disabled chip's words",
        "font-semibold",
    ),
    (
        "Ribbon.root",
        "the ribbon's holder",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Ribbon.strip",
        "the ribbon's strip: ground, ink, tone and entrance",
        "font-display text-sm font-bold uppercase tracking-md bg-linear-to-b from-accent-hi to-accent-lo text-accent-fill-fg surface-bevel shadow-plate data-tone-success:bg-none data-tone-success:bg-success data-tone-success:text-success-fg data-tone-warn:bg-none data-tone-warn:bg-warn data-tone-warn:text-warn-fg data-tone-danger:bg-none data-tone-danger:bg-danger data-tone-danger:text-danger-fg data-tone-info:bg-none data-tone-info:bg-info data-tone-info:text-info-fg data-play-stamp:animate-stamp transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "Spinner.track",
        "the loader's dim rune track",
        "rounded-full border-thick border-track",
    ),
    (
        "Spinner.track.stage",
        "the loader's track over the scene",
        "border-stage-border",
    ),
    (
        "Spinner.arc",
        "the gold arc running round the track",
        "rounded-full border-thick border-transparent border-t-gold border-e-gold animate-spin",
    ),
    (
        "Spinner.arc.stage",
        "the arc over the scene",
        "border-t-stage-fg border-e-stage-fg",
    ),
    (
        "Spinner.inner",
        "the counter-turning inner arc",
        "rounded-full border-regular border-transparent border-b-accent animate-[spin_1600ms]",
    ),
    (
        "Spinner.core",
        "the breathing diamond core",
        "clip-diamond bg-gold shadow-glow-sm shadow-gold/60 animate-breathe",
    ),
    (
        "StarRating.root",
        "the star rating's own ink and states",
        "text-fg disabled:text-fg-subtle",
    ),
    ("StarRating.cell", "a star's place", ""),
    (
        "StarRating.cell.lit",
        "a lit star's entrance",
        "data-lit:animate-stamp",
    ),
    (
        "StarRating.glow",
        "the glow behind a lit star",
        "rounded-full bg-radial from-gold/45 to-transparent to-70%",
    ),
    (
        "StarRating.star",
        "a star",
        "transition-transform duration-instant",
    ),
    (
        "StarRating.star.dim",
        "an unearned star: a dark socket",
        "text-shade-deep opacity-muted",
    ),
    (
        "StarRating.star.lit",
        "an earned star: gold",
        "text-gold text-shadow-lift",
    ),
];
