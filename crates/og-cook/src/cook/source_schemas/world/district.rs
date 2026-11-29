//! District layout inputs. Polygon validity, least/greatest ordering, nonzero
//! density's grammar requirement and named rule/prop dependencies remain domain
//! checks. No inferred buildings or hidden gameplay composition are added.
use super::{super::ContentRef, scene::HlodInput};
use crate::cook::source_schemas::desc::Desc;
use og_api::wire;
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "scene", "x-og-aliases" = "procedural city, town generation, village, street grid, city blocks, lots, buildings, settlement, urban layout, CityEngine"))]
#[serde(deny_unknown_fields)]
pub struct DistrictInput {
    pub seed: Option<u32>,
    pub region: Region,
    pub streets: Option<Streets>,
    pub lots: Lots,
    pub buildings: Option<Buildings>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[schemars(extend("x-og-ref-kinds" = ["materials"]))]
    pub materials: ContentRef,
    pub cells: Option<Cells>,
    pub hlod: Option<HlodInput>,
    /// Omitted: merge generated static geometry.
    pub merge: Option<bool>,
    pub terrain: Option<Terrain>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Region {
    Area {
        #[schemars(extend("x-og-unit" = "m"))]
        points: Vec<[f64; 2]>,
    },
    Along {
        street: Street,
        #[schemars(extend("x-og-unit" = "m"))]
        depth: Option<f64>,
    },
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Street {
    pub name: Option<String>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub points: Vec<[f64; 2]>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub width: Option<f64>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub sidewalk: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Streets {
    /// Grid street settings are explicit, never inferred from authored streets.
    pub grid: Option<Grid>,
    #[serde(default)]
    pub streets: Vec<Street>,
    #[schemars(range(min = 0, max = 2), extend("x-og-unit" = "m"))]
    pub kerb: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Grid {
    #[schemars(extend("x-og-unit" = "m"))]
    pub size: [f64; 2],
    #[schemars(extend("x-og-unit" = "deg"))]
    pub turn: Option<f64>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub jitter: Option<f64>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub width: Option<f64>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub sidewalk: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Lots {
    /// Least/greatest dimensions in metres; ordering checked by layout domain.
    #[schemars(extend("x-og-unit" = "m"))]
    pub width: [f64; 2],
    #[schemars(extend("x-og-unit" = "m"))]
    pub depth: [f64; 2],
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Buildings {
    #[schemars(range(min = 0, max = 1))]
    pub density: Option<f64>,
    #[schemars(inner(range(min = 0)), extend("x-og-unit" = "m"))]
    pub height: Option<[f64; 2]>,
    pub height_noise: Option<HeightNoise>,
    #[serde(default)]
    pub rules: Vec<RuleUse>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct HeightNoise {
    #[schemars(range(min = 0), extend("x-og-unit" = "1/m"))]
    pub frequency: f64,
    #[schemars(range(min = 0, max = 1))]
    pub share: f64,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct RuleUse {
    #[schemars(extend("x-og-ref-kinds" = ["grammar"]))]
    pub grammar: ContentRef,
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub weight: Option<f64>,
    pub street: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Prop {
    #[schemars(length(min = 1))]
    pub name: String,
    #[schemars(extend("x-og-ref-kinds" = ["model"]))]
    pub model: ContentRef,
    #[schemars(extend("x-og-unit" = "m"))]
    pub every: Option<f64>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub jitter: Option<f64>,
    #[schemars(extend("x-og-unit" = "m"))]
    pub kerb: Option<f64>,
    pub corners: Option<bool>,
    pub street: Option<String>,
    pub collider: Option<Collider>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Collider {
    Box {
        #[schemars(extend("items" = {"type": "number", "exclusiveMinimum": 0}, "x-og-unit" = "m"))]
        size: [f64; 3],
    },
    Capsule {
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
        radius: f64,
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        height: f64,
    },
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Cells {
    #[schemars(range(min = 8, max = 4096), extend("x-og-unit" = "m"))]
    pub size: f64,
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub load: Option<f64>,
}

/// The terrain the district is laid on, in the terrain's own metres about
/// its centre. Its streets, pavements and lots follow the terrain's relief
/// smoothed over `smooth` metres (the terrain before any district); the
/// terrain takes that relief under its roadways (lowered by `depth`),
/// pavements and lots, and its banks (`section`) meet the terrain round
/// them, block backs and edges no lot takes included.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Terrain {
    #[schemars(extend("x-og-ref-kinds" = ["terrain"]))]
    pub terrain: ContentRef,
    /// Metres the ground lies below the roadways' surface (default 0.25).
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub depth: Option<f32>,
    /// Metres the relief is smoothed over (about a Gaussian this wide;
    /// default 40, 0 keeps the terrain's own).
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub smooth: Option<f32>,
    /// The banks round what the district builds on: og.procgen's
    /// SplineSection by the distance from its edge (its width and depth
    /// unused; shoulder, slopes, reach, round, lower and raise as the
    /// section states).
    pub section: Option<Desc<wire::SplineSection>>,
    /// The terrain layer its banks are painted with (a rubble or stone
    /// face), over the terrain's materials where the carve moved the
    /// ground by more than 0.1 m, fully past 0.5 m; omitted: the terrain's
    /// materials, which run after the carve and classify its banks.
    #[schemars(range(min = 0, max = 15))]
    pub layer: Option<u32>,
}

impl DistrictInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<DistrictInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("district input schema"))
    }
}
