//! Shooter: combat HUD, squad, radar, damage, pickups, round and loadout.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Loadout.art",
        "a weapon card's art ground, tinted by rarity",
        "bg-radial to-well",
    ),
    (
        "Loadout.art.common",
        "a common weapon's ground",
        "from-common/30",
    ),
    (
        "Loadout.art.epic",
        "an epic weapon's ground",
        "from-epic/40",
    ),
    (
        "Loadout.art.legendary",
        "a legendary weapon's ground",
        "from-legendary/45",
    ),
    (
        "Loadout.art.mythic",
        "a mythic weapon's ground",
        "from-mythic/45",
    ),
    ("Loadout.art.rare", "a rare weapon's ground", "from-rare/40"),
    (
        "Loadout.art.uncommon",
        "an uncommon weapon's ground",
        "from-uncommon/35",
    ),
    (
        "Loadout.card",
        "a weapon card: lifts under the pointer, lit when in view",
        "rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate transition duration-control hover:-translate-y-px hover:brightness-105 disabled:hover:translate-y-0",
    ),
    (
        "Loadout.card.selected",
        "the weapon in view's card: raised, ringed and lit in the accent",
        "-translate-y-xxs ring-thick ring-accent shadow-glow-md shadow-accent/60",
    ),
    (
        "Loadout.price",
        "a weapon card's price tag on its art",
        "py-0.5 px-2 rounded-control bg-scrim",
    ),
    (
        "Loadout.category",
        "a category's heading",
        "font-display text-2xl leading-tight font-bold uppercase text-fg inset-shadow-underline inset-shadow-border-strong pb-1",
    ),
    (
        "Loadout.cost",
        "a weapon's price",
        "text-base font-bold tabular-nums text-gold group-data-locked/item:text-fg-muted",
    ),
    (
        "Loadout.cost-icon",
        "a price glyph",
        "text-gold group-data-locked/item:text-fg-muted",
    ),
    (
        "Loadout.credits",
        "the credits",
        "font-display text-display-sm leading-none font-bold tabular-nums text-gold text-shadow-lift",
    ),
    (
        "Loadout.delta",
        "a stat's change against the equipped weapon",
        "text-base font-bold tabular-nums",
    ),
    ("Loadout.delta.down", "a loss", "text-danger"),
    ("Loadout.delta.up", "a gain", "text-success"),
    (
        "Loadout.detail",
        "a weapon's line",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "Loadout.equip",
        "Equip's label",
        "text-xl font-bold uppercase",
    ),
    (
        "Loadout.equipped",
        "the Equipped tag on a card",
        "py-0.5 px-1.5 rounded-control bg-success text-success-fill-fg text-xs leading-none font-bold uppercase shadow-glow-sm shadow-success",
    ),
    (
        "Loadout.fill",
        "a stat bar's fill",
        "bg-linear-to-r from-accent-lo to-accent-hi",
    ),
    (
        "Loadout.floor",
        "the next round's minimum",
        "text-sm font-semibold text-fg-muted",
    ),
    (
        "Loadout.gain",
        "the change's segment on a stat bar",
        "animate-pulse",
    ),
    ("Loadout.gain.down", "a loss's segment", "bg-danger/80"),
    (
        "Loadout.gain.up",
        "a gain's segment",
        "bg-success shadow-glow-sm shadow-success",
    ),
    (
        "Loadout.heading",
        "the loadout's heading",
        "font-display text-display-lg leading-none font-bold uppercase italic text-fg text-shadow-lift @max-reflow/loadout-body:text-display-sm",
    ),
    (
        "Loadout.hero",
        "the weapon in view's art, rimmed by rarity",
        "rounded-card bg-radial to-well inset-ring-regular",
    ),
    (
        "Loadout.hero-name",
        "the weapon in view's name",
        "font-display text-3xl leading-tight font-bold uppercase italic text-fg text-shadow-soft",
    ),
    (
        "Loadout.hero.common",
        "a common weapon's art",
        "from-common/30 inset-ring-common",
    ),
    (
        "Loadout.hero.epic",
        "an epic weapon's art",
        "from-epic/40 inset-ring-epic shadow-glow-md shadow-epic/50",
    ),
    (
        "Loadout.hero.legendary",
        "a legendary weapon's art",
        "from-legendary/45 inset-ring-legendary shadow-glow-md shadow-legendary/60",
    ),
    (
        "Loadout.hero.mythic",
        "a mythic weapon's art",
        "from-mythic/45 inset-ring-mythic shadow-glow-lg shadow-mythic/60",
    ),
    (
        "Loadout.hero.rare",
        "a rare weapon's art",
        "from-rare/40 inset-ring-rare shadow-glow-sm shadow-rare/50",
    ),
    (
        "Loadout.hero.uncommon",
        "an uncommon weapon's art",
        "from-uncommon/35 inset-ring-uncommon",
    ),
    (
        "Loadout.icon",
        "a weapon's glyph; dim while locked",
        "text-fg group-data-locked/item:text-fg-muted",
    ),
    (
        "Loadout.inspector",
        "the weapon in view's plate",
        "p-3 rounded-card corner-cut bg-linear-to-b from-glass-hi to-glass-lo surface-bevel surface-brackets shadow-panel",
    ),
    ("Loadout.key", "a key cap's glyph", "text-xl leading-none"),
    (
        "Loadout.list",
        "a scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "Loadout.name",
        "a weapon's name",
        "text-lg leading-tight font-bold text-fg",
    ),
    (
        "Loadout.plate",
        "a weapon card's name plate",
        "bg-plate-lo/80",
    ),
    (
        "Loadout.rarity",
        "the rarity word on the art",
        "py-0.5 px-2 rounded-control text-sm leading-none font-bold uppercase",
    ),
    (
        "Loadout.rarity.common",
        "Common",
        "bg-common text-common-fg",
    ),
    ("Loadout.rarity.epic", "Epic", "bg-epic text-epic-fg"),
    (
        "Loadout.rarity.legendary",
        "Legendary",
        "bg-legendary text-legendary-fg",
    ),
    (
        "Loadout.rarity.mythic",
        "Mythic",
        "bg-mythic text-mythic-fg",
    ),
    ("Loadout.rarity.rare", "Rare", "bg-rare text-rare-fg"),
    (
        "Loadout.rarity.uncommon",
        "Uncommon",
        "bg-uncommon text-uncommon-fg",
    ),
    ("Loadout.root", "the loadout's ink", "text-fg"),
    (
        "Loadout.section",
        "the attachments heading",
        "font-display text-xl font-bold uppercase text-fg",
    ),
    ("Loadout.socket", "an attachment point", ""),
    ("Loadout.socket-icon", "an attachment's glyph", "text-fg"),
    (
        "Loadout.socket-slot",
        "an attachment point's name",
        "text-xs font-bold text-fg-muted",
    ),
    (
        "Loadout.socket.empty",
        "an empty attachment point",
        "opacity-muted",
    ),
    (
        "Loadout.stat-label",
        "a stat's name",
        "text-base font-semibold text-fg-muted",
    ),
    (
        "Loadout.stat-value",
        "a stat's figure",
        "font-display text-xl leading-none font-bold tabular-nums text-fg",
    ),
    (
        "Loadout.track",
        "a stat bar's track",
        "-skew-x-12 bg-track ring ring-rim",
    ),
    (
        "Loadout.wallet",
        "the credits plate",
        "py-1.5 px-4 rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate",
    ),
];
