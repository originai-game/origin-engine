//! District layout inputs. Polygon validity, least/greatest ordering, nonzero
//! density's rule requirement and named rule/prop dependencies remain domain
//! checks. No inferred buildings or hidden gameplay composition are added.
use super::{super::ContentRef, scene::HlodInput};
use crate::source_schemas::desc::Desc;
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
    /// Its centre line. It may bend and end inside a block: the lots follow
    /// it. A bend too tight for the street's width is an error naming the
    /// place.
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
    /// Where two streets meet one lot fronts both. At 70 to 110 degrees it is
    /// as wide and deep as any other; at sharper corners it is up to twice as
    /// wide, and a rule whose `area` or `frontage` stops short of that leaves
    /// it empty. At less than 60 degrees it is cut flat across the tip, half
    /// the least width wide, and fronts the street there too.
    #[schemars(extend("x-og-unit" = "m"))]
    pub width: [f64; 2],
    #[schemars(extend("x-og-unit" = "m"))]
    pub depth: [f64; 2],
}

/// The lots' buildings: each lot takes one with chance `density`, by the
/// rules as a file.buildings plot does (og.procgen.building's mechanism,
/// one entity per building with its storeys' models, probes, trimesh
/// collider and og.Door leaves), standing on the lot's ground. Its doors
/// stand shut: og.systems.interact turns them, a file.navmesh of the scene
/// links them, and whoever has og.NavFilter's `opensDoors` paths through.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Buildings {
    #[schemars(range(min = 0, max = 1))]
    pub density: Option<f64>,
    /// The rules, in order. The cook warns of one that fits no lot, with how
    /// much wider or deeper the nearest would have to be.
    #[serde(default)]
    pub rules: Vec<RuleUse>,
    /// The model each piece kind (an opening's, corner's or furnishing's
    /// `kind`) places, by index, as an entity; null places nothing of
    /// that kind; absent, no pieces are placed.
    #[schemars(length(max = 65_536), extend("x-og-ref-kinds" = ["model"]))]
    pub pieces: Option<Vec<Option<ContentRef>>>,
    /// What hangs outside the buildings, hung unless this says otherwise:
    /// `false` nothing, or the share of the places for each kind that has
    /// it. Signs and awnings go to the shop windows on the street, shutters
    /// and window boxes to the windows above, gutters under the eaves with
    /// a downpipe each, a lamp and a letter box beside a street door,
    /// washing lines across alleys and back yards, never over a street.
    pub fittings: Option<Fittings>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum Fittings {
    /// false: none; true: the usual ones.
    Hung(bool),
    Shares(FittingShares),
}

/// Shares from 0 (none) to 1 (every place it fits); one left out is as usual.
/// Each is an og.procgen.prop kind.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FittingShares {
    /// The makes (og.procgen.prop's PropMake) its buildings draw from, a
    /// building's fittings all of one (default country and classic).
    #[schemars(length(min = 1))]
    pub makes: Option<Vec<super::place::Make>>,
    /// Shop fronts with a sign (default 0.85).
    #[schemars(range(min = 0, max = 1))]
    pub fascia: Option<f64>,
    /// Shop fronts with awnings, where they clear the pavement by 2.2 m
    /// (default 0.7).
    #[schemars(range(min = 0, max = 1))]
    pub awning: Option<f64>,
    /// Buildings with shutters on the windows above (default 0.45).
    #[schemars(range(min = 0, max = 1))]
    pub shutters: Option<f64>,
    /// Windows above with a box of flowers (default 0.25).
    #[schemars(range(min = 0, max = 1))]
    pub window_box: Option<f64>,
    /// Buildings with gutters and downpipes (default 1).
    #[schemars(range(min = 0, max = 1))]
    pub gutter: Option<f64>,
    /// Street doors with a lamp, lit (default 0.5).
    #[schemars(range(min = 0, max = 1))]
    pub wall_lamp: Option<f64>,
    /// Street doors with a letter box (default 0.6).
    #[schemars(range(min = 0, max = 1))]
    pub letterbox: Option<f64>,
    /// Alleys and yards between two walls with a washing line (default 0.5).
    #[schemars(range(min = 0, max = 1))]
    pub clothesline: Option<f64>,
}

/// A rule: which lots it takes and the building it puts on one.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct RuleUse {
    /// Its share among the rules that take a lot (default 1).
    #[schemars(range(min = 0))]
    pub weight: Option<f64>,
    /// Only lots on this street.
    pub street: Option<String>,
    /// The lot areas it takes, least and most.
    #[schemars(extend("x-og-unit" = "m²"))]
    pub area: Option<[f64; 2]>,
    /// The frontages it takes (the lot's street edge), least and most.
    #[schemars(extend("x-og-unit" = "m"))]
    pub frontage: Option<[f64; 2]>,
    /// Metres the footprint stands in from the lot's edges: those on its
    /// street, those beside a neighbour and those on the ground behind.
    #[schemars(extend("x-og-unit" = "m"))]
    pub setback: Option<[f64; 3]>,
    /// The building: og.procgen.building's BuildingDesc. Its plot and
    /// ground are the lot's (left out here) and its seed is the lot's. Its
    /// footprint left out is the lot, less `setback`; one of its own (a
    /// round tower's ring, an L) stands on the lot turned to face its
    /// street, x metres along the frontage from its middle and y metres in
    /// from it, and the rule takes no lot it does not fit in.
    pub building: Desc<wire::BuildingDesc>,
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
/// its centre. Its streets are corridors of the terrain, as a roads
/// stage's roads are: each street's line follows the ground, smoothed
/// over `smooth` metres, and `section` is conformed along it, as wide as
/// its roadway and pavements; `parts` paint its bands. Its lots are
/// levelled as plots are, each to its ground's mean, blending back over
/// `bank`. Its streets, pavements, lots and props lie on the ground that
/// leaves.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Terrain {
    #[schemars(extend("x-og-ref-kinds" = ["terrain"]))]
    pub terrain: ContentRef,
    /// The streets' cross-section, og.procgen's CorridorSection. The parts
    /// before the one named `pavement` share half of each street's roadway
    /// out by their widths (one, or a crown, ruts and shoulders); `pavement`
    /// is as wide as the street's own and left out where it has none; the
    /// parts after it lie beyond (a verge). Its parts' layers paint the
    /// terrain's paint overlay; its clearance is the ground under the
    /// district's roadway surface.
    pub section: Option<Desc<wire::CorridorSection>>,
    /// How the section changes along each street, og.procgen's
    /// CorridorVaryDesc; omitted, not at all, and in a village by its
    /// defaults.
    pub vary: Option<Desc<wire::CorridorVaryDesc>>,
    /// Metres a street's height is smoothed over along it (default 40).
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub smooth: Option<f32>,
    /// Metres a levelled lot blends back to the ground over (default 6).
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub bank: Option<f32>,
}

impl DistrictInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<DistrictInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("district input schema"))
    }
}
