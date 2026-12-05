//! Theme recipe shape. Dimension files, inheritance and colour parsing remain
//! with the existing theme resolver/compiler; pack structure is shared with E2.
use super::{ContentRef, InputSchema, JsonSchema, OnceLock};
use crate::cook::source_schemas::world::pack::PackInput;
use serde::Deserialize;

/// A UI recipe: the palette's colours, one value per token dimension and a
/// pack patch over what they compile to, laid over the engine's default pack.
/// The recipe's surfaces are slot classes in its pack patch (`variants`).
/// project.ts `ui.pack` names the recipe the game is drawn in. `og api list
/// --kind dimension` lists the dimensions with their values. The game writes
/// its recipe: the engine ships none.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "pack"))]
#[serde(deny_unknown_fields)]
pub struct ThemeInput {
    /// One line on what the recipe is, for whoever reads it next.
    pub about: Option<String>,
    /// A recipe of the project this one starts from: its keys first, then this one's over them.
    #[schemars(extend("x-og-ref-factories" = ["theme"]))]
    pub extends: Option<ContentRef>,
    /// The colours the palette is derived from.
    pub color: Option<ThemeColor>,
    /// One value of the `shape` dimension.
    pub shape: Option<String>,
    /// One value of the `surface` dimension (`glass`, `lipped`, `wood`, `brushed`, `ink`, `neon`, `pixel`).
    pub surface: Option<String>,
    /// One value of the `type` dimension.
    #[serde(rename = "type")]
    pub typeface: Option<String>,
    /// One value of the `motion` dimension.
    pub motion: Option<String>,
    /// One value of the `effects` dimension.
    pub effects: Option<String>,
    /// One value of the `sound` dimension.
    pub sound: Option<String>,
    /// One value of the `icons` dimension.
    pub icons: Option<String>,
    /// One value of the `density` dimension.
    pub density: Option<String>,
    /// One value of the `layout` dimension.
    pub layout: Option<String>,
    /// What no dimension value has, laid last: images, materials, emitters,
    /// slot classes (`variants`: the recipe's surfaces, over the default
    /// pack's slots) and theme tokens. Colours written here win over the
    /// palette `color` derives.
    pub pack: Option<PackInput>,
}

impl ThemeInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<ThemeInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("theme input schema"))
    }
}

input! {
    ThemeColor {
        /// Any independent literal CSS colour; domain parsing rejects variables.
        source: Option<String>,
        /// Any independent literal CSS colour.
        accent: Option<String>,
        /// Any independent literal CSS colour.
        neutral: Option<String>,
        /// Any independent literal CSS colour.
        danger: Option<String>,
        /// Any independent literal CSS colour.
        warn: Option<String>,
        /// Any independent literal CSS colour.
        success: Option<String>,
        /// Any independent literal CSS colour.
        info: Option<String>,
        /// Any independent literal CSS colour.
        team: Option<String>,
        /// Any independent literal CSS colour.
        hud: Option<String>,
        /// Palette saturation and tint scale (`tonal`, `vibrant`, `fidelity`, `muted`).
        variant: Option<ThemeColorVariant>,
        /// Whether the theme's one palette is a dark or a light one: how the
        /// palette engine derives it. Unset is dark.
        tone: Option<ThemeTone>,
        /// The OKLCH chroma the neutral surfaces may carry, so they take the
        /// neutral seed's tint (warm wood, parchment, violet dusk). Unset is
        /// the `variant`'s own.
        #[schemars(range(min = 0, max = 0.14))]
        neutral_chroma: Option<f32>,
    }
}
words!(ThemeTone { Light, Dark });
words!(ThemeColorVariant {
    Tonal,
    Vibrant,
    Fidelity,
    Muted
});
