//! Racing: lap HUD, telemetry, standings, garage, results and the race banners.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "RacingLapHud.best",
        "the best lap time",
        "text-lg font-bold tabular-nums text-epic bg-well rounded-control",
    ),
    (
        "RacingLapHud.caption",
        "a timing caption",
        "text-xs leading-tight font-bold uppercase text-fg-muted text-shadow-tag",
    ),
    (
        "RacingLapHud.current",
        "the current lap time",
        "font-display text-3xl leading-none font-bold tabular-nums text-fg",
    ),
    (
        "RacingLapHud.gained",
        "places gained or lost",
        "text-sm font-bold uppercase text-hud-accent-ink group-data-trend-down/gained:text-foe-ink",
    ),
    (
        "RacingLapHud.lap",
        "the lap number; lit on the final lap",
        "font-display text-xl leading-none font-bold italic tabular-nums text-fg group-data-final/lap:text-hud-accent-ink",
    ),
    (
        "RacingLapHud.lap-label",
        "the lap caption; lit on the final lap",
        "group-data-final/lap:text-hud-accent-ink",
    ),
    (
        "RacingLapHud.laps",
        "the race's laps",
        "text-base font-bold tabular-nums text-fg-muted",
    ),
    (
        "RacingLapHud.last",
        "the last lap time",
        "text-lg font-bold tabular-nums text-fg",
    ),
    (
        "RacingLapHud.new-best",
        "the new best lap tag",
        "text-xs font-bold uppercase text-epic bg-well rounded-control animate-pop",
    ),
    (
        "RacingLapHud.position",
        "the player's place",
        "text-8xl italic group-data-compact/lap-hud:text-5xl",
    ),
    (
        "RacingLapHud.racers",
        "the field's size",
        "font-display text-xl leading-none italic font-bold tabular-nums text-fg-muted text-shadow-tag",
    ),
    ("RacingLapHud.root", "the lap readout's ink", "text-fg"),
    (
        "RacingLapHud.split",
        "the split time",
        "text-lg font-bold tabular-nums",
    ),
    (
        "RacingLapHud.trend",
        "the arrow of places gained or lost",
        "rotate-45 border-l-regular border-t-regular border-hud-accent group-data-trend-down/gained:border-b-regular group-data-trend-down/gained:border-r-regular group-data-trend-down/gained:border-l-0 group-data-trend-down/gained:border-t-0 group-data-trend-down/gained:border-foe",
    ),
    (
        "RacingTelemetry.gear",
        "the gear; turns at the shift point",
        "font-display text-display-sm leading-none font-bold tabular-nums text-hud-accent-fg bg-linear-to-b from-hud-accent-hi to-hud-accent rounded-control shadow-glow-sm shadow-hud-accent group-data-shift/tel:from-danger-hi group-data-shift/tel:to-danger group-data-shift/tel:shadow-danger",
    ),
    (
        "RacingTelemetry.light",
        "a shift light; pulses at the shift point",
        "rounded-full bg-track group-data-shift/tel:animate-pulse",
    ),
    (
        "RacingTelemetry.light.amber",
        "the next two shift lights, lit",
        "data-lit:bg-gold data-lit:shadow-glow-sm data-lit:shadow-gold",
    ),
    (
        "RacingTelemetry.light.green",
        "the first three shift lights, lit",
        "data-lit:bg-boon data-lit:shadow-glow-sm data-lit:shadow-boon",
    ),
    (
        "RacingTelemetry.light.red",
        "the last two shift lights, lit",
        "data-lit:bg-foe data-lit:shadow-glow-sm data-lit:shadow-foe",
    ),
    (
        "RacingTelemetry.rev-bar",
        "the rev bar's lean",
        "-skew-x-22",
    ),
    (
        "RacingTelemetry.rev.lit",
        "a lit rev segment",
        "bg-linear-to-b from-fg to-fg-muted",
    ),
    (
        "RacingTelemetry.rev.lit-red",
        "a lit rev segment in the red",
        "bg-foe shadow-glow-sm shadow-foe",
    ),
    (
        "RacingTelemetry.rev.off",
        "an unlit rev segment",
        "bg-track",
    ),
    (
        "RacingTelemetry.rev.red",
        "an unlit rev segment in the red",
        "bg-foe/30",
    ),
    ("RacingTelemetry.root", "the telemetry's ink", "text-fg"),
    (
        "RacingTelemetry.scale-label",
        "a rev scale figure; data-red: is in the red",
        "text-xs leading-none font-bold tabular-nums text-fg-muted data-red:text-foe-ink",
    ),
    (
        "RacingTelemetry.scale-tick",
        "a rev scale tick; data-red: is in the red",
        "bg-fg-muted data-red:bg-foe",
    ),
    (
        "RacingTelemetry.shift",
        "the shift call",
        "text-foe-ink animate-pulse",
    ),
    (
        "RacingTelemetry.speed",
        "the speed",
        "text-8xl italic group-data-compact/tel:text-5xl",
    ),
];
