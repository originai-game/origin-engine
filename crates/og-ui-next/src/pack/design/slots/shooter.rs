//! Shooter: combat HUD, squad, radar, damage, pickups, round and loadout.

pub const SLOTS: &[(&str, &str, &str)] = &[
    ("ShooterAbilities.root", "the abilities' ink", "text-fg"),
    ("ShooterAbilities.icon", "an ability's glyph", "text-fg"),
    ("ShooterDamage.root", "the damage readout's ink", "text-fg"),
    (
        "ShooterDamage.hit",
        "a dealt hit's pop and fade; data-later: and data-third: are older hits",
        "animate-pop transition duration-fast exit:opacity-0 data-later:opacity-quiet data-third:opacity-muted",
    ),
    (
        "ShooterDamage.tag",
        "the headshot or kill tag",
        "text-xs leading-none font-bold tracking-kicker uppercase italic @max-reflow/shooter-damage:tracking-normal group-data-compact/dock-shooter-damage:tracking-normal",
    ),
    (
        "ShooterDamage.tag-ink",
        "the headshot or kill tag's ink",
        "text-gold",
    ),
    (
        "ShooterDamage.amount",
        "a hit's damage figure",
        "font-display text-display-xl leading-none font-bold italic tabular-nums text-fg",
    ),
    (
        "ShooterDamage.amount-hit",
        "a hit's damage by kind; smaller at small size",
        "data-headshot:bg-linear-to-b data-headshot:from-gold-hi data-headshot:to-gold data-headshot:bg-clip-text data-kill:bg-linear-to-b data-kill:from-gold-hi data-kill:to-gold data-kill:bg-clip-text data-headshot:text-gold data-kill:text-gold data-shield:text-ally-ink @max-reflow/shooter-damage:text-2xl group-data-compact/dock-shooter-damage:text-2xl",
    ),
    ("ShooterEffects.root", "the effects' ink", "text-fg"),
    (
        "ShooterEffects.frame",
        "an effect's frame by help or harm",
        "rounded-control bg-linear-to-b from-success-hi to-success shadow-plate group-data-harmful/effects:from-danger-hi group-data-harmful/effects:to-danger group-data-harmful/effects:shadow-glow-sm group-data-harmful/effects:shadow-danger",
    ),
    (
        "ShooterEffects.ground",
        "the ground behind an effect's icon",
        "rounded-control bg-linear-to-b from-plate-hi to-plate-lo",
    ),
    ("ShooterEffects.icon", "an effect's glyph", "text-fg"),
    (
        "ShooterEffects.image",
        "an effect's picture",
        "rounded-control",
    ),
    (
        "ShooterEffects.timer",
        "the shade sweeping an effect's time away",
        "nine-tile bg-scrim",
    ),
    (
        "ShooterEffects.label",
        "an effect's time or stack label",
        "text-2xs leading-tight font-bold tabular-nums text-shadow-tag group-data-harmful/effects:text-danger",
    ),
    ("Loadout.key", "a key cap's glyph", "text-xl leading-none"),
    (
        "Loadout.heading",
        "the loadout's heading",
        "text-display-xl leading-none font-bold uppercase tracking-sm @max-reflow/loadout-body:text-display-sm",
    ),
    (
        "Loadout.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "Loadout.category",
        "a category's heading",
        "border-b border-border text-xs leading-snug font-semibold tracking-label uppercase",
    ),
    (
        "Loadout.item",
        "a choice under the pointer",
        "hover:bg-surface-hover",
    ),
    (
        "Loadout.item-state",
        "a choice's selected and locked states",
        "data-selected:inset-ring-regular data-selected:inset-ring-hud-accent disabled:opacity-100 disabled:text-fg-muted transition duration-control",
    ),
    (
        "Loadout.icon",
        "a choice's glyph; dim while locked",
        "text-fg group-data-locked/item:text-fg-muted",
    ),
    (
        "Loadout.name",
        "a choice's name",
        "text-reading leading-tight font-bold text-fg",
    ),
    (
        "Loadout.detail",
        "a choice's detail",
        "text-caption font-semibold text-fg-muted",
    ),
    (
        "Loadout.cost-icon",
        "a choice's price glyph",
        "text-gold group-data-locked/item:text-fg-muted",
    ),
    (
        "Loadout.cost",
        "a choice's price",
        "text-base font-bold tabular-nums text-accent-ink group-data-locked/item:text-fg-muted",
    ),
    ("ShooterPickups.root", "the pickups' ink", "text-fg"),
    (
        "ShooterPickups.item",
        "a pickup's entrance and exit",
        "transition duration-base ease-out starting:opacity-0 starting:translate-x-lg exit:opacity-0",
    ),
    (
        "ShooterPickups.icon-frame",
        "the ground behind a pickup's icon",
        "rounded-control bg-plate-hi",
    ),
    ("ShooterPickups.icon", "a pickup's glyph", "text-fg"),
    (
        "ShooterPickups.name",
        "a pickup's name",
        "text-sm font-semibold @max-reflow/shooter-pickups:text-caption group-data-compact/dock-shooter-pickups:text-caption",
    ),
    (
        "ShooterPickups.count",
        "a pickup's count by rarity",
        "text-sm font-bold tabular-nums text-fg-muted @max-reflow/shooter-pickups:text-caption group-data-compact/dock-shooter-pickups:text-caption group-data-rarity-rare/pickup:text-rare group-data-rarity-epic/pickup:text-epic group-data-rarity-legendary/pickup:text-gold",
    ),
    (
        "ShooterPickups.rarity",
        "the rarity strip by a pickup",
        "bg-fg-muted group-data-rarity-rare/pickup:bg-rare group-data-rarity-rare/pickup:shadow-glow-sm group-data-rarity-rare/pickup:shadow-rare group-data-rarity-epic/pickup:bg-epic group-data-rarity-epic/pickup:shadow-glow-sm group-data-rarity-epic/pickup:shadow-epic group-data-rarity-legendary/pickup:bg-gold group-data-rarity-legendary/pickup:shadow-glow-sm group-data-rarity-legendary/pickup:shadow-gold",
    ),
    (
        "ShooterRadar.cardinal",
        "an east, south or west letter",
        "text-2xs leading-none font-bold",
    ),
    (
        "ShooterRadar.scope",
        "the scope over the radar's glass",
        "rounded-full",
    ),
    (
        "ShooterRadar.cross-v",
        "the crosshair's vertical line",
        "bg-linear-to-b from-transparent via-hud-accent/35 to-transparent",
    ),
    (
        "ShooterRadar.cross-h",
        "the crosshair's horizontal line",
        "bg-linear-to-r from-transparent via-hud-accent/35 to-transparent",
    ),
    (
        "ShooterRadar.inner-ring",
        "the scope's inner ring",
        "rounded-full inset-ring-hairline inset-ring-hud-accent/30",
    ),
    (
        "ShooterRadar.tick",
        "a bearing tick; data-cardinal: is a compass point",
        "bg-fg-muted data-cardinal:bg-hud-accent data-cardinal:shadow-glow-sm data-cardinal:shadow-hud-accent",
    ),
    (
        "ShooterRadar.sweep",
        "the scanning sweep round the rim",
        "rounded-full animate-[spin_6s] bg-conic from-hud-accent/60 via-transparent via-12% to-transparent mask-[radial-gradient(circle,transparent_66%,black_68%,black_71%,transparent_72%)]",
    ),
    (
        "ShooterRadar.rim",
        "the scope's rim",
        "rounded-full inset-ring-hairline inset-ring-hud-accent/40",
    ),
    (
        "ShooterRound.score",
        "a team's score at small size",
        "@max-reflow/shooter-round:text-2xl group-data-compact/dock-shooter-round:text-2xl",
    ),
    ("ShooterRound.root", "the round readout's ink", "text-fg"),
    ("ShooterRound.ours", "our score", "text-ally-ink"),
    (
        "ShooterRound.ours-bar",
        "our team's bar",
        "rounded-capsule bg-ally shadow-glow-sm shadow-ally",
    ),
    (
        "ShooterRound.clock",
        "the round clock; data-urgent: is nearly out",
        "font-display text-xl leading-none font-bold tabular-nums text-fg text-shadow-tag data-urgent:text-danger data-urgent:animate-pulse @max-reflow/shooter-round:text-base group-data-compact/dock-shooter-round:text-base",
    ),
    ("ShooterRound.theirs", "their score", "text-foe-ink"),
    (
        "ShooterRound.theirs-bar",
        "their team's bar",
        "rounded-capsule bg-foe shadow-glow-sm shadow-foe",
    ),
    ("ShooterSquad.root", "the squad's ink", "text-fg"),
    (
        "ShooterSquad.portrait",
        "a mate's portrait rim; grey while down",
        "group-data-down/mate:grayscale rounded-card bg-linear-to-b from-rim-strong via-rim to-rim-soft",
    ),
    (
        "ShooterSquad.portrait-ground",
        "a mate's portrait ground",
        "rounded-block bg-plate-hi",
    ),
    (
        "ShooterSquad.portrait-icon",
        "a mate's fallback glyph",
        "text-fg-muted",
    ),
    (
        "ShooterSquad.portrait-image",
        "a mate's picture; data-out: is out",
        "data-out:opacity-dim",
    ),
    (
        "ShooterSquad.name",
        "a mate's name",
        "text-sm leading-tight font-bold text-fg group-data-down/mate:text-fg-muted @max-reflow/shooter-squad:text-caption group-data-compact/dock-shooter-squad:text-caption",
    ),
    (
        "ShooterSquad.status",
        "a mate's status; data-reviving: and data-down: by state",
        "text-2xs font-bold tracking-label uppercase text-fg-muted data-reviving:text-ally-ink data-down:text-danger",
    ),
    (
        "ShooterSquad.shield-track",
        "a mate's shield bar",
        "-skew-x-22 bg-track ring ring-rim group-data-down/mate:grayscale",
    ),
    (
        "ShooterSquad.shield-fill",
        "a mate's shield fill",
        "bg-ally shadow-glow shadow-ally",
    ),
    (
        "ShooterSquad.sheen",
        "the sheen over a mate's bar",
        "bg-linear-to-b from-sheen to-transparent to-42%",
    ),
    (
        "ShooterSquad.segment",
        "a gap between a bar's segments",
        "bg-tile",
    ),
    (
        "ShooterSquad.health-track",
        "a mate's health bar",
        "-skew-x-22 bg-track ring ring-rim group-data-down/mate:grayscale",
    ),
    (
        "ShooterSquad.health-trail",
        "a mate's health just lost",
        "bg-gold",
    ),
    (
        "ShooterSquad.health-fill",
        "a mate's health fill",
        "bg-health",
    ),
];
