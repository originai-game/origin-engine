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
        "text-fg-subtle",
    ),
    (
        "Avatar.ring",
        "the awarded frame lit round the portrait",
        "border-thick border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-edge)_45%,var(--color-edge-lo))] shadow-plate",
    ),
    (
        "Avatar.ring.gold",
        "a gold awarded frame",
        "@Surface.slot.selected rounded-full",
    ),
    (
        "Avatar.ring.epic",
        "an epic awarded frame",
        "@Surface.rim.epic shadow-glow shadow-epic/45",
    ),
    (
        "Avatar.ring.legendary",
        "a legendary awarded frame",
        "@Surface.rim.legendary shadow-glow shadow-legendary/45",
    ),
    (
        "Avatar.ring.mythic",
        "a mythic awarded frame",
        "@Surface.rim.mythic shadow-glow-lg shadow-mythic/50",
    ),
    (
        "Avatar.light",
        "the status light on the portrait's rim",
        "@Surface.mark bg-fg-subtle",
    ),
    (
        "Avatar.light.online",
        "the status light while online",
        "bg-success",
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
        "@Surface.plate rounded-control inset-ring-accent-border @Type.figure text-sm text-accent-ink",
    ),
    (
        "Avatar.name",
        "the name under the portrait",
        "@Type.label text-lg text-fg",
    ),
    ("Avatar.status", "presence in words", "@Type.kicker"),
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
        "@Surface.plate disabled:text-fg-subtle transition duration-control hover:-translate-y-xxs",
    ),
    (
        "Card.button",
        "the card's press target when it opens",
        "rounded-card focus-visible:inset-ring-regular focus-visible:inset-ring-focus",
    ),
    (
        "Card.image",
        "the card's art window",
        "bg-tile inset-shadow-sunk",
    ),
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
        "@Type.title text-2xl tracking-md leading-tight",
    ),
    (
        "Card.badge",
        "the corner banner",
        "@Surface.tag @Type.label text-xs text-accent-ink",
    ),
    (
        "Card.body",
        "the card's body text",
        "text-base text-fg-muted",
    ),
    (
        "Currency.root",
        "the currency readout's own ink and states, over its plate",
        "@Surface.well rounded-capsule disabled:text-fg-subtle",
    ),
    (
        "Currency.name",
        "the resource's name",
        "@Type.kicker text-fg-muted",
    ),
    ("Currency.amount", "the amount", "@Type.figure text-2xl"),
    (
        "Currency.capacity",
        "the capacity",
        "@Type.figure text-sm text-fg-muted",
    ),
    (
        "Currency.full",
        "the Full tag",
        "@Type.kicker text-warn animate-pop",
    ),
    (
        "Currency.rate",
        "the earning rate chip",
        "@Type.figure text-sm text-success",
    ),
    (
        "Currency.status",
        "Loading or Unavailable",
        "@Type.label text-base text-fg-muted",
    ),
    (
        "EmptyState.root",
        "the empty state's own ink, bevelled plate and entrance",
        "disabled:text-fg-subtle transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "EmptyState.icon-well",
        "the emblem's octagon medallion",
        "@Surface.slot rotate-45 rounded-control",
    ),
    (
        "EmptyState.icon",
        "the emblem's icon",
        "text-fg-muted grayscale opacity-muted",
    ),
    (
        "EmptyState.title",
        "the empty state's title",
        "@Type.label text-lg text-fg-muted",
    ),
    (
        "EmptyState.body",
        "why the area is empty",
        "text-base text-fg-subtle",
    ),
    (
        "EmptyState.hint",
        "the next step, quieter",
        "text-sm text-fg-subtle",
    ),
    (
        "GameTile.tile",
        "the tile's hover, focus and motion",
        "transition duration-control hover:brightness-110 hover:-translate-y-xxs focus-visible:inset-ring-regular focus-visible:inset-ring-focus",
    ),
    (
        "GameTile.tile-state",
        "the tile's active, empty, locked and disabled looks over the pack's tile",
        "data-selected:@Surface.slot.selected data-active:ring-regular data-active:ring-accent data-active:shadow-glow-sm disabled:opacity-muted data-locked:opacity-100",
    ),
    (
        "GameTile.glow",
        "the rarity's light rising from the tile's foot",
        "bg-linear-to-t from-transparent to-transparent to-75%",
    ),
    (
        "GameTile.glow.common",
        "the rarity's light rising from the tile's foot, common",
        "from-common/25",
    ),
    (
        "GameTile.glow.uncommon",
        "the rarity's light rising from the tile's foot, uncommon",
        "from-uncommon/45",
    ),
    (
        "GameTile.glow.rare",
        "the rarity's light rising from the tile's foot, rare",
        "from-rare/45",
    ),
    (
        "GameTile.glow.epic",
        "the rarity's light rising from the tile's foot, epic",
        "from-epic/45",
    ),
    (
        "GameTile.glow.legendary",
        "the rarity's light rising from the tile's foot, legendary",
        "from-legendary/50",
    ),
    (
        "GameTile.glow.mythic",
        "the rarity's light rising from the tile's foot, mythic",
        "from-mythic/50",
    ),
    (
        "GameTile.empty-well",
        "an empty slot's recessed well",
        "@Surface.well rounded-control",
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
        "@Type.figure text-xl text-stroke-3 text-stroke-outline text-stage-fg",
    ),
    (
        "GameTile.lock-veil",
        "the veil over a locked tile",
        "bg-scrim/50",
    ),
    (
        "GameTile.lock-icon",
        "the lock over a locked tile",
        "text-fg-muted grayscale opacity-muted",
    ),
    (
        "GameTile.hotkey",
        "the hotkey glyph",
        "@Surface.key min-w-4 text-xs leading-none tabular-nums",
    ),
    (
        "GameTile.charges",
        "the charges figure",
        "@Type.figure text-sm text-stroke-3 text-stroke-outline text-stage-fg",
    ),
    (
        "GameTile.equipped",
        "the gold equipped mark",
        "@Surface.mark size-3",
    ),
    (
        "GameTile.cost",
        "a cost figure",
        "@Type.figure text-sm text-stroke-3 text-stroke-outline text-stage-fg",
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
        "@Type.figure text-base text-stroke-3 text-stroke-outline text-stage-fg",
    ),
    (
        "GameTile.reticle",
        "the selection reticle's corners",
        "border-accent-hi",
    ),
    (
        "GameTile.caption",
        "the tile's caption",
        "@Type.label text-sm text-fg",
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
        "@Type.label text-xs text-fg-subtle",
    ),
    (
        "Pips.loading",
        "the pips' loading message",
        "@Type.label text-xs text-fg-muted",
    ),
    (
        "Pips.disabled",
        "the disabled chip",
        "@Type.kicker text-fg-subtle",
    ),
    (
        "Spinner.track",
        "the loader's dim rune track",
        "rounded-full border-thick border-track shadow-sunk",
    ),
    (
        "Spinner.track.stage",
        "the loader's track over the scene",
        "border-outline",
    ),
    (
        "Spinner.arc",
        "the gold arc running round the track",
        "rounded-full border-thick border-transparent border-t-accent border-e-accent animate-spin",
    ),
    (
        "Spinner.inner",
        "the counter-turning inner arc",
        "rounded-full border-regular border-transparent border-b-accent-lo animate-[spin_1600ms]",
    ),
    (
        "Spinner.core",
        "the breathing diamond core",
        "@Surface.mark animate-breathe",
    ),
    (
        "ErrorState.root",
        "the error state's own ink, bevelled plate and entrance",
        "disabled:text-fg-subtle transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "ErrorState.icon-well",
        "the crimson warning medallion",
        "@Surface.slot rotate-45 rounded-control border-gradient-[linear-gradient(180deg,var(--color-danger-hi),var(--color-danger-lo))]",
    ),
    ("ErrorState.icon", "the warning's icon", "text-danger"),
    (
        "ErrorState.title",
        "the error state's title",
        "@Type.label text-lg text-fg",
    ),
    (
        "ErrorState.body",
        "the game's explanation",
        "text-base text-fg-muted",
    ),
    (
        "ErrorState.code",
        "the support code",
        "@Type.figure text-xs tracking-md text-fg-muted",
    ),
    (
        "GameTile.empty-mark",
        "the dull diamond at the heart of an empty slot",
        "@Surface.mark size-1.5 bg-rim-strong opacity-quiet",
    ),
    (
        "GameTile.equipped-tab",
        "the gilt tab that carries the game's equipped words in place of the diamond",
        "@Surface.face @Surface.face.accent rounded-control @Type.label text-2xs",
    ),
    (
        "Currency.root.plain",
        "the bare icon and figure, with no capsule",
        "bg-transparent shadow-none",
    ),
    (
        "Currency.amount.compact",
        "the amount on the one-line capsule",
        "text-xl",
    ),
    (
        "Currency.rate.drain",
        "a rate whose sign is minus",
        "text-danger",
    ),
    (
        "Pips.spent",
        "a unit's icon while it is spent: the empty silhouette under the fill",
        "grayscale opacity-muted",
    ),
    (
        "Pips.socket",
        "the sunk diamond socket a mark unit fills",
        "@Surface.well rounded-none rotate-45",
    ),
    (
        "Pips.mark",
        "a mark unit's filled diamond, in the fill's colour",
        "@Surface.mark bg-current",
    ),
    (
        "Currency.amount.plain",
        "the bare amount, outlined so it reads on any ground",
        "text-xl @Type.stage",
    ),
];
