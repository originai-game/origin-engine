//! Creator tools: node graphs and flow charts.

pub const SLOTS: &[(&str, &str)] = &[
    ("NodeGraph.caption", "text-shadow-lift px-xs"),
    (
        "Flow.card-title",
        "@Type.label text-lg text-fg data-locked:text-fg-muted",
    ),
    ("Flow.card-art", "@Surface.well rounded-none"),
    ("Flow.card-sky", "bg-linear-to-b"),
    ("Flow.card-sky.dawn", "from-gold/45 via-accent/20 to-well"),
    ("Flow.card-sky.dusk", "from-danger/40 via-gold/15 to-well"),
    ("Flow.card-sky.night", "from-info/40 via-accent/10 to-well"),
    ("Flow.card-sky.ember", "from-gold/30 via-danger/25 to-well"),
    (
        "Flow.card-sun",
        "rounded-full bg-radial from-gold-hi/60 via-gold/15 to-transparent to-70%",
    ),
    (
        "Flow.card-horizon",
        "bg-linear-to-t from-well via-well/80 to-transparent",
    ),
    (
        "Flow.card-crest",
        "@Surface.control @Surface.control.accent shadow-accent-surface shadow-accent/40",
    ),
    (
        "Flow.card",
        "@Surface.slot @Frame.slot text-fg transition duration-control hover:-translate-y-xxs hover:brightness-110 data-selected:@State.selected disabled:text-fg-muted",
    ),
    ("Flow.letterbox", "bg-stage shadow-panel"),
    (
        "Flow.hotspot",
        "ring-regular ring-accent-border bg-material-thin hover:bg-material-regular disabled:opacity-dim disabled:ring-border",
    ),
    (
        "Flow.hotspot.inspect",
        "ring-regular ring-fg/60 bg-material-thin hover:bg-material-regular",
    ),
    (
        "Flow.hotspot.inspected",
        "ring-regular ring-fg-muted bg-material-thin opacity-dim hover:bg-material-regular",
    ),
    ("Flow.timing-zone", "@Surface.fill rounded-none"),
    ("Flow.timing-cursor", "bg-fg shadow-edge"),
    ("Flow.card-lock", "bg-scrim text-fg-muted"),
    ("Flow.card-mark", "@Type.figure text-accent-fg"),
    ("FlowChart.detail", "@Type.label text-lg text-fg"),
    (
        "Flow.hotspot-label",
        "@Surface.tag @Type.label text-xs px-2 py-1",
    ),
    ("Flow.scrim", "@Surface.scrim bg-linear-to-t"),
    (
        "Flow.choice",
        "disabled:opacity-100 disabled:grayscale disabled:brightness-75 data-default:ring-regular data-default:ring-accent",
    ),
    ("Flow.choice-text", "@Type.label leading-snug"),
    (
        "Flow.tag",
        "@Surface.tag @Type.label text-xs px-1.5 py-0.5 data-check:text-accent-ink",
    ),
    ("Flow.reason", "leading-snug text-fg-muted"),
    ("Flow.cue", "@Type.label text-sm text-accent-ink"),
    ("Flow.buffering", "@Type.kicker text-fg"),
];
