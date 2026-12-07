//! The surface grammar: the few surfaces and type roles every other slot is
//! made of. A slot names one (`@Surface.plate`) and adds only what is its
//! own, so a look is these, written once: a pack that redefines them
//! redresses every component.
//!
//! Ivory is text, steel is structure, the accent is what the player acts on
//! or has chosen. A raised part has a black outline, a lit edge and a drop;
//! a recess has an inner shadow.

pub const SLOTS: &[(&str, &str)] = &[
    // Dedicated framed chrome slots: Style Kits attach `nine-*` ONLY here.
    ("Frame.window", ""),
    ("Frame.card", ""),
    ("Frame.button", ""),
    ("Frame.slot", ""),
    ("Frame.bar", "rounded-control ring-regular ring-thumb"),
    ("Frame.ring", "rounded-full border-regular @Surface.rim"),
    (
        "Frame.ornament",
        "h-px bg-linear-to-r from-transparent via-border-strong to-transparent",
    ),
    // Frameless surface primitives (ZERO `nine-*` frames).
    (
        "Surface.window",
        "rounded-panel bg-linear-to-b from-layer-3 to-layer-1 text-fg shadow-panel border-regular border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-thumb)_30%,var(--color-edge-lo))]",
    ),
    (
        "Surface.band",
        "bg-linear-to-b from-layer-4 to-layer-2 border-b border-shadow inset-shadow-material-edge",
    ),
    ("Surface.strip", "bg-bg/70 border-b border-shadow"),
    ("Surface.strip.foot", "border-b-0 border-t"),
    (
        "Surface.plate",
        "rounded-card bg-linear-to-b from-layer-3 to-layer-2 text-fg shadow-plate inset-ring-hairline inset-ring-border",
    ),
    ("Surface.well", "rounded-field bg-well text-fg shadow-sunk"),
    (
        "Surface.rim",
        "border-gradient-[linear-gradient(180deg,var(--color-border),var(--color-border-muted))]",
    ),
    (
        "Surface.rim.common",
        "border-gradient-[linear-gradient(180deg,var(--color-common),var(--color-common)/35)]",
    ),
    (
        "Surface.rim.uncommon",
        "border-gradient-[linear-gradient(180deg,var(--color-uncommon),var(--color-uncommon)/35)]",
    ),
    (
        "Surface.rim.rare",
        "border-gradient-[linear-gradient(180deg,var(--color-rare),var(--color-rare)/35)]",
    ),
    (
        "Surface.rim.epic",
        "border-gradient-[linear-gradient(180deg,var(--color-epic),var(--color-epic)/35)]",
    ),
    (
        "Surface.rim.legendary",
        "border-gradient-[linear-gradient(180deg,var(--color-legendary),var(--color-legendary)/35)]",
    ),
    (
        "Surface.rim.mythic",
        "border-gradient-[linear-gradient(180deg,var(--color-mythic),var(--color-mythic)/35)]",
    ),
    (
        "Surface.slot",
        "rounded-card bg-tile text-fg shadow-edge border-regular @Surface.rim",
    ),
    (
        "Surface.slot.selected",
        "border-gradient-[linear-gradient(180deg,var(--color-accent-edge-hi),var(--color-accent-active)_45%,var(--color-accent-edge-lo))] shadow-slot-selected",
    ),
    (
        "Surface.face",
        "rounded-button bg-linear-to-b from-layer-4 to-layer-2 text-fg shadow-raise",
    ),
    (
        "Surface.face.accent",
        "bg-linear-to-b from-accent-hi via-accent to-accent-lo text-accent-fg",
    ),
    (
        "Surface.face.danger",
        "bg-linear-to-b from-danger-hi to-danger-lo text-danger-fill-fg",
    ),
    (
        "Surface.control",
        "rounded-control bg-linear-to-b from-layer-4 to-layer-2 text-fg shadow-raise",
    ),
    (
        "Surface.control.accent",
        "bg-linear-to-b from-accent-hi via-accent to-accent-lo text-accent-fg",
    ),
    (
        "Surface.control.danger",
        "bg-linear-to-b from-danger-hi to-danger-lo text-danger-fill-fg",
    ),
    (
        "Surface.key",
        "rounded-control bg-linear-to-b from-key-hi to-key-lo text-key-fg shadow-key font-display font-bold",
    ),
    ("Surface.track", "rounded-capsule bg-track shadow-sunk"),
    (
        "Surface.track.framed",
        "rounded-control ring-regular ring-thumb",
    ),
    ("Surface.meter", "rounded-capsule bg-track shadow-sunk"),
    ("Surface.ring", "rounded-full bg-tile text-fg shadow-edge"),
    (
        "Surface.fill",
        "rounded-capsule bg-linear-to-b from-accent-hi via-accent to-accent-lo inset-shadow-material-edge",
    ),
    ("Surface.row", "rounded-control text-fg-muted"),
    (
        "Surface.row.selected",
        "bg-linear-to-r from-accent-surface to-accent-soft text-fg inset-shadow-bar",
    ),
    (
        "Surface.tag",
        "rounded-control bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Surface.rule",
        "h-px bg-linear-to-r from-transparent via-border-strong to-transparent",
    ),
    (
        "Surface.hairline",
        "h-px bg-linear-to-r from-transparent via-border-strong to-transparent",
    ),
    ("Surface.mark", "rotate-45 bg-accent shadow-edge"),
    (
        "Surface.mark.gilt",
        "bg-linear-to-b from-accent-edge-hi via-accent-active to-accent-edge-lo",
    ),
    (
        "Surface.scrim",
        "bg-linear-to-r from-stage-surface/80 via-stage-surface/50 to-stage-surface/0 data-end:bg-linear-to-l",
    ),
    (
        "Surface.scrim.center",
        "from-stage-surface/0 via-stage-surface/80 to-stage-surface/0",
    ),
    // Pure state tokens (ZERO `nine-*` frames).
    (
        "State.selected",
        "border-gradient-[linear-gradient(180deg,var(--color-accent-edge-hi),var(--color-accent-active)_45%,var(--color-accent-edge-lo))] shadow-slot-selected",
    ),
    ("State.rarity.common", "@Surface.rim.common"),
    ("State.rarity.uncommon", "@Surface.rim.uncommon"),
    ("State.rarity.rare", "@Surface.rim.rare"),
    ("State.rarity.epic", "@Surface.rim.epic"),
    ("State.rarity.legendary", "@Surface.rim.legendary"),
    ("State.rarity.mythic", "@Surface.rim.mythic"),
    // Type roles.
    (
        "Type.title",
        "font-display text-title font-bold uppercase tracking-wide leading-none text-fg text-shadow-lift",
    ),
    (
        "Type.kicker",
        "font-display text-xs font-bold uppercase tracking-kicker leading-none text-accent-ink",
    ),
    (
        "Type.label",
        "font-display font-bold uppercase tracking-md leading-none",
    ),
    (
        "Type.figure",
        "font-display font-black tabular-nums leading-none text-fg",
    ),
    (
        "Type.stage",
        "text-stage-fg text-stroke-3 text-stroke-shadow text-shadow-lift",
    ),
];
