//! Theme recipe shape. Dimension files, inheritance and colour parsing remain
//! with the existing theme resolver/compiler; pack structure is shared with E2.
use super::{ContentRef, InputSchema, JsonSchema, OnceLock};
use crate::cook::source_schemas::world::pack::PackInput;
use serde::Deserialize;

/// A UI recipe: the palette's colours, one value per dimension and a pack
/// patch over what they compile to, laid over the engine's default pack.
/// project.ts `ui.pack` names the recipe the game is drawn in. `og api list
/// --kind dimension` lists the dimensions with their values, and `og api list
/// --kind theme` the engine's example recipes (`og add style <name> --from
/// <recipe>` copies one).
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
    /// One value of the `material` dimension.
    pub material: Option<String>,
    /// One value of the `shape` dimension.
    pub shape: Option<String>,
    /// One value of the `type` dimension.
    #[serde(rename = "type")]
    pub typeface: Option<String>,
    /// One value of the `motion` dimension.
    pub motion: Option<String>,
    /// One value of the `ornament` dimension for every piece, or one per piece.
    pub ornament: Option<OrnamentInput>,
    /// One value of the `effects` dimension.
    pub effects: Option<String>,
    /// One value of the `sound` dimension.
    pub sound: Option<String>,
    /// One value of the `icons` dimension.
    pub icons: Option<String>,
    /// One value of the `density` dimension.
    pub density: Option<String>,
    /// One value of the `frame` dimension.
    pub frame: Option<String>,
    /// One value of the `selection` dimension.
    pub selection: Option<String>,
    /// One value of the `pattern` dimension.
    pub pattern: Option<String>,
    /// One value of the `heading` dimension.
    pub heading: Option<String>,
    /// One value of the `layout` dimension.
    pub layout: Option<String>,
    /// What no dimension value has, laid last: images, materials, emitters,
    /// slot classes (`variants`) and theme tokens. Colours written here win
    /// over the palette `color` derives.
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
        variant: Option<String>,
        /// Whether the theme's one palette is a dark or a light one: how the
        /// palette engine derives it. Unset is dark.
        tone: Option<ThemeTone>,
    }
}
words!(ThemeTone { Light, Dark });

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum OrnamentInput {
    All(String),
    Slots(OrnamentSlots),
}
input! {
    /// Per-piece names from the ornament dimension, not arbitrary object keys.
    OrnamentSlots {
        button: Option<String>,
        panel: Option<String>,
        plate: Option<String>,
        slot: Option<String>,
        chip: Option<String>,
    }
}
