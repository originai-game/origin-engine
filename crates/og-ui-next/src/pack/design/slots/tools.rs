//! Creator tools: node graphs and flow charts.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "NodeGraph.caption",
        "a node's caption under it: bold type with a shade behind it so it reads over the graph, locked nodes too",
        "text-shadow-lift px-xs",
    ),
    (
        "Flow.card-title",
        "a chapter or ending card's title; muted while locked",
        "@Type.label text-lg text-fg data-locked:text-fg-muted",
    ),
    (
        "Flow.card-art",
        "a chapter or ending card's picture area under its poster or lock",
        "@Surface.well rounded-none",
    ),
    (
        "Flow.card-sky",
        "a card's painted stand-in sky where it has no poster, tinted by tone",
        "bg-linear-to-b",
    ),
    (
        "Flow.card-sky.dawn",
        "the dawn tone of a card's stand-in sky",
        "from-gold/45 via-accent/20 to-well",
    ),
    (
        "Flow.card-sky.dusk",
        "the dusk tone of a card's stand-in sky",
        "from-danger/40 via-gold/15 to-well",
    ),
    (
        "Flow.card-sky.night",
        "the night tone of a card's stand-in sky",
        "from-info/40 via-accent/10 to-well",
    ),
    (
        "Flow.card-sky.ember",
        "the ember tone of a card's stand-in sky",
        "from-gold/30 via-danger/25 to-well",
    ),
    (
        "Flow.card-sun",
        "the low sun glowing behind a card's crest",
        "rounded-full bg-radial from-gold-hi/60 via-gold/15 to-transparent to-70%",
    ),
    (
        "Flow.card-horizon",
        "the dark land band along the foot of a card's stand-in sky",
        "bg-linear-to-t from-well via-well/80 to-transparent",
    ),
    (
        "Flow.card-crest",
        "the gold hex crest at the heart of a card's stand-in picture: its number or mark",
        "@Surface.face @Surface.face.accent shadow-glow shadow-accent/40",
    ),
    (
        "Flow.card",
        "a chapter or ending card: a bevelled plate, rimmed gold and glowing when selected, greyed when locked",
        "@Surface.slot text-fg transition duration-control hover:-translate-y-xxs hover:brightness-110 data-selected:@Surface.slot.selected disabled:text-fg-muted",
    ),
    (
        "Flow.letterbox",
        "a cutscene's cinematic bar over the top or foot of the picture",
        "bg-stage shadow-panel",
    ),
    (
        "Flow.hotspot",
        "a choice hotspot over interactive film footage",
        "ring-regular ring-accent-border bg-material-thin hover:bg-material-regular disabled:opacity-dim disabled:ring-rim",
    ),
    (
        "Flow.hotspot.inspect",
        "a non-cutting inspect hotspot over interactive film footage",
        "ring-regular ring-fg/60 bg-material-thin hover:bg-material-regular",
    ),
    (
        "Flow.hotspot.inspected",
        "an already-inspected hotspot over interactive film footage",
        "ring-regular ring-fg-muted bg-material-thin opacity-dim hover:bg-material-regular",
    ),
    (
        "Flow.timing-track",
        "the timing QTE bar track in interactive film choices",
        "@Surface.track",
    ),
    (
        "Flow.timing-zone",
        "the target hit zone inside a timing QTE bar",
        "@Surface.fill rounded-none",
    ),
    (
        "Flow.timing-cursor",
        "the moving cursor inside a timing QTE bar",
        "bg-fg shadow-edge",
    ),
    (
        "Flow.card-lock",
        "the shade and lock over a card not reached yet",
        "bg-shade-deep text-fg-muted",
    ),
    (
        "Flow.card-mark",
        "the number on a chapter's stand-in crest",
        "@Type.figure text-accent-fill-fg",
    ),
    (
        "FlowChart.detail",
        "the picked node's words on the foot band",
        "@Type.label text-lg text-fg",
    ),
    (
        "Flow.hotspot-label",
        "an inspect hotspot's words",
        "@Surface.tag @Type.label text-xs px-2 py-1",
    ),
    (
        "Flow.scrim",
        "the shade the choice window stands on at the foot of the film",
        "@Surface.scrim bg-linear-to-t",
    ),
    (
        "Flow.choice",
        "a choice's plate; the default one is ringed, a closed one dims",
        "transition-transform duration-control active:scale-press disabled:opacity-100 disabled:grayscale disabled:brightness-75 data-default:ring-regular data-default:ring-accent",
    ),
    (
        "Flow.choice-text",
        "a choice's words",
        "@Type.label leading-snug",
    ),
    (
        "Flow.tag",
        "a small label on a choice (Seen, a check's odds)",
        "@Surface.tag @Type.label text-xs px-1.5 py-0.5 data-check:text-accent-ink",
    ),
    (
        "Flow.reason",
        "why a choice is closed",
        "leading-snug text-fg-muted",
    ),
    (
        "Flow.cue",
        "a quick-time cue's words and its grade",
        "@Type.label text-sm text-accent-ink",
    ),
    (
        "Flow.buffering",
        "the word over the buffering track",
        "@Type.kicker text-fg",
    ),
];
