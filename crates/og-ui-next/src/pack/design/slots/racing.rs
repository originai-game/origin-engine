//! Racing: lap HUD, telemetry, standings, garage, results and the race banners.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "RacingBanner.figure",
        "the banner's figure; the countdown's number is larger and lit",
        "font-display text-display-sm leading-tight font-bold italic tabular-nums tracking-kicker uppercase text-fg text-shadow-tag @max-reflow/banner-body:text-xl group-data-compact/banner:text-xl group-data-kind-countdown/plate:text-8xl group-data-kind-countdown/plate:leading-none group-data-kind-countdown/plate:tracking-normal group-data-kind-countdown/plate:bg-linear-to-b group-data-kind-countdown/plate:from-fg group-data-kind-countdown/plate:to-hud-accent-ink group-data-kind-countdown/plate:bg-clip-text",
    ),
    (
        "RacingBanner.place",
        "the place the banner announces",
        "font-display text-display-sm font-bold italic tabular-nums text-gold text-shadow-tag @max-reflow/banner-body:text-xl",
    ),
    (
        "RacingBanner.detail",
        "the banner's detail at small size",
        "@max-reflow/banner-body:tracking-normal",
    ),
    ("RacingBanner.root", "the banner's ink", "text-fg"),
    (
        "RacingBanner.enter",
        "a banner's entrance",
        "transition duration-base ease-out starting:opacity-0 starting:translate-y-sm",
    ),
    (
        "RacingBanner.countdown",
        "a countdown number's stamp",
        "animate-stamp",
    ),
    ("RacingBonus.root", "the bonus readout's ink", "text-fg"),
    (
        "RacingBonus.meter",
        "the bonus meter's caption",
        "tracking-kicker text-hud-accent-ink @max-reflow/bonus-body:tracking-normal",
    ),
    (
        "RacingBonus.track",
        "the bonus meter's track",
        "-skew-x-22 bg-well ring ring-rim",
    ),
    (
        "RacingBonus.fill",
        "the bonus meter's fill",
        "bg-linear-to-r from-hud-accent to-hud-accent-hi shadow-glow shadow-hud-accent",
    ),
    ("RacingBonus.award", "an award's stamp", "animate-stamp"),
    (
        "RacingBonus.points",
        "the points awarded",
        "font-display text-display-xl leading-none italic font-bold tabular-nums text-fg",
    ),
    (
        "RacingBonus.points-fill",
        "the points' lit fill",
        "bg-linear-to-b from-fg to-hud-accent-ink bg-clip-text @max-reflow/bonus-body:text-xl group-data-compact/bonus:text-xl",
    ),
    (
        "RacingBonus.detail",
        "the award's detail",
        "text-gold @max-reflow/bonus-body:tracking-normal",
    ),
    ("RacingBoost.root", "the boost readout's ink", "text-fg"),
    ("RacingBoost.image", "the boost's picture", "rounded-card"),
    (
        "RacingBoost.label",
        "the boost's label",
        "text-ally-ink @max-reflow/boost-body:tracking-normal",
    ),
    (
        "RacingBoost.key",
        "the boost's key cap",
        "bg-linear-to-b from-key-hi to-key-lo text-key-fg rounded-control shadow-key text-xs leading-normal font-bold tabular-nums",
    ),
    (
        "RacingBoost.track",
        "the boost meter's track",
        "-skew-x-22 bg-well shadow-plate ring ring-rim",
    ),
    (
        "RacingBoost.fill",
        "the boost meter's fill; glows while firing",
        "bg-linear-to-r from-ally to-ally-ink group-data-firing/boost:shadow-glow group-data-firing/boost:shadow-ally group-data-firing/boost:animate-pulse",
    ),
    ("RacingBoost.cell", "a cut between boost cells", "bg-tile"),
    ("RacingCar.root", "the car readout's ink", "text-fg"),
    (
        "RacingCar.caption",
        "a car caption at small size",
        "@max-reflow/car-body:tracking-normal",
    ),
    (
        "RacingCar.tyre",
        "a tyre's wear; data-good:, data-worn: and data-bad: by state",
        "text-xs leading-normal font-bold tabular-nums data-good:text-boon-ink data-worn:text-gold data-bad:text-danger",
    ),
    (
        "RacingCar.fuel-caption",
        "the fuel caption; turns when low",
        "@max-reflow/car-body:tracking-normal group-data-low/car:text-foe-ink",
    ),
    (
        "RacingCar.fuel-track",
        "the fuel gauge's track; glows when low",
        "-skew-x-22 bg-well ring ring-rim group-data-low/car:shadow-glow group-data-low/car:shadow-foe group-data-low/car:ring group-data-low/car:ring-foe",
    ),
    (
        "RacingCar.fuel-fill",
        "the fuel gauge's fill; turns when low",
        "bg-fg group-data-low/car:bg-foe group-data-low/car:shadow-glow group-data-low/car:shadow-foe",
    ),
    (
        "RacingCar.fuel",
        "the fuel figure",
        "text-xs font-bold tabular-nums text-fg",
    ),
    (
        "RacingCar.pit",
        "the pit call's tag",
        "bg-gold rounded-control text-gold-fg",
    ),
    (
        "RacingCar.pit-label",
        "the pit call's words",
        "text-xs leading-loose font-bold tracking-label uppercase @max-reflow/car-body:tracking-normal",
    ),
    (
        "RacingGarage.button",
        "a garage button's label type",
        "text-caption font-bold tracking-label uppercase text-fg disabled:opacity-dim",
    ),
    (
        "RacingGarage.step",
        "a previous or next button's ink",
        "text-fg",
    ),
    (
        "RacingGarage.go",
        "a buy or select button's label type",
        "text-caption font-bold tracking-label uppercase disabled:opacity-dim",
    ),
    (
        "RacingGarage.keycap",
        "a key cap's glyph",
        "text-lg leading-none",
    ),
    (
        "RacingGarage.root",
        "the garage's ground",
        "bg-tile text-fg",
    ),
    (
        "RacingGarage.shade",
        "the shade over the garage's ground",
        "bg-linear-to-b from-well via-transparent to-plate-lo",
    ),
    (
        "RacingGarage.heading",
        "the garage's heading",
        "text-xs leading-snug font-semibold tracking-label uppercase",
    ),
    (
        "RacingGarage.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "RacingGarage.spotlight",
        "the light behind the shown vehicle",
        "bg-radial from-accent/20 to-transparent to-75%",
    ),
    (
        "RacingGarage.vehicle",
        "the shown vehicle's glyph",
        "text-fg-subtle opacity-dim",
    ),
    (
        "RacingGarage.title",
        "the shown vehicle's name",
        "font-display text-display-xl @max-reflow/garage-body:text-title leading-none font-bold italic uppercase text-fg text-shadow-lift",
    ),
    (
        "RacingGarage.step-icon",
        "the previous button's glyph",
        "text-fg",
    ),
    (
        "RacingGarage.count",
        "which vehicle of how many",
        "text-lg font-bold tabular-nums text-fg text-shadow-lift",
    ),
    (
        "RacingGarage.strip",
        "the vehicle strip's edge fade",
        "mask-scroll-x",
    ),
    (
        "RacingGarage.tab",
        "a vehicle tab",
        "transition duration-control",
    ),
    (
        "RacingGarage.tab.locked",
        "a locked vehicle tab's ink",
        "text-fg-muted",
    ),
    ("RacingGarage.tab.open", "a vehicle tab's ink", "text-fg"),
    (
        "RacingGarage.tab-title",
        "a vehicle tab's name",
        "text-caption leading-tight font-bold",
    ),
    (
        "RacingLapHud.caption",
        "a timing caption",
        "text-2xs leading-tight font-bold tracking-label uppercase text-fg-muted @max-reflow/lap-hud-body:tracking-normal",
    ),
    ("RacingLapHud.root", "the lap readout's ink", "text-fg"),
    (
        "RacingLapHud.position",
        "the player's place",
        "text-8xl italic @max-reflow/lap-hud-body:text-5xl group-data-compact/lap-hud:text-5xl",
    ),
    (
        "RacingLapHud.racers",
        "the field's size",
        "font-display text-xl leading-none italic font-bold tabular-nums text-fg-muted text-shadow-tag @max-reflow/lap-hud-body:text-base",
    ),
    (
        "RacingLapHud.lap-label",
        "the lap caption; lit on the final lap",
        "group-data-final/lap:text-hud-accent-ink",
    ),
    (
        "RacingLapHud.lap",
        "the lap number; lit on the final lap",
        "font-display text-xl leading-none font-bold italic tabular-nums text-fg group-data-final/lap:text-hud-accent-ink",
    ),
    (
        "RacingLapHud.laps",
        "the race's laps",
        "text-caption font-bold tabular-nums text-fg-muted",
    ),
    (
        "RacingLapHud.current",
        "the current lap time",
        "font-display text-title leading-none font-bold tabular-nums text-fg",
    ),
    (
        "RacingLapHud.trend",
        "the arrow of places gained or lost",
        "-rotate-45 border-l-regular border-b-regular border-hud-accent group-data-trend-down/gained:rotate-45 group-data-trend-down/gained:border-t-regular group-data-trend-down/gained:border-r-regular group-data-trend-down/gained:border-l-0 group-data-trend-down/gained:border-b-0 group-data-trend-down/gained:border-foe",
    ),
    (
        "RacingLapHud.gained",
        "places gained or lost",
        "text-2xs font-bold tracking-label uppercase text-hud-accent-ink group-data-trend-down/gained:text-foe-ink @max-reflow/lap-hud-body:tracking-normal",
    ),
    (
        "RacingLapHud.new-best",
        "the new best lap tag",
        "text-2xs font-bold tracking-label uppercase text-epic bg-well rounded-control",
    ),
    (
        "RacingLapHud.last",
        "the last lap time",
        "text-sm font-bold tabular-nums text-fg",
    ),
    (
        "RacingLapHud.best",
        "the best lap time",
        "text-sm font-bold tabular-nums text-epic bg-well rounded-control",
    ),
    (
        "RacingLapHud.split",
        "the split time",
        "text-sm font-bold tabular-nums",
    ),
    ("RacingPedals.root", "the pedals' ink", "text-fg"),
    (
        "RacingPedals.track",
        "a pedal gauge's track",
        "-skew-x-6 bg-well ring ring-rim",
    ),
    (
        "RacingPedals.throttle",
        "the throttle fill",
        "bg-linear-to-t from-boon to-boon-ink shadow-glow-sm shadow-boon",
    ),
    (
        "RacingPedals.label",
        "a pedal's label at small size",
        "@max-reflow/pedals-body:tracking-normal",
    ),
    (
        "RacingPedals.brake",
        "the brake fill",
        "bg-linear-to-t from-foe to-foe-ink shadow-glow-sm shadow-foe",
    ),
    (
        "RacingResults.fastest",
        "the fastest lap tag's ink",
        "text-epic",
    ),
    (
        "RacingResults.unplaced",
        "a retired or disqualified racer's state",
        "text-foe-ink",
    ),
    ("RacingStandings.root", "the standings' ink", "text-fg"),
    (
        "RacingStandings.list",
        "the scrolling list's edge fade",
        "mask-scroll-y",
    ),
    (
        "RacingStandings.row",
        "a racer's row; data-retired: is retired",
        "rounded-control data-retired:opacity-muted",
    ),
    (
        "RacingStandings.row.player",
        "the player's row",
        "bg-linear-to-r from-hud-accent to-hud-accent/90 text-hud-accent-fg shadow-glow-sm shadow-hud-accent",
    ),
    (
        "RacingStandings.position",
        "a racer's place",
        "leading-tight font-display text-reading font-bold italic tabular-nums text-fg bg-plate-hi group-data-player/srow:bg-well group-data-player/srow:text-fg @max-reflow/standings-body:text-caption",
    ),
    (
        "RacingStandings.swatch",
        "a racer's colour strip",
        "bg-sheen group-data-retired/srow:grayscale",
    ),
    (
        "RacingStandings.name",
        "a racer's name",
        "text-sm font-semibold uppercase tracking-sm text-fg group-data-retired/srow:text-fg-muted group-data-player/srow:text-hud-accent-fg @max-reflow/standings-body:text-caption",
    ),
    (
        "RacingStandings.gap",
        "a racer's gap to the leader",
        "text-sm font-bold tabular-nums text-fg data-leader:text-fg-muted group-data-player/srow:text-hud-accent-fg group-data-player/srow:data-leader:text-hud-accent-fg @max-reflow/standings-body:text-caption",
    ),
    ("RacingTelemetry.root", "the telemetry's ink", "text-fg"),
    (
        "RacingTelemetry.light.green",
        "the first three shift lights, lit",
        "data-lit:bg-boon data-lit:shadow-glow-sm data-lit:shadow-boon",
    ),
    (
        "RacingTelemetry.light.amber",
        "the next two shift lights, lit",
        "data-lit:bg-gold data-lit:shadow-glow-sm data-lit:shadow-gold",
    ),
    (
        "RacingTelemetry.light.red",
        "the last two shift lights, lit",
        "data-lit:bg-foe data-lit:shadow-glow-sm data-lit:shadow-foe",
    ),
    (
        "RacingTelemetry.light",
        "a shift light; pulses at the shift point",
        "rounded-full bg-track group-data-shift/tel:animate-pulse",
    ),
    (
        "RacingTelemetry.rev-bar",
        "the rev bar's lean",
        "-skew-x-22",
    ),
    (
        "RacingTelemetry.rev.lit-red",
        "a lit rev segment in the red",
        "bg-foe shadow-glow-sm shadow-foe",
    ),
    (
        "RacingTelemetry.rev.lit",
        "a lit rev segment",
        "bg-linear-to-b from-fg to-fg-muted",
    ),
    (
        "RacingTelemetry.rev.red",
        "an unlit rev segment in the red",
        "bg-foe/30",
    ),
    (
        "RacingTelemetry.rev.off",
        "an unlit rev segment",
        "bg-track",
    ),
    (
        "RacingTelemetry.scale-tick",
        "a rev scale tick; data-red: is in the red",
        "bg-fg-muted data-red:bg-foe",
    ),
    (
        "RacingTelemetry.scale-label",
        "a rev scale figure; data-red: is in the red",
        "text-2xs leading-none font-bold tabular-nums text-fg-muted data-red:text-foe-ink",
    ),
    (
        "RacingTelemetry.speed",
        "the speed",
        "text-8xl italic @max-reflow/telemetry-body:text-5xl group-data-compact/tel:text-5xl",
    ),
    (
        "RacingTelemetry.gear",
        "the gear; turns at the shift point",
        "font-display text-display-sm leading-none font-bold tabular-nums text-hud-accent-fg bg-linear-to-b from-hud-accent-hi to-hud-accent rounded-control shadow-glow-sm shadow-hud-accent group-data-shift/tel:from-danger-hi group-data-shift/tel:to-danger group-data-shift/tel:shadow-danger @max-reflow/telemetry-body:text-title",
    ),
    (
        "RacingTelemetry.shift",
        "the shift call",
        "text-foe-ink animate-pulse",
    ),
];
