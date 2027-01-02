//! A place's inputs: what it is for, and whichever of its layers the author
//! takes over. What each use is made of when nothing is said is the cook's
//! (`district::place`).
use super::super::ContentRef;
use super::district::{Lots, Street, Terrain};
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// A building to walk into and play in, or a street or a village of them,
/// whole from what it is for: a tavern, a house, a shop, a street, a village.
/// `file.place({ use: "tavern" })` is a finished one: its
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
///
/// A `street` is a roadway between pavements with a building on every lot
/// along it (`plan`), each to walk into, on one navmesh and in one table of
/// spots: the buildings are `<id>/building-0` and on, their spots
/// `building-0/bed-1`, every link its own. `start` is on the pavement at the
/// street's first end, a `spawn` at its last. What stands in a building's
/// rooms, and its lamps, are there only near it (`plan.interiors`): an
/// og.StreamCell round each, loaded by og.StreamAnchor or the camera. Its
/// roadway is what og.traffic.roads takes by `content`.
///
/// A `village` is lanes that meet at a green with a well, and houses in yards
/// of their own along them, thicker by the green and turned as their lane
/// turns, with kitchen gardens, fences, hedges and trees, and fields at its
/// edge. Its buildings and spots are named as a street's; one more, `green`,
/// is where people meet. It comes with its own land, meadow and woods 320 m
/// across, or lies on a terrain of the world's (`plan.terrain`): its lanes are
/// then graded into that terrain and its yards levelled, and the place is put
/// where the terrain is. `start` is where its first lane comes in, a `spawn`
/// where that goes out.
///
/// A `dungeon` is chambers of stone 6 m under the land with passages between
/// them (`plan.count` chambers, 9 when nothing is said), and stairs down into
/// the first. One way leads to the last, the lair, whose door is locked: an
/// og.Door whose og.Interactable is `disabled`, which the game enables once
/// the key is found. Its spots are `start` on the land by the stairs, a `room`
/// and a `spawn` for each chamber with what it is for as `role`, and `key`,
/// where the key belongs: always this side of the locked door.
///
/// A `castle` is a ring of round towers (`plan.towers`) with a curtain wall
/// from each to the next, a gatehouse in its front whose two leaves stand open,
/// and in the ward (`plan.ward`) a keep that rises past the walls, one great
/// hall within open to its roof, a well and, as far as there is room, lodgings,
/// a kitchen and a store: the cook warns of each it leaves out. Flights of
/// steps lead up to the walk on the walls, which goes round through every tower
/// and over the gate. Its buildings and spots are named as a street's, by what
/// each is: `<id>/keep`, `keep/bench-1`; `start` is before the gate, and each
/// tower has a `spawn` on the ground (`tower-0`) and one on the walk
/// (`guard-0`). It brings level ground with it, or stands on a terrain of the
/// world's (`plan.terrain`, `plan.at`), levelled under and about it; the place
/// is then put where the terrain is.
///
/// A `desert` is land to walk out into, a kilometre of it (`land`): a dry river's
/// bed winds through it, stony ground with table mountains of bedded rock to one
/// side and dunes to the other, cacti and thin scrub thickest by the bed, stones
/// fallen from the walls, and a hot hazy afternoon's light and wind.
/// `file.place({ use: "desert" })` is a finished one. `start` is in the bed
/// where it comes into the middle of the land, a `spawn` where it leaves it, and
/// `<id>#nav` covers the 380 m between. Its ground is the terrain
/// `<id>#terrain`, which a village or a castle lies on by naming it as its
/// `plan.terrain`; nothing of the desert's then grows or lies in their way.
/// The bed runs by the land's middle, so say the village's `plan.lanes` too, on
/// level ground beside it (`og preview terrain '<id>#terrain'` draws it).
/// Its time of day, season, sky, wind and fog are its scene's resources: what
/// the game sets after it is loaded stands.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "scene", "x-og-aliases" = "tavern, inn, pub, bar, house, home, cottage, shop, store, interior, furnished rooms, walkable building, street, high street, row of houses, level, playable scene, enterable building, village, hamlet, settlement, farmstead, village green, dungeon, crypt, catacombs, underground, castle, fortress, stronghold, keep, citadel, battlements, curtain wall, desert, dunes, wilderness, natural environment, biome, landscape, badlands, mesa, canyon country, open world"))]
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
    /// without, 1 as much as fits; omitted, 0.8: rooms in use. A desert's is how
    /// much grows in it; omitted, 0.5.
    #[schemars(range(min = 0, max = 1))]
    pub density: Option<f64>,
    /// Whether its hearths and stoves burn; omitted, true. A hearth's fire,
    /// its flames, sparks and light at once, is the og.Vfx on its entity
    /// `fire` (`<id>/hearth-1/fire`), lit or not: write `startTick` to light
    /// it, `stopTick` to put it out, `amount` for how high it burns, `asset`
    /// for an effect of your own.
    pub fires: Option<bool>,
    /// Its surfaces by label, as a district's; omitted, limewash, oak and
    /// clay tiles. Besides a building's labels it needs `ground`, a street
    /// `road`, `pavement` and `kerb` and a village `pavement`; its furniture is of its own stuffs, and
    /// its beams of `frame`.
    #[schemars(extend("x-og-ref-kinds" = ["materials"]))]
    pub materials: Option<ContentRef>,
    /// Models in place of its own things, by name: `table`, `trestle` (a long
    /// one, by benches), `worktable`, `stool`, `chair`, `bench`, `counter`,
    /// `backbar` (the shelf behind a counter), `shelf`, `cabinet`,
    /// `wardrobe`, `drawers`, `bed`, `chest`, `crate`, `barrel`, `sack`,
    /// `basket`, `hearth`, `stove`, `chandelier`, `pendant`, `sconce`, `rug`,
    /// in a castle's hall `fireplace`, `highseat` and `corona`,
    /// `candlestick`, `plate`, `bowl`, `mug`, `jug`, `bottle`, `pot`; out of
    /// doors `streetlamp`, `seat`, `sign` (its wall at -x), `well`, `cart`,
    /// `trough` and `fence` (2.4 m of it along x). Each
    /// stands on its origin (a chandelier, a corona and a pendant hang from it), faces
    /// +z, and takes the room of the one it replaces, whose colliders, spots
    /// and lights stay; its doors and drawers go.
    #[serde(default)]
    #[schemars(extend("additionalProperties" = {"$ref":"#/$defs/ContentRef","x-og-ref-kinds":["model"]}))]
    pub models: BTreeMap<String, ContentRef>,
    /// A street's or a village's: where it runs and what stands along it. Its
    /// buildings' own sizes, storeys and rooms are said here.
    pub plan: Option<Plan>,
    /// A desert's: how large, rough and wet its land is, and the time of year.
    pub land: Option<Land>,
}

/// The land of a desert; what is left out is filled in.
#[derive(Default, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Land {
    /// Metres from edge to edge; omitted, 1024.
    #[schemars(range(min = 512, max = 2048), extend("x-og-unit" = "m"))]
    pub size: Option<f64>,
    /// How high its dunes and mountains stand and how many there are, 0 a plain,
    /// 1 as rough as such land gets; omitted, 0.5.
    #[schemars(range(min = 0, max = 1))]
    pub relief: Option<f64>,
    /// How much rain it gets for such land: more grows, and less sand lies open;
    /// omitted, 0.1. How much grows at all is the place's `density`.
    #[schemars(range(min = 0, max = 1))]
    pub wetness: Option<f64>,
    /// Omitted, `summer`.
    pub season: Option<Season>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

/// The ground of a street, a village, a dungeon or a castle; what is left out is filled in.
#[derive(Default, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// A street's line, roadway and pavements, as a district's; omitted, 60 m along
    /// x, 6.5 m wide between pavements of 2.4 m.
    pub street: Option<Street>,
    /// A village's lanes, the first the one that goes through it, all as wide
    /// as the widest (3.4 m); omitted, one through it, one round its green and
    /// two off them.
    #[schemars(length(min = 1, max = 16))]
    pub lanes: Option<Vec<Street>>,
    /// A village's green: its middle and its radius, by its first lane;
    /// omitted, 10 m by that lane's middle.
    #[schemars(extend("x-og-unit" = "m"))]
    pub green: Option<[f64; 3]>,
    /// How many buildings a village has, omitted 12; or chambers a dungeon,
    /// 3 to 24, omitted 9.
    #[schemars(range(min = 1, max = 64))]
    pub count: Option<u32>,
    /// How many towers a castle's ring has, the gatehouse aside; omitted, 6.
    #[schemars(range(min = 4, max = 10))]
    pub towers: Option<u32>,
    /// Metres across a castle's ring, along its front and from front to back;
    /// omitted, 62 by 56, and 10 more each way for every tower over six.
    #[schemars(extend("items" = {"type":"number", "minimum":40, "maximum":160}, "x-og-unit" = "m"))]
    pub ward: Option<[f64; 2]>,
    /// The terrain a village or a castle lies on, as a district's; omitted, its
    /// own ground. A village's lanes and green are then in that terrain's metres.
    /// It levels the ground under each building alone; its `section` paints
    /// the lanes, so give its parts that terrain's layers. A castle levels the
    /// ground to 14 m past its walls, back to the land over `bank` (omitted, 12 m),
    /// and takes none of the rest.
    pub terrain: Option<Terrain>,
    /// Where on its `terrain` the middle of a castle's ward is, x and z, its gate
    /// to +z; omitted, the terrain's middle.
    #[schemars(extend("x-og-unit" = "m"))]
    pub at: Option<[f64; 2]>,
    /// How far a street's pavement stands over the roadway; omitted, 0.12.
    #[schemars(range(min = 0, max = 0.25), extend("x-og-unit" = "m"))]
    pub kerb: Option<f64>,
    /// How wide and deep a street's lots are, least and greatest.
    pub lots: Option<Lots>,
    /// Metres at least from a lot's front, sides and back to its building;
    /// omitted, 2, 1.2 and 4, and in a village 3.5, 2 and 7.
    #[schemars(inner(range(min = 0, max = 20)), extend("x-og-unit" = "m"))]
    pub setback: Option<[f64; 3]>,
    /// What stands there, each at least once, the other places shared out by
    /// `share`; omitted, a tavern, a shop and houses. The cook refuses one no
    /// place holds, and warns of a lot left empty.
    #[schemars(length(min = 1, max = 32))]
    pub buildings: Option<Vec<Building>>,
    /// Metres from a building within which what stands in its rooms is there;
    /// omitted, 14.
    #[schemars(range(min = 1), extend("x-og-unit" = "m"))]
    pub interiors: Option<f64>,
}

/// One kind of building of a street or a village: a place's own fields, and its share.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Building {
    /// Any but `street`, `village`, `dungeon`, `castle` and `desert`.
    pub r#use: Use,
    /// Its share of the places each kind has not taken once; omitted, 1. 0: it
    /// stands once.
    #[schemars(range(min = 0))]
    pub share: Option<f64>,
    /// Omitted, what its use needs, or a little more where its lot has it.
    #[schemars(extend("items" = {"type":"number", "minimum":5, "maximum":40}, "x-og-unit" = "m"))]
    pub size: Option<[f64; 2]>,
    /// Omitted, what its use has, and a village's houses one or two.
    #[schemars(range(min = 1, max = 4))]
    pub storeys: Option<u32>,
    #[schemars(length(min = 1, max = 8))]
    pub rooms: Option<Vec<Room>>,
    /// Omitted, the place's `make`, else what its use has.
    pub make: Option<Make>,
    /// Omitted, the place's.
    #[schemars(range(min = 0, max = 1))]
    pub density: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Use {
    Tavern,
    House,
    Shop,
    Street,
    Village,
    Dungeon,
    Castle,
    Desert,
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
    /// A great hall: long tables and a fire.
    Hall,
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
