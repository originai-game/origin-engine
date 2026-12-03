//! Base pieces: avatars, cards, currency, empty and error states, tiles, list items, pips, ribbons and ratings.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Avatar.level",
        "the level figure in the avatar",
        "tabular-nums",
    ),
    (
        "Avatar.loading",
        "the loading message of the avatar",
        "text-caption text-fg-muted",
    ),
    (
        "Avatar.name",
        "a name in the avatar",
        "font-semibold text-caption text-fg",
    ),
    (
        "Avatar.placeholder",
        "the stand-in icon when there is no picture, in the avatar",
        "text-fg-muted",
    ),
    ("Avatar.portrait", "the portrait's clip", "rounded-capsule"),
    (
        "Avatar.ring",
        "the ring round the portrait",
        "border-focus rounded-capsule border-thick",
    ),
    (
        "Avatar.root",
        "the avatar's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Avatar.status",
        "a status line in the avatar",
        "text-caption",
    ),
    (
        "Avatar.status-badge",
        "the ring round the presence badge",
        "ring-regular ring-bg",
    ),
    (
        "Avatar.status-ink",
        "the presence words, by status",
        "text-fg-muted",
    ),
    (
        "Avatar.status-ink.away",
        "the presence words, by status while away or offline",
        "text-warn",
    ),
    (
        "Avatar.status-ink.busy",
        "the presence words, by status while busy",
        "text-danger",
    ),
    (
        "Avatar.status-ink.online",
        "the presence words, by status while online",
        "text-success",
    ),
    ("Card.body", "the card's body text", "text-fg-muted"),
    (
        "Card.button",
        "the card's corners when it opens",
        "rounded-panel focus-visible:inset-ring-regular focus-visible:inset-ring-focus",
    ),
    ("Card.image", "a picture in the card", "rounded-card"),
    (
        "Card.root",
        "the card's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Card.title",
        "the card's title",
        "font-display text-base font-bold leading-snug",
    ),
    (
        "Currency.amount",
        "an amount in the currency readout",
        "text-lg font-bold text-fg",
    ),
    (
        "Currency.amount-value",
        "the amount's figure",
        "tabular-nums",
    ),
    (
        "Currency.capacity",
        "the capacity line in the currency readout",
        "text-caption text-fg-muted",
    ),
    (
        "Currency.full",
        "the full badge",
        "bg-warn text-warn-fg font-bold text-caption rounded-capsule animate-pop",
    ),
    (
        "Currency.icon-well",
        "the well an icon sits in, in the currency readout",
        "bg-tile shadow-sunk rounded-control",
    ),
    (
        "Currency.name",
        "a name in the currency readout",
        "text-caption text-fg-muted",
    ),
    (
        "Currency.rate",
        "the earning rate chip",
        "text-caption bg-raised-lo inset-ring-hairline inset-ring-border text-fg transition duration-control rounded-control",
    ),
    ("Currency.rate-value", "the rate figure", "tabular-nums"),
    (
        "Currency.root",
        "the currency readout's own ink and states, over its frame",
        "disabled:text-fg-subtle",
    ),
    (
        "Currency.status",
        "a status line in the currency readout",
        "font-semibold text-lg text-fg-muted",
    ),
    (
        "EmptyState.body",
        "the empty state's body text",
        "text-fg-muted",
    ),
    (
        "EmptyState.hint",
        "a hint line in the empty state",
        "text-caption text-fg-muted",
    ),
    (
        "EmptyState.icon",
        "the empty state's icons",
        "text-fg-muted",
    ),
    (
        "EmptyState.icon-well",
        "the well an icon sits in, in the empty state",
        "rounded-capsule",
    ),
    (
        "EmptyState.root",
        "the empty state's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "EmptyState.title",
        "the empty state's title",
        "font-semibold text-lg text-fg",
    ),
    (
        "ErrorState.body",
        "the error state's body text",
        "text-fg-muted",
    ),
    ("ErrorState.code", "the error code", "tabular-nums"),
    (
        "ErrorState.icon",
        "the error state's icons",
        "text-danger-fg",
    ),
    (
        "ErrorState.icon-well",
        "the well an icon sits in, in the error state",
        "border-danger bg-danger text-danger-fg rounded-capsule border-regular animate-pop",
    ),
    (
        "ErrorState.root",
        "the error state's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "ErrorState.title",
        "the error state's title",
        "font-semibold text-lg text-fg",
    ),
    (
        "GameTile.caption",
        "the tile's caption",
        "text-caption text-fg-muted",
    ),
    (
        "GameTile.charges",
        "the charges figure",
        "tabular-nums leading-none",
    ),
    (
        "GameTile.check",
        "a check mark in the game tile",
        "rounded-capsule bg-accent text-accent-fg animate-pop",
    ),
    (
        "GameTile.cooldown-text",
        "the cooldown figure",
        "tabular-nums",
    ),
    (
        "GameTile.cost",
        "a cost figure in the game tile",
        "tabular-nums leading-none",
    ),
    (
        "GameTile.cost-ink",
        "the cost badge's ink in the game tile",
        "",
    ),
    (
        "GameTile.cost-ink.unaffordable",
        "the cost badge's ink in the game tile while unaffordable",
        "text-danger",
    ),
    (
        "GameTile.count",
        "a count in the game tile",
        "tabular-nums leading-none",
    ),
    (
        "GameTile.face-tint",
        "the game tile's face while disabled",
        "",
    ),
    (
        "GameTile.face-tint.disabled",
        "the game tile's face while disabled while disabled",
        "grayscale",
    ),
    (
        "GameTile.face-veil",
        "the game tile's face while it cools down or cannot be afforded",
        "",
    ),
    (
        "GameTile.face-veil.veiled",
        "the game tile's face while it cools down or cannot be afforded while cooling down or unaffordable",
        "opacity-veil",
    ),
    (
        "GameTile.hotkey",
        "the hotkey glyph",
        "tabular-nums leading-none",
    ),
    (
        "GameTile.lock-icon",
        "the lock over a locked tile",
        "text-fg",
    ),
    (
        "GameTile.lock-veil",
        "the veil over a locked tile",
        "bg-scrim/50",
    ),
    (
        "GameTile.placeholder",
        "the stand-in icon when there is no picture, in the game tile",
        "text-fg-subtle",
    ),
    (
        "GameTile.tile",
        "the tile's hover, focus and motion",
        "transition duration-control hover:brightness-105 focus-visible:inset-ring-regular focus-visible:inset-ring-focus",
    ),
    (
        "GameTile.tile-state",
        "the tile's selected, active, empty, locked and disabled looks over the pack's tile",
        "data-selected:ring-regular data-selected:ring-accent data-active:ring-regular data-active:ring-accent data-empty:bg-well data-empty:shadow-sunk data-empty:inset-ring-hairline data-empty:inset-ring-border-muted data-empty:text-fg-subtle data-locked:opacity-75 disabled:opacity-60",
    ),
    (
        "KeyValues.delta",
        "a change against what is equipped, in the key-value list",
        "tabular-nums text-fg-muted data-up:text-success data-down:text-danger",
    ),
    (
        "KeyValues.key",
        "a shortcut's key in the key-value list",
        "tracking-xs text-fg-muted",
    ),
    (
        "KeyValues.root",
        "the key-value list's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "KeyValues.row",
        "a row of the key-value list: ink, hover and motion",
        "text-fg transition duration-control border-b border-border rounded-control hover:bg-surface-hover",
    ),
    (
        "KeyValues.value",
        "a figure in the key-value list",
        "tabular-nums text-fg font-semibold",
    ),
    (
        "ListItem.check",
        "a check mark in the list item",
        "text-accent-ink animate-pop",
    ),
    (
        "ListItem.image",
        "a picture in the list item",
        "rounded-control",
    ),
    (
        "ListItem.row",
        "a row of the list item: ink, hover and motion",
        "text-fg transition duration-control rounded-control",
    ),
    (
        "ListItem.row-state",
        "a row of the list item: its states over the pack's row",
        "disabled:text-fg-subtle",
    ),
    (
        "ListItem.subtitle",
        "the list item's subtitle",
        "text-caption leading-snug group-disabled/listitem:text-fg-subtle",
    ),
    (
        "ListItem.subtitle.muted",
        "the list item's subtitle while not selected",
        "text-fg-muted",
    ),
    (
        "ListItem.title",
        "the list item's title",
        "font-semibold text-lg leading-snug text-fg group-disabled/listitem:text-fg-subtle",
    ),
    (
        "ListItem.value",
        "a figure in the list item",
        "font-semibold tabular-nums text-fg group-disabled/listitem:text-fg-subtle",
    ),
    (
        "Pagination.gap",
        "the well of the ellipsis between page numbers",
        "rounded-control",
    ),
    (
        "Pagination.gap-label",
        "the ellipsis between page numbers",
        "font-bold text-fg",
    ),
    ("Pagination.page", "a page button's type", "font-bold"),
    (
        "Pagination.page-number",
        "a page button's number",
        "tabular-nums",
    ),
    (
        "Pagination.root",
        "the pagination's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Pagination.step",
        "a previous or next step button of the pagination",
        "rounded-control",
    ),
    (
        "Pips.disabled",
        "the disabled chip",
        "text-caption bg-raised-lo inset-ring-hairline inset-ring-border text-fg transition duration-control rounded-capsule",
    ),
    (
        "Pips.disabled-text",
        "the disabled chip's words",
        "tabular-nums",
    ),
    (
        "Pips.empty",
        "the pips's empty message",
        "text-caption text-fg-muted",
    ),
    (
        "Pips.icon",
        "the pips's icons",
        "group-data-off/pips:text-fg-muted",
    ),
    (
        "Pips.loading",
        "the loading message of the pips",
        "text-caption text-fg-muted",
    ),
    (
        "Pips.root",
        "the pips's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Ribbon.root",
        "the ribbon's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Ribbon.strip",
        "the ribbon's strip: ground, ink, tone and entrance",
        "bg-accent text-accent-fg font-bold text-caption data-tone-success:bg-success data-tone-success:text-success-fg data-tone-warn:bg-warn data-tone-warn:text-warn-fg data-tone-danger:bg-danger data-tone-danger:text-danger-fg data-tone-info:bg-info data-tone-info:text-info-fg data-play-stamp:animate-stamp transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "SkeletonGroup.block",
        "a loading block",
        "bg-bg-subtle rounded-control group-data-avatar/skeletongroup:rounded-capsule group-data-row/skeletongroup:rounded-capsule",
    ),
    (
        "SkeletonGroup.line",
        "a placeholder line",
        "bg-bg-subtle rounded-capsule",
    ),
    (
        "SkeletonGroup.shimmer",
        "the moving shimmer over a placeholder of the loading skeleton",
        "bg-linear-to-r from-transparent via-border to-transparent animate-shimmer",
    ),
    (
        "Spinner.arc",
        "the spinning arc",
        "rounded-capsule border-regular border-border border-t-accent animate-spin",
    ),
    ("StarRating.cell", "a cell of the star rating", ""),
    (
        "StarRating.cell.lit",
        "a cell of the star rating while lit",
        "data-lit:animate-pop",
    ),
    (
        "StarRating.root",
        "the star rating's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "StarRating.star",
        "a star of the star rating",
        "transition-transform duration-instant",
    ),
    (
        "StarRating.star.dim",
        "a star of the star rating while unlit",
        "text-fg-subtle opacity-dim",
    ),
    (
        "StarRating.star.lit",
        "a star of the star rating while lit",
        "text-gold scale-105",
    ),
    (
        "Steps.detail",
        "a detail line in the steps",
        "text-caption text-fg-muted",
    ),
    (
        "Steps.empty",
        "the steps's empty message",
        "text-caption text-fg-muted",
    ),
    (
        "Steps.label",
        "a label in the steps",
        "font-semibold text-lg text-fg group-disabled/row:text-fg-subtle group-data-state-upcoming/step:text-fg-muted",
    ),
    (
        "Steps.marker",
        "a step's numbered mark, by state and tone",
        "bg-accent text-accent-fg rounded-capsule group-data-state-upcoming/step:border-border group-data-state-upcoming/step:bg-tile group-data-state-upcoming/step:text-fg-muted group-data-state-upcoming/step:border data-tone-success:bg-success data-tone-success:text-success-fg data-tone-danger:bg-danger data-tone-danger:text-danger-fg data-tone-primary:bg-accent data-tone-primary:text-accent-fg data-play-pop:animate-pop",
    ),
    (
        "Steps.root",
        "the steps's own ink and states, over its frame",
        "text-fg disabled:text-fg-subtle",
    ),
    (
        "Steps.status",
        "a status line in the steps",
        "text-caption text-fg-muted data-tone-success:text-success data-tone-danger:text-danger data-tone-primary:text-accent-ink",
    ),
    (
        "Steps.step",
        "a step's row: ink and motion",
        "text-fg transition duration-control rounded-control disabled:text-fg-subtle",
    ),
    (
        "Steps.title",
        "the steps's title",
        "font-display text-base font-bold leading-snug text-fg",
    ),
    (
        "Steps.track",
        "the track between steps",
        "bg-rim-soft rounded-capsule",
    ),
    (
        "Steps.track-fill",
        "the done part of the track between steps",
        "bg-success text-success",
    ),
];
