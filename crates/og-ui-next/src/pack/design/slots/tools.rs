//! Creator tools: node graphs and flow charts.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "NodeGraph.caption",
        "readable node captions, including locked nodes, on their own opaque well",
        "bg-well text-fg rounded-control px-1 py-0.5",
    ),
    (
        "FlowChart.heading",
        "the chart heading in the screen ground's ink, not accent hover ink",
        "text-fg",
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
        "CreatorTools.workspace",
        "CreatorTools.workspace",
        "@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)_minmax(0,1fr)] gap-md phone-portrait:flex phone-portrait:flex-col phone-landscape:flex phone-landscape:flex-col",
    ),
];
