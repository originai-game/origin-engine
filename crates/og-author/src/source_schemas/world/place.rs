//! A place's inputs: what it is for, and whichever of its layers the author
//! takes over. What each use is made of when nothing is said is the cook's
//! (`district::place`).
use super::super::ContentRef;
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// A building to walk into and play in, whole from what it is for: a tavern,
/// a house, a shop. `file.place({ use: "tavern" })` is a finished one: its
/// rooms, doors and stairs, furnished and lit, its colliders, its navmesh and
/// the spots where people stand. Every field changes one layer and leaves the
/// rest. The cook refuses one that cannot be played, naming what is wrong: a
/// room no one can walk to, one without a light, a spot no one can stand on.
///
/// `<id>` is a scene, standing on level ground with its front to +z. `<id>#nav` is its
/// navmesh (og.nav.load), for a body 0.3 m in radius. Its front door is shut
/// and the doors between its rooms stand open, each an og.Door on that navmesh;
/// its cupboards, drawers and chests are og.Doors that stand shut. Put
/// `...og.systems.interact` in GameDesc.systems: it turns them, and an
/// og.Interactor opens and shuts them. Whoever else is to come in or out opens
/// the front door too: a resident by `opensDoors` in the og.NavFilter beside
/// their og.NavAgent, an enemy by og.EncounterKind.opensDoors. Without that
/// system every one stays shut, and without `opensDoors` its front door is a
/// wall to them. `<id>#spots` is its table of og.Spot (og.table.load): `start`
/// before the front door, one `room` for each room, as large as it is, with
/// its purpose for a `role`, where one sleeps, eats and works, and `spawn` for
/// where enemies come from (og.EncounterSpawns.place): each room with floor to
/// stand on, and the yard behind and beside the building, never before its
/// front door. A spawn's `capacity` is how many bodies 0.4 m in radius fit
/// among the furniture.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "scene", "x-og-aliases" = "tavern, inn, pub, bar, house, home, cottage, shop, store, interior, furnished rooms, walkable building, level, playable scene, enterable building"))]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    /// Another seed is another of the same: other rooms, other furniture.
    pub seed: Option<u32>,
    pub r#use: Use,
    /// Its width along the front and its depth; omitted, what its use needs.
    #[schemars(extend("items" = {"type":"number", "minimum":5, "maximum":40}, "x-og-unit" = "m"))]
    pub size: Option<[f64; 2]>,
    /// Omitted: two, a shop one; fewer when its stairs find no place. Written,
    /// they all stand or the cook says why not.
    #[schemars(range(min = 1, max = 4))]
    pub storeys: Option<u32>,
    /// The ground floor's rooms, the one the front door opens into first;
    /// omitted, those of its use. Above it are bedrooms, a store and the
    /// landing the stairs come up to.
    #[schemars(length(min = 1, max = 8))]
    pub rooms: Option<Vec<Room>>,
    /// How its furniture and lamps are made; omitted, `rustic` in a tavern and
    /// `country` elsewhere.
    pub make: Option<Make>,
    /// How much stands and lies about in it, 0 only what its rooms cannot do
    /// without, 1 as much as fits; omitted, 0.8: rooms in use.
    #[schemars(range(min = 0, max = 1))]
    pub density: Option<f64>,
    /// Its surfaces by label, as a district's; omitted, limewash, oak and
    /// clay tiles. Besides a building's labels it needs `ground`; its
    /// furniture is of its own stuffs, and its beams of `frame`.
    #[schemars(extend("x-og-ref-kinds" = ["materials"]))]
    pub materials: Option<ContentRef>,
    /// Models in place of its own things, by name: `table`, `trestle` (a long
    /// one, by benches), `worktable`, `stool`, `chair`, `bench`, `counter`,
    /// `backbar` (the shelf behind a counter), `shelf`, `cabinet`,
    /// `wardrobe`, `drawers`, `bed`, `chest`, `crate`, `barrel`, `sack`,
    /// `basket`, `hearth`, `stove`, `chandelier`, `pendant`, `sconce`, `rug`,
    /// `candlestick`, `plate`, `bowl`, `mug`, `jug`, `bottle`, `pot`. Each
    /// stands on its origin (a chandelier and a pendant hang from it), faces
    /// +z, and takes the room of the one it replaces, whose colliders, spots
    /// and lights stay; its doors and drawers go.
    #[serde(default)]
    #[schemars(extend("additionalProperties" = {"$ref":"#/$defs/ContentRef","x-og-ref-kinds":["model"]}))]
    pub models: BTreeMap<String, ContentRef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Use {
    Tavern,
    House,
    Shop,
}

/// How furniture is made, as og.procgen.prop's PropMake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Make {
    /// Thick, rough and hand cut, under open beams.
    Rustic,
    /// A joiner's plain work, under open beams.
    Country,
    /// A cabinet maker's.
    Classic,
    /// Boards on steel.
    Industrial,
    /// Thin, smooth and unadorned.
    Modern,
}

/// A room and what it is for.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub purpose: Purpose,
    /// Its share of the floor against the others'; omitted: 1.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub share: Option<f64>,
}

/// What a room is for, which decides what stands in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    Taproom,
    Shop,
    Living,
    Kitchen,
    Store,
    Bedroom,
    /// Where the stairs come up: nothing but a light.
    Landing,
}

impl PlaceInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<PlaceInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("place input schema"))
    }
}
