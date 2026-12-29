//! The spots and areas of a place where someone lives, works, eats, first stands or comes from: rows of a table, not entities, so all of a town's are known while its cells are unloaded. Load a table of them with `og.table.load(world, id, og.Spot)`; a row's id names the spot, and its TableRow handle names the same one after a reload and in a save. Who holds a spot is the game's to keep.
#![og::module(places, core(Spot))]

/// One spot or area, a row of a table: where someone stands or sits, for what, and the building and door it belongs to. Write such a table with file.table and `record: "og.Spot"`.
#[og::aliases(
    "spawn point, player start, home, bed, workplace, seat, point of interest, spawn area, zone, region, objective, NPC schedule location, waypoint, shelter"
)]
#[og::component]
pub struct Spot {
    /// What it is for, in the game's own words: `start` where the player first stands, `respawn`, `spawn` where enemies come from, `home`, `work`, `eat`, `meet`.
    pub kind: str<32>,
    /// Who it is for, such as `smith`; empty: anyone.
    pub role: str<32>,
    /// What one does there, such as `sit`; empty: stands.
    pub r#use: str<32>,
    /// Where one stands or sits, on the floor: an area's middle. In the frame of the scene it belongs to; og.WorldOrigin's shift does not move it.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub position: Vector3,
    /// Radians about +y turning +z to the way one faces.
    pub yaw: f32,
    /// An area's width, height and depth before `yaw` turns it, a box standing on `position`; 0 0 0: a spot.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub size: Vector3,
    /// How many use it at once: a building's `home` spots add up to how many live there.
    #[og::default(1)]
    #[og::min(1)]
    pub capacity: u32,
    /// The entity name of its building; empty: outdoors.
    pub building: str<96>,
    /// The entity name of the og.Door its building is entered by; empty: none.
    pub door: str<96>,
    /// That door's link on the navmesh (og.nav.setLinkOpen), which stays while the door's entity is unloaded; 0: none.
    pub link: u32,
    /// The street it is on or its building fronts; empty: none.
    pub street: str<48>,
    /// Whether it is out of the rain: indoors, under an awning or a porch.
    pub sheltered: bool,
}
