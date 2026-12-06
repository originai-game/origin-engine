//! The surface grammar: the few surfaces and type roles every other slot is
//! made of. A slot names one (`@Surface.plate`) and adds only what is its
//! own, so a look is these, written once: a pack that redefines them
//! redresses every component.
//!
//! Ivory is text, steel is structure, the accent is what the player acts on
//! or has chosen. A raised part has a black outline, a lit edge and a drop;
//! a recess has an inner shadow.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Surface.window",
        "a window: a panel, dialog or sheet that stands alone over the scene",
        "rounded-panel bg-linear-to-b from-layer-3 to-layer-1 text-fg shadow-panel border-regular border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-thumb)_30%,var(--color-edge-lo))]",
    ),
    (
        "Surface.band",
        "a window's header band, edge to edge",
        "bg-linear-to-b from-layer-4 to-layer-2 border-b border-shadow inset-shadow-material-edge",
    ),
    (
        "Surface.strip",
        "a quiet band inside a window: the tab row",
        "bg-bg/70 border-b border-shadow",
    ),
    (
        "Surface.strip.foot",
        "the footer band: actions and input hints",
        "border-b-0 border-t",
    ),
    (
        "Surface.plate",
        "a raised card: a tile of content inside a window, or a small floating one",
        "rounded-card bg-linear-to-b from-layer-3 to-layer-2 text-fg shadow-plate inset-ring-hairline inset-ring-border",
    ),
    (
        "Surface.well",
        "a recess: a field, a counter's socket, an empty state",
        "rounded-field bg-well text-fg shadow-sunk",
    ),
    (
        "Surface.rim",
        "the colour of a framed thing's edge: a slot's, a card's, a portrait's; a grade recolours it",
        "border-gradient-[linear-gradient(180deg,var(--color-border),var(--color-border-muted))]",
    ),
    (
        "Surface.rim.common",
        "the edge of a common thing",
        "border-gradient-[linear-gradient(180deg,var(--color-common),var(--color-common)/35)]",
    ),
    (
        "Surface.rim.uncommon",
        "the edge of an uncommon thing",
        "border-gradient-[linear-gradient(180deg,var(--color-uncommon),var(--color-uncommon)/35)]",
    ),
    (
        "Surface.rim.rare",
        "the edge of a rare thing",
        "border-gradient-[linear-gradient(180deg,var(--color-rare),var(--color-rare)/35)]",
    ),
    (
        "Surface.rim.epic",
        "the edge of an epic thing",
        "border-gradient-[linear-gradient(180deg,var(--color-epic),var(--color-epic)/35)]",
    ),
    (
        "Surface.rim.legendary",
        "the edge of a legendary thing",
        "border-gradient-[linear-gradient(180deg,var(--color-legendary),var(--color-legendary)/35)]",
    ),
    (
        "Surface.rim.mythic",
        "the edge of a mythic thing",
        "border-gradient-[linear-gradient(180deg,var(--color-mythic),var(--color-mythic)/35)]",
    ),
    (
        "Surface.slot",
        "an item's socket: a recess in a lit rim; its rim takes the rarity and the selection",
        "rounded-card bg-tile text-fg shadow-edge border-regular @Surface.rim",
    ),
    (
        "Surface.slot.selected",
        "the chosen socket: a gilt rim and its glow",
        "border-gradient-[linear-gradient(180deg,var(--color-accent-edge-hi),var(--color-accent-active)_45%,var(--color-accent-edge-lo))] shadow-slot-selected",
    ),
    (
        "Surface.face",
        "a raised control's face: a button, a stepper, a thumb",
        "rounded-button bg-linear-to-b from-layer-4 to-layer-2 text-fg shadow-raise",
    ),
    (
        "Surface.face.accent",
        "the face of the one action the player is led to",
        "bg-linear-to-b from-accent-hi via-accent to-accent-lo text-accent-fg",
    ),
    (
        "Surface.face.danger",
        "the face of an action that destroys",
        "bg-linear-to-b from-danger-hi to-danger-lo text-danger-fill-fg",
    ),
    (
        "Surface.key",
        "a keycap: the input a hint names",
        "rounded-control bg-linear-to-b from-key-hi to-key-lo text-key-fg shadow-key font-display font-bold",
    ),
    (
        "Surface.track",
        "a meter's recess",
        "rounded-capsule bg-track shadow-sunk",
    ),
    (
        "Surface.track.framed",
        "a meter on the scene: squared and dark-rimmed, so it reads over any frame",
        "rounded-control ring-regular ring-thumb",
    ),
    (
        "Surface.fill",
        "a meter's lit fill with a subtle top specular bevel",
        "rounded-capsule bg-linear-to-b from-accent-hi via-accent to-accent-lo inset-shadow-material-edge",
    ),
    (
        "Surface.row",
        "a list row at rest",
        "rounded-control text-fg-muted",
    ),
    (
        "Surface.row.selected",
        "the chosen row: an accent wash from its leading edge",
        "bg-linear-to-r from-accent-surface to-accent-soft text-fg inset-shadow-bar",
    ),
    (
        "Surface.tag",
        "a small flat label: a count, a state, a category",
        "rounded-control bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Surface.rule",
        "a rule between groups: it fades at both ends",
        "h-px bg-linear-to-r from-transparent via-border-strong to-transparent",
    ),
    (
        "Surface.mark",
        "the motif: the small mark on what is chosen, equipped or current",
        "rotate-45 bg-accent shadow-edge",
    ),
    (
        "Surface.mark.gilt",
        "the motif in gilt: a rank, a host, the best of a match",
        "bg-linear-to-b from-accent-edge-hi via-accent-active to-accent-edge-lo",
    ),
    (
        "Surface.scrim",
        "the shade under words that sit on the scene; it fades into it",
        "bg-linear-to-r from-stage-surface/80 via-stage-surface/50 to-stage-surface/0 data-end:bg-linear-to-l",
    ),
    (
        "Surface.scrim.center",
        "the shade under centred words: it fades at both ends",
        "from-stage-surface/0 via-stage-surface/80 to-stage-surface/0",
    ),
    (
        "Type.title",
        "a window's title",
        "font-display text-title font-bold uppercase tracking-wide leading-none text-fg text-shadow-lift",
    ),
    (
        "Type.kicker",
        "the small line over or under a title: whose, where, which kind",
        "font-display text-xs font-bold uppercase tracking-kicker leading-none text-accent-ink",
    ),
    (
        "Type.label",
        "a control's label",
        "font-display font-bold uppercase tracking-md leading-none",
    ),
    (
        "Type.figure",
        "a number that is the point: a score, a stat, a count",
        "font-display font-black tabular-nums leading-none text-fg",
    ),
    (
        "Type.stage",
        "words on the scene itself: ivory, outlined, so they read on any frame",
        "text-stage-fg text-stroke-3 text-stroke-shadow text-shadow-lift",
    ),
];
