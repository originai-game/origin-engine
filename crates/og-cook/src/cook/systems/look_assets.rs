/// The built-in presets `extends` names by slug: the engine's
/// `templates/looks/<slug>.ts`, compiled into the cook: one per style of
/// the knowledge package's catalogue (`packages/knowledge/looks/catalogue.json`).
pub const PRESETS: &[(&str, &str)] = &[
    (
        "cinematic",
        include_str!("../../../../../templates/looks/cinematic.ts"),
    ),
    (
        "realistic-indoor",
        include_str!("../../../../../templates/looks/realistic-indoor.ts"),
    ),
    (
        "realistic-outdoor",
        include_str!("../../../../../templates/looks/realistic-outdoor.ts"),
    ),
    (
        "storybook",
        include_str!("../../../../../templates/looks/storybook.ts"),
    ),
];

/// The presets' variants (`templates/looks/variants/<slug>/`), compiled into
/// the cook: `(slug, variant, layer)`. A variant is the preset under another
/// light (a night); a view is a camera or drawing choice, not a look layer.
pub const VARIANT_LAYERS: &[(&str, &str, &str)] = &[(
    "realistic-outdoor",
    "night",
    include_str!("../../../../../templates/looks/variants/realistic-outdoor/night.ts"),
)];

/// The moods' layers (`templates/looks/moods/`), compiled
/// into the cook: `(mood, None)` is the layer for every style; a keyed entry
/// replaces it for one preset or `<slug>.<variant>`.
pub const MOOD_LAYERS: &[(&str, Option<&str>, &str)] = &[
    (
        "bright",
        None,
        include_str!("../../../../../templates/looks/moods/bright.ts"),
    ),
    (
        "dark",
        None,
        include_str!("../../../../../templates/looks/moods/dark.ts"),
    ),
    (
        "warm",
        None,
        include_str!("../../../../../templates/looks/moods/warm.ts"),
    ),
    (
        "cold",
        None,
        include_str!("../../../../../templates/looks/moods/cold.ts"),
    ),
    (
        "soft",
        None,
        include_str!("../../../../../templates/looks/moods/soft.ts"),
    ),
    (
        "high-contrast",
        None,
        include_str!("../../../../../templates/looks/moods/high-contrast.ts"),
    ),
];

/// The engine's built-in look assets, by bundle id: the canvas textures a
/// look names in `Stylise.paintCanvas` and the palettes it names in
/// `Stylise.palette`, made by `templates/looks/assets/generate.ts` (CC0)
/// and compiled into the cook. A look writes `"@canvas/linen.png"`; a game that names one has it cooked into its
/// bundle under the id, where `og.load.texture`/`og.load.palette` find it
/// too.
pub static BUILTINS: &[(&str, &[u8])] = &[
    (
        "@canvas/linen.png",
        include_bytes!("../../../../../templates/looks/assets/canvas/linen.png"),
    ),
    (
        "@palettes/1bit-bright.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/1bit-bright.hex"),
    ),
    (
        "@palettes/1bit-cold.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/1bit-cold.hex"),
    ),
    (
        "@palettes/1bit-dark.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/1bit-dark.hex"),
    ),
    (
        "@palettes/1bit-soft.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/1bit-soft.hex"),
    ),
    (
        "@palettes/1bit-warm.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/1bit-warm.hex"),
    ),
    (
        "@palettes/1bit.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/1bit.hex"),
    ),
    (
        "@palettes/bright32.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/bright32.hex"),
    ),
    (
        "@palettes/dusk16.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/dusk16.hex"),
    ),
    (
        "@palettes/lcd2.hex",
        include_bytes!("../../../../../templates/looks/assets/palettes/lcd2.hex"),
    ),
];
