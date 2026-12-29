//! Fog of war: which ground each team sees now and has seen before. An og.SightMap lays a grid over the og.Volume on its entity; every og.Sight is a team's eyes, and og.SightBlocker regions stop them. The map is world state, cast again as each tick starts: saved, restored and hashed with the world, the same on every host. The game asks it about a point (og.sight.visible, og.sight.explored), and the renderer draws the same cells over the frame.
#![og::module(sight, split(nav), core(SightMap, Sight, SightBlocker, visible, reveal))]

/// The plane an og.SightMap lies in.
pub enum SightPlane {
    /// The ground of a 3D world: x and z. The fog is drawn on each pixel's surface, whatever its height.
    ground,
    /// A 2D world's plane: x and y.
    flat,
}

/// A SightPlane field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SightPlane)]
pub struct SightPlane;

/// Fog of war over a rectangle of the ground: the og.Volume on its entity gives its extent (its box's x and z, or x and y on the flat plane; none: no map), cut into cells. Each tick every og.Sight sees the cells within its radius that no og.SightBlocker hides, and what a team has seen stays explored. The first og.SightMap in entity order is the world's; changing its cell or extent's size starts it again unexplored. Drawn for `team` over the lit frame: seen ground as it is, explored ground dimmed, the rest covered; nothing outside the map is covered.
#[og::aliases(
    "fog of war, FOW, unexplored map, shroud, line of sight map, vision map, reveal the map, RTS fog, roguelike field of view, FOV, minimap fog, dark unexplored area"
)]
#[og::component]
pub struct SightMap {
    /// A cell's side. A map has at most 512 cells a side: a larger extent takes a larger cell.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub cell: f32,
    /// The plane it lies in.
    pub plane: SightPlane,
    /// The team whose sight is drawn (the player's).
    #[og::max(31)]
    pub team: u32,
    /// What covers ground the team has never seen (linear), the same by day and at night: auto exposure does not scale it.
    #[og::default(0, 0, 0)]
    pub color: Color,
    /// How much of the scene shows on ground the team has seen before and does not see now: 0 covered like the unseen, 1 as if seen.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub explored: f32,
    /// Whether the fog is drawn. False keeps the map (og.sight still answers) and shows the whole frame: a spectator, a debug view.
    #[og::default(true)]
    pub drawn: bool,
}

/// A team's eyes on the og.SightMap: from its entity's world position it sees every cell within `radius` that no og.SightBlocker hides (symmetric: between two open cells, one sees the other exactly when the other sees it). A blocker's near face is seen. Height is not looked at.
#[og::aliases(
    "vision radius, sight range, unit vision, reveals fog, scout, line of sight source, field of view source"
)]
#[og::component]
pub struct Sight {
    /// The team that sees through it (as og.AiAgent.team, og.Perceivable.team).
    #[og::max(31)]
    pub team: u32,
    /// How far it sees; 0 sees nothing.
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
}

/// Stops sight on the og.SightMap: the cells whose centre lies inside the og.Volume on its entity (a box or a sphere, at its entity's pose, cut at its own height) hide what is behind them. Without an og.Volume it blocks nothing. A wall thinner than a cell may fall between cell centres: make it at least a cell thick.
#[og::aliases(
    "blocks vision, wall blocks line of sight, opaque to sight, vision blocker, sight occluder"
)]
#[og::component]
pub struct SightBlocker {
    /// Whether it blocks (a door: false while open).
    #[og::default(true)]
    pub enabled: bool,
}

/// Whether a team sees a point this tick: the point's cell of the og.SightMap is within one of the team's og.Sight and not hidden. Use it to hide what stands in the fog (an enemy unit is drawn while `visible` holds for the player's team) and for what an AI may know.
#[og::aliases(
    "is visible to team, can see position, in fog of war, is in line of sight, unit visible, is revealed"
)]
#[og::returns(
    "False outside the map, and in a world without an og.SightMap. Refused for a point that is not finite."
)]
pub fn visible(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
    /// The point, in world space (its x and z on the ground plane, x and y on the flat plane).
    point: Vector3,
) -> Result<bool> {
}

/// Whether a team has ever seen a point (or had it revealed): its cell of the og.SightMap is explored.
#[og::aliases("has seen, was explored, discovered area, map revealed at")]
#[og::returns(
    "False outside the map, and in a world without an og.SightMap. Refused for a point that is not finite."
)]
pub fn explored(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
    /// The point, in world space.
    point: Vector3,
) -> Result<bool> {
}

/// Mark the ground within a radius of a point as explored by a team without anyone seeing it: a map bought, a scout's report, the start area. Lasts until og.sight.forget.
#[og::aliases("reveal map, uncover fog, explore area, show map, remove fog of war")]
#[og::returns(
    "Refused for a world without an og.SightMap, a team over 31, or a point or radius that is not finite."
)]
pub fn reveal(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
    /// The centre, in world space.
    point: Vector3,
    /// How far around it, in metres.
    radius: f32,
) -> Result<Void> {
}

/// Forget what a team explored: its map is unexplored again but for what it sees this tick (a new round, a memory wipe).
#[og::aliases("reset fog of war, clear explored, hide map again, unexplore")]
#[og::returns("Refused for a world without an og.SightMap or a team over 31.")]
pub fn forget(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
) -> Result<Void> {
}
