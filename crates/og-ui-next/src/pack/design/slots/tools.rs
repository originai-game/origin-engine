//! Creator tools: node graphs and flow charts.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "NodeGraph.caption",
        "a node's caption under it: bold type with a shade behind it so it reads over the graph, locked nodes too",
        "text-fg text-shadow-bg px-xs",
    ),
    (
        "FlowChart.heading",
        "the chart heading in the screen ground's ink, not accent hover ink",
        "text-fg",
    ),
    (
        "Flow.card-title",
        "a chapter or ending card's title; muted while locked",
        "font-display text-xl font-bold leading-snug text-fg data-locked:text-fg-muted",
    ),
    (
        "Flow.card-art",
        "a chapter or ending card's picture area under its poster or lock",
        "bg-well",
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
        "bg-linear-to-b from-gold-hi to-gold surface-bevel text-gold-fg shadow-glow shadow-gold/40",
    ),
    (
        "Flow.card",
        "a chapter or ending card: a bevelled plate, rimmed gold and glowing when selected, greyed when locked",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border-strong transition duration-control hover:-translate-y-xxs hover:brightness-110 data-selected:inset-ring-thick data-selected:inset-ring-gold data-selected:shadow-glow-md data-selected:shadow-gold/50 disabled:grayscale disabled:text-fg-muted",
    ),
    (
        "Flow.letterbox",
        "a cutscene's cinematic bar over the top or foot of the picture",
        "bg-stage shadow-panel",
    ),
    (
        "Flow.hotspot",
        "a choice hotspot over interactive film footage",
        "ring-regular ring-gold bg-material-thin hover:bg-material-regular disabled:opacity-dim disabled:ring-rim",
    ),
    (
        "Flow.hotspot.inspect",
        "a non-cutting inspect hotspot over interactive film footage",
        "ring-regular ring-accent bg-material-thin hover:bg-material-regular",
    ),
    (
        "Flow.hotspot.inspected",
        "an already-inspected hotspot over interactive film footage",
        "ring-regular ring-fg-muted bg-material-thin opacity-dim hover:bg-material-regular",
    ),
    (
        "Flow.timing-track",
        "the timing QTE bar track in interactive film choices",
        "rounded-capsule bg-material-regular",
    ),
    (
        "Flow.timing-zone",
        "the target hit zone inside a timing QTE bar",
        "bg-gold",
    ),
    (
        "Flow.timing-cursor",
        "the moving cursor inside a timing QTE bar",
        "bg-fg",
    ),
    (
        "CreatorTools.pane-title",
        "a creator tools pane's title row: its icon and name over a rule",
        "flex-row items-center gap-sm pb-xs border-b border-border-muted font-display text-lg font-bold text-fg",
    ),
    (
        "CreatorTools.workspace",
        "the creator tools' workspace grid: hierarchy, scene view and inspector over the catalogue strip",
        "@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)_minmax(0,1fr)] grid-rows-[minmax(0,2fr)_minmax(0,1fr)] gap-md phone-portrait:flex phone-portrait:flex-col phone-landscape:flex phone-landscape:flex-col",
    ),
];
