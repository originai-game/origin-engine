//! Navigation: grids (A* and jump point search, eight-way moves that never cut a blocked corner, line-of-sight smoothing), flow fields for crowds, and navmeshes (cooked, or built at runtime) with funnel paths and box obstacles that rebuild only the tiles they touch.
//! Agents are entities with an og.NavAgent (and an og.Transform): the og.nav system, after the game's systems and before physics, plans and follows their paths with og.Steering; an og.Velocity gets its velocity written, else the Transform moves. All of it is deterministic and in snapshots. Agents move on x and y in 2D, x and z in 3D.
#![og::module(
    nav,
    split(nav),
    core(NavAgent, Steering, grid, load, findPath, flowField, carve, nearest)
)]

/// A grid, a navmesh or a flow field agents plan on.
#[og::handle]
pub struct Navigation;

/// A Navigation handle field.
#[og::column(array = Uint32Array, stride = 2, value = Navigation)]
pub struct Navigation;

/// NavAgent.status: not seeking.
pub const NAV_IDLE: u32 = 0;

/// NavAgent.status: following a path or a flow field.
pub const NAV_MOVING: u32 = 1;

/// NavAgent.status: within stopDistance of the target.
pub const NAV_ARRIVED: u32 = 2;

/// NavAgent.status: no path reaches the target, or the agent is off its grid or navmesh.
pub const NAV_UNREACHABLE: u32 = 3;

/// NavAgent.status: the target is cut off; moving to the reachable point nearest it.
pub const NAV_PARTIAL: u32 = 4;

/// NavAgent.status: crossing an off-mesh link (a jump, a ladder, a door, a teleport).
pub const NAV_ON_LINK: u32 = 5;

/// NavAgent.status: before a shut door on its path, waiting for it to open (NavFilter.opensDoors); activeLink is the door's.
pub const NAV_AT_DOOR: u32 = 6;

/// The grid search a path query runs.
pub enum NavAlgorithm {
    /// Jump point search: the same optimal paths as A* with fewer nodes; on a grid with weighted cells it runs A*.
    jps,
    /// A* over every cell.
    astar,
}

/// An entity that moves itself towards `target` while `seeking`, by a path over `nav` (a grid, navmesh or flow field; 0 goes straight). og.nav re-plans when the target moved more than repathDistance, every repathTicks, or when the grid or navmesh changed, at most 32 plans a tick across agents.
#[og::aliases(
    "NavMeshAgent, NavigationAgent, pathfinding agent, move to target, AI movement, obstacle avoidance"
)]
#[og::component]
pub struct NavAgent {
    /// The grid, navmesh or flow field it plans on (og.nav.grid, og.nav.load, og.nav.flowField); 0 moves straight at the target.
    pub nav: Navigation,
    /// Where it goes while seeking.
    #[og::worldspace(world)]
    pub target: Vector3,
    /// Moves towards the target while true.
    pub seeking: bool,
    /// Top speed.
    #[og::default(3.5)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How fast it changes velocity.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub acceleration: f32,
    /// Its radius: grid paths keep this clear of walls; separation uses it.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// It has arrived within this distance of the target.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    #[og::tunable]
    pub stopDistance: f32,
    /// It slows down inside this distance of the target.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub slowRadius: f32,
    /// Comes to rest this far short of the target, a chaser's reach or a ranged attacker's distance (0 goes all the way); stopDistance and slowRadius then measure from there. A behaviour's movement actions write it: chase its reach, the others 0.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub standoff: f32,
    /// Re-plans this often while seeking (0: only when the target moves).
    #[og::default(30)]
    #[og::min(0)]
    #[og::max(3600)]
    #[og::unit(ticks)]
    pub repathTicks: u32,
    /// Re-plans when the target moved farther than this from the last plan.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    pub repathDistance: f32,
    /// Pulls grid paths straight where nothing is in the way.
    #[og::default(true)]
    pub smooth: bool,
    /// Turns the entity to face where it moves (3D: about +Y, its +Z forward; 2D: about +Z, its +X forward).
    pub faceMovement: bool,
    /// With faceMovement, brake for sharp turns and turn in place before running towards a target behind the agent. Crowd avoidance can still move it sideways.
    pub turnBeforeMoving: bool,
    /// How fast it turns when facing its movement.
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(radps)]
    pub turnSpeed: f32,
    /// Moves the entity (its og.Velocity, or its og.Transform) while true; false keeps planning but leaves the motion to the game (a lunge, a cutscene) and drops pushVelocity.
    #[og::default(true)]
    pub drive: bool,
    /// A velocity it is carried with besides its own (a knock-back, a blast): og.nav moves it by this too, along the navmesh, braking it to zero by `acceleration`. `speed` does not cap it. og.combat sets it at a hit (og.Hurt.applyKnockback).
    #[og::unit(mps)]
    pub pushVelocity: Vector3,
    /// The first tick it steers again: until then it plans but seeks nothing, braking to rest (a stagger, a stun). og.combat keeps it at og.Hurt.staggeredUntil while its entity is staggered.
    #[og::min(0)]
    pub heldUntil: u32,
    /// NAV_IDLE, NAV_MOVING, NAV_ARRIVED, NAV_UNREACHABLE or NAV_PARTIAL (written by og.nav).
    #[og::readonly]
    pub status: u32,
    /// Its own velocity, without pushVelocity (written by og.nav).
    #[og::unit(mps)]
    #[og::readonly]
    pub velocity: Vector3,
    /// The path corner it heads for (written by og.nav).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub waypoint: Vector3,
    /// The path length left (written by og.nav).
    #[og::unit(m)]
    #[og::readonly]
    pub remaining: f32,
    /// Paths planned so far (written by og.nav).
    #[og::readonly]
    pub plans: u32,
    /// Id of the off-mesh link being crossed when status is NAV_ON_LINK, or of the shut door waited at when it is NAV_AT_DOOR (written by og.nav).
    #[og::readonly]
    pub activeLink: u32,
    /// Kind of the active off-mesh link: 0 jump, 1 ladder, 2 door, 3 teleport (written by og.nav).
    #[og::readonly]
    pub activeLinkKind: u32,
    /// Normalized crossing progress in 0..1 while status is NAV_ON_LINK (written by og.nav).
    #[og::min(0)]
    #[og::max(1)]
    #[og::readonly]
    pub linkProgress: f32,
}

/// Steering behaviours an og.NavAgent adds to its path following, each by weight (0 is off): flee, wander, pursue, evade, separation from other agents and avoidance of colliders ahead (three physics rays).
#[og::component]
pub struct Steering {
    /// Weight of following the path to the target (seek, then arrive at the end).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub seek: f32,
    /// Weight of fleeing fleeFrom.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub flee: f32,
    /// What it flees.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub fleeFrom: Vector3,
    /// It flees (and evades) only inside this distance (0: always).
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub fleeRadius: f32,
    /// Weight of wandering.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub wander: f32,
    /// The wander circle's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub wanderRadius: f32,
    /// How far ahead the wander circle is.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub wanderDistance: f32,
    /// How fast the wander point moves round the circle.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(radps)]
    #[og::tunable]
    pub wanderJitter: f32,
    /// An entity to pursue (seek where it will be, from its NavAgent or og.Velocity); 0: none.
    pub pursue: Entity,
    /// Weight of pursuing.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub pursueWeight: f32,
    /// An entity to evade (flee where it will be); 0: none.
    pub evade: Entity,
    /// Weight of evading.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub evadeWeight: f32,
    /// Weight of keeping apart from other agents.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub separation: f32,
    /// Other agents closer than this push it away.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub separationRadius: f32,
    /// Weight of avoiding colliders ahead.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub avoidance: f32,
    /// How far ahead the avoidance rays reach.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(m)]
    #[og::tunable]
    pub avoidDistance: f32,
    /// Collision layers the avoidance rays hit (0: every layer).
    pub avoidMask: u32,
    /// The wander angle (written by og.nav).
    #[og::unit(rad)]
    #[og::readonly]
    pub wanderAngle: f32,
}

/// Which navmesh areas an agent crosses and what a metre in each costs: beside an og.NavAgent, its plans weigh every polygon's length by its area's cost and never enter an excluded area. Areas are marked at cook time (`area` in a navmesh asset) or at run time (og.nav.setArea); 0 is ground. Without one every area costs 1.
#[og::aliases(
    "open doors, walk through closed doors, area cost, terrain cost, Unity NavMesh area mask, NavMeshQueryFilter, Recast dtQueryFilter, Godot navigation layers"
)]
#[og::component]
pub struct NavFilter {
    /// Per area id, the cost of a metre in it (past the list's length 1, and at least 0.01): `{ areaCosts: [1, 1, 1, 8] }` makes area 3 (water) eight times dearer, so a path wades only when going round is longer than that.
    pub areaCosts: List<f32, 64>,
    /// Area ids the agent never enters (0 to 63): `{ excluded: [4] }` keeps it out of area 4 (lava).
    pub excluded: List<u32, 64>,
    /// It opens doors: its path goes through shut ones (links of kind `door`) as through open ones, and before a shut one it waits at NAV_AT_DOOR until the link opens (og.nav.setLinkOpen, og.Door), which is the game's to do. A door it cannot open (a lever's, a locked one): give the link an `area` of its own (og.nav.setLink) and list that in `excluded`, and its path goes another way. False: a shut door is a wall.
    pub opensDoors: bool,
}

/// Reciprocal crowd avoidance (ORCA) for an agent: beside an og.NavAgent, each tick its velocity is the one nearest what its path and steering want that keeps it clear of its nearest agents for `horizon` seconds and of the navmesh's walls for `obstacleHorizon`, each pair sharing the avoidance. Every agent solves from the same start-of-tick state in a fixed order, so crowds replay identically on every host; perfectly symmetric meetings are kept from locking by the engine. Without one an agent has only og.Steering's separation.
#[og::component]
pub struct Crowd {
    /// How many nearest agents it avoids (at most 32).
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(32)]
    #[og::tunable]
    pub neighbours: u32,
    /// Seconds ahead it keeps clear of other agents: longer turns aside earlier and more gently.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub horizon: f32,
    /// Seconds ahead it keeps clear of walls (a navmesh's edges).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub obstacleHorizon: f32,
    /// Its share of each avoidance with another crowd agent (0.5: half each); an agent without og.Crowd is avoided wholly by it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
}

/// How an agent crosses an off-mesh link.
pub enum NavLinkKind {
    /// Through the air on an arc, in its length over the agent's speed (at least 0.3 s).
    jump,
    /// Climbing, at half the agent's speed.
    ladder,
    /// Walking through at the agent's speed, while the link is open (og.nav.setLinkOpen).
    door,
    /// At once: on the far side the tick after it is reached.
    teleport,
}

/// An off-mesh link: a way between two points of a navmesh its surface does not join (a gap to jump, a ladder, a door, a teleporter). Each end snaps to the polygon under it within 1 m.
#[og::desc]
pub struct NavLinkDesc {
    /// Where the agent leaves the surface.
    #[og::unit(m)]
    pub start: Vector3,
    /// Where it lands.
    #[og::unit(m)]
    pub end: Vector3,
    /// How it crosses.
    pub kind: NavLinkKind,
    /// Crossed both ways; false: from start to end only.
    #[og::default(true)]
    pub bidirectional: bool,
    /// What crossing costs a path, in metres of walking; 0 is the link's length. A dear link loses to a shorter walk round.
    #[og::min(0)]
    #[og::unit(m)]
    pub cost: f32,
    /// A closed link is never planned across (a shut door); agents re-plan when it opens or closes.
    #[og::default(true)]
    pub open: bool,
    /// Seconds a crossing takes; 0 is the kind's own.
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The game moves the agent across (an animation, a cutscene): og.nav holds it at the start until og.nav.finishLink, then lands it at the end.
    pub game: bool,
    /// Navmesh area id (0 to 63) checked against og.NavFilter (excluded and areaCosts); 0 is ground.
    #[og::max(63)]
    pub area: u32,
}

/// An agent reached an off-mesh link and started across it (systems read it the tick after): play the jump or the climb here. With `game`, move it and call og.nav.finishLink when it is over.
#[og::event]
pub struct NavLinkReached {
    /// The agent.
    pub agent: Entity,
    /// The navmesh.
    pub mesh: Navigation,
    /// The link's id.
    pub link: u32,
    /// Its NavLinkKind, by index: 0 jump, 1 ladder, 2 door, 3 teleport.
    pub kind: u32,
    /// Where the agent leaves the surface.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub start: Vector3,
    /// Where it lands.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub end: Vector3,
    /// The game moves it across.
    pub game: bool,
    /// True when crossing from the link's end to its start.
    pub reverse: bool,
    /// Expected crossing duration in seconds.
    #[og::unit(s)]
    pub duration: f32,
}

/// An agent finished crossing an off-mesh link and landed on the far side.
#[og::event]
pub struct NavLinkCompleted {
    /// The agent.
    pub agent: Entity,
    /// The navmesh.
    pub mesh: Navigation,
    /// The link's id.
    pub link: u32,
    /// Its NavLinkKind, by index: 0 jump, 1 ladder, 2 door, 3 teleport.
    pub kind: u32,
    /// Where the agent left the surface.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub start: Vector3,
    /// Where it landed.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub end: Vector3,
    /// True when crossed from the link's end to its start.
    pub reverse: bool,
}

/// An off-mesh link crossing was cancelled (og.nav.cancelLink) or interrupted (seeking/drive cleared or link closed) before landing.
#[og::event]
pub struct NavLinkAborted {
    /// The agent.
    pub agent: Entity,
    /// The navmesh.
    pub mesh: Navigation,
    /// The link's id.
    pub link: u32,
    /// Its NavLinkKind, by index: 0 jump, 1 ladder, 2 door, 3 teleport.
    pub kind: u32,
    /// Where the crossing started.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub start: Vector3,
    /// Where it would have landed.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub end: Vector3,
    /// True when crossing from the link's end to its start.
    pub reverse: bool,
}

/// What a NavShape is.
pub enum NavShapeKind {
    /// An axis-aligned box from `min` to `max`.
    r#box,
    /// A box of size `size` round `center`, turned `yaw` radians about +y.
    orientedBox,
    /// An upright cylinder of `radius` and `height` standing on `center`.
    cylinder,
    /// A convex prism: `points` (x and z, either winding) from `min.y` to `max.y`.
    convex,
}

/// A volume over a navmesh's floor: an obstacle (og.nav.carve) or an area (og.nav.setArea).
#[og::desc]
pub struct NavShape {
    /// Which shape.
    pub kind: NavShapeKind,
    /// box: its lowest corner; convex: its bottom (min.y).
    #[og::unit(m)]
    pub min: Vector3,
    /// box: its highest corner; convex: its top (max.y).
    #[og::unit(m)]
    pub max: Vector3,
    /// orientedBox: its centre; cylinder: the middle of its base.
    #[og::unit(m)]
    pub center: Vector3,
    /// orientedBox: its full size before the turn.
    #[og::unit(m)]
    pub size: Vector3,
    /// orientedBox: its turn about +y.
    #[og::unit(rad)]
    pub yaw: f32,
    /// cylinder: its radius.
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// cylinder: its height.
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// convex: its outline's corners (their y is ignored).
    pub points: List<Vector3>,
}

/// A run-time area: the spans under `shape` (their floors from the agent's climb below its bottom to its top) take area `area`, over the baked areas and over run-time areas of lower ids.
#[og::desc]
pub struct NavAreaDesc {
    /// Where.
    pub shape: NavShape,
    /// The area id, 0 to 63 (0 is ground).
    #[og::max(63)]
    pub area: u32,
}

/// A grid of square cells over the plane: cell (0, 0)'s lower corner at `origin`, rows running up (row 0 at the bottom). A grid made by og.nav.gridFromTilemap counts its rows as its map does instead.
#[og::desc]
pub struct NavGridDesc {
    /// Cells across.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Cells up.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A cell's side.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// Where cell (0, 0)'s lower corner is (x, y in 2D; x, z in 3D).
    #[og::unit(m)]
    pub origin: Vector2,
    /// Row-major cell costs from row 0 (0 blocked, 1 normal, up to 255 to avoid) as a Uint8Array (zero-JSON binary transfer) or number array; omitted or empty: every cell 1.
    pub costs: Option<OneOf<Uint8Array, List<u32>>>,
}

/// A grid over a placed og.Tilemap: one cell per map cell, blocked where a collision layer has a solid tile.
#[og::desc]
pub struct TilemapGridDesc {
    /// The entity with the og.Tilemap.
    pub entity: Entity,
    /// The layers whose solid tiles block; empty: every collision layer.
    pub layers: List<String>,
    /// Also block this many cells around each blocked one (wide agents).
    #[og::max(8)]
    pub inflate: u32,
}

/// Navigation over ground of voxels (og.nav.fromVoxels): the ground and the agent it is for. In 2D only the entity counts.
#[og::desc]
pub struct NavVoxelsDesc {
    /// The entity whose og.Collider is of the shape voxels, where it stands now.
    pub entity: Entity,
    /// The width of the columns the ground is measured in: a walkable gap keeps at least one between its walls, each pushed in by the agent's radius rounded up to whole columns.
    #[og::default(0.2)]
    #[og::min(0.02)]
    #[og::max(4)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// The height floors are measured in: those closer than this are one.
    #[og::default(0.1)]
    #[og::min(0.02)]
    #[og::max(4)]
    #[og::unit(m)]
    pub cellHeight: f32,
    /// Walls are kept this far away.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub agentRadius: f32,
    /// The agent's height: less headroom is not walked under.
    #[og::default(1.8)]
    #[og::min(0.1)]
    #[og::max(20)]
    #[og::unit(m)]
    pub agentHeight: f32,
    /// The highest step the agent climbs: the voxels' edge or more to walk up steps of one voxel.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub agentClimb: f32,
    /// Columns per tile side: a dug voxel bakes the tiles round it again, so smaller tiles make an edit cheaper and a long path dearer.
    #[og::default(32)]
    #[og::min(8)]
    #[og::max(256)]
    pub tileSize: u32,
}

/// A box on a 2D plane (x, y in 2D; x, z in 3D): its centre and half its size.
pub struct NavRect {
    /// Its centre.
    #[og::unit(m)]
    pub center: Vector2,
    /// Half its width (x) and height (y).
    #[og::unit(m)]
    pub halfSize: Vector2,
}

/// og.nav.gridFromBoxes's grid: a rectangle of cells walled along its edge, with boxes blocked out of it.
#[og::desc]
pub struct BoxGridDesc {
    /// Cells across.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Cells up.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A cell's side.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// Where cell (0, 0)'s lower corner is (x, y in 2D; x, z in 3D).
    #[og::unit(m)]
    pub origin: Vector2,
    /// How many cells along each edge are blocked (the walls); 0 blocks none.
    pub border: u32,
    /// The boxes whose cells are blocked: a cell whose centre is within a box grown by `pad` on every side.
    pub boxes: List<NavRect>,
    /// How far each box grows (an agent's radius, so paths keep clear of corners).
    #[og::min(0)]
    #[og::unit(m)]
    pub pad: f32,
}

/// A grid over a walled rectangle with boxes in it (an arena's pillars, a garden's walls): og.nav.grid with each cell costing 1 except those blocked by `border` and `boxes`. Free it with og.nav.destroy.
#[og::aliases("arena grid, obstacle grid, blocked boxes, walls grid")]
#[og::host(false)]
#[og::returns("Refused as og.nav.grid refuses.")]
pub fn gridFromBoxes(
    /// The world.
    world: World,
    /// Its size, cell size, origin, walls and boxes.
    desc: BoxGridDesc,
) -> Result<Navigation> {
}

/// Assign one distinct formation slot to each squad member, minimizing total straight-line distance in the xz plane. Returns zero-based slot indices in member order. Reserve a leader by leaving it and its slot out. Run on orders, not every tick; NavAgent and Crowd handle obstacles and avoidance on the way.
#[og::aliases("squad formation, RTS rally, group movement, assign destinations")]
#[og::host(false)]
#[og::returns("Refused for unequal counts or non-finite ground positions.")]
pub fn formationSlots(
    /// Current world positions in stable member order.
    members: List<Vector3>,
    /// World destinations in stable slot order.
    slots: List<Vector3>,
) -> Result<List<u32>> {
}

/// og.nav.slideBox's bounds and obstacles.
#[og::desc]
pub struct SlideBoxDesc {
    /// Half the moving box's side.
    #[og::min(0)]
    #[og::unit(m)]
    pub half: f32,
    /// The lowest its centre goes.
    #[og::unit(m)]
    pub min: Vector2,
    /// The highest its centre goes.
    #[og::unit(m)]
    pub max: Vector2,
    /// The boxes it cannot enter.
    pub boxes: List<NavRect>,
    /// The longest step it takes at once, so a fast move cannot pass through a thin box; 0 moves in one step.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxStep: f32,
}

/// Move a square box from `from` towards `to` on a plane without entering `boxes` or leaving the bounds: in steps of at most maxStep, each along x then along y, each axis clamped to the bounds and pushed back out of every box it would enter, to the side it came from (in list order). For kinematic movers without colliders; a hero with an og.Collider uses og.CharacterController.
#[og::aliases(
    "2D collision, slide along walls, axis separated move, AABB push out, move and slide 2D"
)]
#[og::host(false)]
pub fn slideBox(
    /// Where its centre is.
    from: Vector2,
    /// Where it would go.
    to: Vector2,
    /// Its size, bounds, obstacles and step.
    desc: SlideBoxDesc,
) -> Vector2 {
}

/// A grid cell, counted as the grid counts: a grid from og.nav.grid has row 0 at the bottom, rows running up from its origin; a grid from og.nav.gridFromTilemap has row 0 at the top, as og.tilemap's TileCell, so one cell means one tile in both modules.
pub struct NavCell {
    /// The column (0 is the left).
    pub x: u32,
    /// The row: 0 is the bottom on a grid from og.nav.grid, the top on a grid from og.nav.gridFromTilemap.
    pub y: u32,
    /// Whether the point was on the grid.
    pub inside: bool,
}

/// A path query.
#[og::desc]
pub struct PathDesc {
    /// The grid or navmesh.
    pub nav: Navigation,
    /// The start.
    #[og::unit(m)]
    pub from: Vector3,
    /// The end.
    #[og::unit(m)]
    pub to: Vector3,
    /// The grid search.
    pub algorithm: NavAlgorithm,
    /// Pull a grid path straight where nothing is in the way.
    #[og::default(true)]
    pub smooth: bool,
    /// Keep this clear of grid walls when smoothing.
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub radius: f32,
    /// On a navmesh: per area id, the cost of a metre in it, as og.NavFilter's.
    pub areaCosts: List<f32>,
    /// On a navmesh: area ids the path never enters.
    pub excluded: List<u32>,
    /// On a navmesh: through shut doors too, as an agent with og.NavFilter's `opensDoors` goes.
    pub opensDoors: bool,
}

/// A path.
pub struct NavPath {
    /// Its corners, start and end included.
    pub points: List<Vector3>,
    /// Its length.
    #[og::unit(m)]
    pub length: f32,
    /// Whether it reaches the end (false: it stops at the reachable point nearest it).
    pub complete: bool,
    /// Cells or polygons the search took off its open list.
    pub expanded: u32,
    /// What ran: jps, astar or navmesh.
    pub algorithm: String,
    /// Where it crosses off-mesh links: each an index into points, the link's start (the next point is where it lands).
    pub links: List<u32>,
}

/// A flow field over a grid.
#[og::desc]
pub struct FlowDesc {
    /// The grid.
    pub grid: Navigation,
    /// Where agents go: each point's cell is a target.
    pub targets: List<Vector3>,
}

/// An axis-aligned box.
#[og::desc]
pub struct NavBox {
    /// Its lowest corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// Its highest corner.
    #[og::unit(m)]
    pub max: Vector3,
}

/// A navmesh built at runtime over a flat floor (a procedural level): the floor box, the boxes it carves out, and the agent it is for.
#[og::desc]
pub struct NavMeshDesc {
    /// The floor's lowest corner (its y is the floor's height).
    #[og::unit(m)]
    pub min: Vector3,
    /// The floor's highest corner.
    #[og::default(16, 1, 16)]
    #[og::unit(m)]
    pub max: Vector3,
    /// Boxes standing on the floor (walls, crates).
    pub blocked: List<NavBox>,
    /// Solid 3D og.Collider entities to sample once at build time. Each piece overlapping the agent's height blocks its own world bounds; high branches leave the floor open. In a system declare reads of og.Collider and og.Transform. For changing obstacles use og.nav.carveColliders instead.
    pub colliders: List<Entity>,
    /// The voxel width.
    #[og::default(0.25)]
    #[og::min(0.02)]
    #[og::max(4)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// Walls are kept this far away.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub agentRadius: f32,
    /// The agent's height.
    #[og::default(1.8)]
    #[og::min(0.1)]
    #[og::max(20)]
    #[og::unit(m)]
    pub agentHeight: f32,
    /// Cells per tile side: an obstacle rebuilds the tiles it touches.
    #[og::default(32)]
    #[og::min(8)]
    #[og::max(256)]
    pub tileSize: u32,
}

/// A navmesh's shape.
pub struct NavMeshInfo {
    /// What NavAgent.nav and the queries take.
    pub mesh: Navigation,
    /// Its convex polygons.
    pub polygons: u32,
    /// Its tiles.
    pub tiles: u32,
    /// The lowest corner of the box around its polygons.
    #[og::unit(m)]
    pub min: Vector3,
    /// The highest corner of the box around its polygons (its highest walkable floor's y).
    #[og::unit(m)]
    pub max: Vector3,
    /// Its voxel width.
    #[og::unit(m)]
    pub cellSize: f32,
    /// The agent profile it was baked for (og.nav.load's profile); empty for a navmesh of one unnamed agent and for og.nav.build.
    pub profile: String,
    /// Agent radius baked into this navmesh.
    #[og::unit(m)]
    pub agentRadius: f32,
    /// Agent height baked into this navmesh.
    #[og::unit(m)]
    pub agentHeight: f32,
    /// Maximum step-up climb baked into this navmesh.
    #[og::unit(m)]
    pub agentClimb: f32,
    /// Maximum walkable slope angle in degrees.
    #[og::unit(deg)]
    pub maxSlope: f32,
    /// All profile names present in the cooked navmesh asset (empty for og.nav.build).
    pub profiles: List<String>,
    /// The lowest corner of its grid of tiles: tile (tx, tz) covers `tileSize · cellSize` metres along x and z from `origin + (tx, 0, tz) · tileSize · cellSize` (og.nav.rebuildTile, og.nav.removeTile).
    #[og::unit(m)]
    pub origin: Vector3,
    /// Cells per tile side.
    pub tileSize: u32,
    /// Its tiles along x.
    pub tilesX: u32,
    /// Its tiles along z.
    pub tilesZ: u32,
}

/// A navmesh baked at run time from a level's triangles (a generated dungeon, a terrain made with og.terrain.create, a level the player built): the triangles and the agent it is for.
#[og::desc]
pub struct NavBakeDesc {
    /// The level's vertices in world space, x, y, z each.
    pub positions: Float32Array,
    /// Three indices into the vertices a triangle, counter-clockwise seen from the side that is walked on. Empty: every three vertices are a triangle.
    pub indices: Uint32Array,
    /// The voxel width.
    #[og::default(0.25)]
    #[og::min(0.02)]
    #[og::max(4)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// The voxel height: floors closer than this are one.
    #[og::default(0.1)]
    #[og::min(0.02)]
    #[og::max(4)]
    #[og::unit(m)]
    pub cellHeight: f32,
    /// Walls are kept this far away.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub agentRadius: f32,
    /// The agent's height: less headroom is not walked under.
    #[og::default(1.8)]
    #[og::min(0.1)]
    #[og::max(20)]
    #[og::unit(m)]
    pub agentHeight: f32,
    /// The highest step the agent climbs.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub agentClimb: f32,
    /// The steepest slope walked on.
    #[og::default(45)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub maxSlope: f32,
    /// Cells per tile side: og.nav.rebuildTile bakes one tile again, and an obstacle rebuilds the tiles it touches.
    #[og::default(32)]
    #[og::min(8)]
    #[og::max(256)]
    pub tileSize: u32,
}

/// What an obstacle change rebuilt.
pub struct NavRebuild {
    /// The tiles rebuilt, by index.
    pub tiles: List<u32>,
    /// The navmesh's polygons now.
    pub polygons: u32,
}

/// A grid agents and path queries plan on. Runtime edits (og.nav.setCost) are world state. Free it with og.nav.destroy.
#[og::returns("Refused for costs of the wrong length.")]
pub fn grid(
    /// The world.
    world: World,
    /// Its size, cell size, origin and costs.
    desc: NavGridDesc,
) -> Result<Navigation> {
}

/// A grid over a placed map: its cells, its world position (the map's top-left corner at the entity), blocked where the collision layers have solid tiles. Edits to the map later do not follow; build another.
/// Its cells are the map's: row 0 at the top, so og.nav.cellAt answers what og.tilemap.cellAt does for a point and og.nav.setCost takes a tile's x and y. The choice is the grid's, saved with the world. Free it with og.nav.destroy.
#[og::returns("Refused for an entity without an og.Tilemap or a map not loaded.")]
pub fn gridFromTilemap(
    /// The world.
    world: World,
    /// The map's entity and the blocking layers.
    desc: TilemapGridDesc,
) -> Result<Navigation> {
}

/// Navigation over ground of voxels that follows it: a navmesh in 3D, over every floor with headroom, caves and roofs too; in 2D, seen from above, a grid with a cell a voxel, blocked where it is filled. After og.voxels.set or fill only the tiles round the change are baked again, once, when the mesh is next read; agents on it re-plan, and a path asked for in the same tick is over the ground as dug. Follows a restored snapshot too: a save holds the voxels, not the mesh.
/// In 3D at most 62 floors with headroom lie one above another. Building more is no error: in those columns the lowest 62 are walked and those above are not, until floors are taken away again.
/// The other og.nav edits (obstacles, areas, links, a 2D grid's costs) work on it and stay through digging; a 2D cell filled is blocked and one dug out costs 1. It does not follow the entity if that is moved: destroy it and make another. Free it with og.nav.destroy, before og.voxels.destroy.
#[og::aliases(
    "voxel pathfinding, block world navigation, minecraft mob AI, destructible terrain navmesh, mining, dynamic navmesh"
)]
#[og::returns(
    "Refused for an entity without an og.Collider of voxels, one that is turned or not scaled alike on every axis, a number that is not finite, ground of more than 16 million columns (raise cellSize) or higher than 65000 times cellHeight, in 3D ground that already has more than 62 floors one above another, or inside a system."
)]
pub fn fromVoxels(
    /// The world.
    world: World,
    /// The ground and the agent.
    desc: NavVoxelsDesc,
) -> Result<Navigation> {
}

/// Change a grid cell's cost (0 blocks it): agents on the grid re-plan, flow fields over it rebuild.
#[og::returns("Refused for an unknown grid or a cell outside it.")]
pub fn setCost(
    /// The world.
    world: World,
    /// The grid.
    grid: Navigation,
    /// The column.
    x: u32,
    /// The row, as NavCell.y: 0 is the bottom on a grid from og.nav.grid, the top on a grid from og.nav.gridFromTilemap (a tile's row).
    y: u32,
    /// 0 blocked, 1 normal, up to 255.
    cost: u32,
) -> Result<Void> {
}

/// The grid cell under a world point, counted as the grid counts its rows (NavCell).
pub fn cellAt(
    /// The world.
    world: World,
    /// The grid.
    grid: Navigation,
    /// A world point.
    point: Vector3,
) -> NavCell {
}

/// A path between two points on a grid or a navmesh, now: corners, length and whether it reaches the end.
#[og::aliases(
    "pathfinding, A*, route, shortest path, Unity NavMesh.CalculatePath, Godot get_simple_path"
)]
#[og::returns(
    "Refused for an unknown grid or navmesh, or when no path starts (an end off the grid or mesh)."
)]
pub fn findPath(
    /// The world.
    world: World,
    /// The grid or navmesh and the two points.
    desc: PathDesc,
) -> Result<NavPath> {
}

/// A flow field towards targets over a grid: one Dijkstra pass gives every cell a direction, so any number of agents (NavAgent.nav = the field) steer by a lookup. It rebuilds when the grid changes. Free it with og.nav.destroy.
#[og::aliases("crowd pathfinding, swarm, many units, RTS movement, vector field, flow map")]
#[og::returns("Refused for an unknown grid.")]
pub fn flowField(
    /// The world.
    world: World,
    /// The grid and the targets.
    desc: FlowDesc,
) -> Result<Navigation> {
}

/// Free a grid, navmesh or flow field og.nav made at run time (og.nav.load's copy included): its cells or polygons and its edits. Its handle then names nothing and is never given to another. A session asset like every og.nav entry: restoring a snapshot taken before the free does not bring it back, and an agent whose NavAgent.nav names it then moves straight at its target, as with nav 0. Call it between ticks (GameDesc.start, a command), after despawning or re-pointing the agents on it: a game that makes its grid again on restart frees the old one first.
#[og::aliases("free grid, delete navmesh, unload navigation, restart level navigation")]
#[og::returns(
    "Refused for an unknown or destroyed handle, a navmesh a scene bound (it goes with its bundle: og.load.release), a grid a flow field is over, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroy(
    /// The world.
    world: World,
    /// The grid, navmesh or flow field.
    nav: Navigation,
) -> Result<Void> {
}

/// Move a flow field's targets (rebuilds it).
#[og::returns("Refused for an unknown flow field.")]
pub fn setFlowTargets(
    /// The world.
    world: World,
    /// The flow field.
    field: Navigation,
    /// The new targets.
    targets: List<Vector3>,
) -> Result<Void> {
}

/// Integration cost of the containing cell in grid cost units. Zero at a target, positive on a route, -1 for a blocked or unreachable cell. Unlike flowAt this does not blend neighbours.
#[og::returns("Refused outside the grid or for an invalid flow field.")]
pub fn flowCostAt(
    /// The world.
    world: World,
    /// The flow field.
    field: Navigation,
    /// A world point.
    point: Vector3,
) -> Result<f64> {
}

/// The direction a flow field gives at a point, blended across nearby cells. Use flowCostAt for exact reachability.
pub fn flowAt(
    /// The world.
    world: World,
    /// The flow field.
    field: Navigation,
    /// A world point.
    point: Vector3,
) -> Vector3 {
}

/// A cooked file.navmesh TS declaration: agent profiles, voxel sizes, bounds and explicit geometry from a scene's static colliders and models, imported models, terrains or boxes, baked by og cook. Each call answers a fresh copy as baked, its doors (links of kind `door`) open or shut as they are now on the handles already loaded, the caller's own: free it with og.nav.destroy (og.load.release frees the copies still alive). An edit through one handle of the asset (obstacles, carves, areas, links, rebuilt tiles) reaches every handle of it loaded then, its other profiles' and a scene's too.
#[og::returns(
    "Refused for a path that is not a cooked navmesh, or a profile it does not have (naming the ones it has)."
)]
pub fn load(
    /// The world.
    world: World,
    /// The canonical navmesh content ID, such as `base/levels/arena`.
    path: String,
    /// The agent profile's name: one mesh per body size (a rat under the table, an ogre round it). Omitted: the first profile, or the unnamed profile when present.
    #[og::optional]
    profile: String,
) -> Result<NavMeshInfo> {
}

/// Lists every agent profile baked into a cooked navmesh asset.
#[og::returns("Refused for a path that is not a cooked navmesh.")]
pub fn profiles(
    /// The world.
    world: World,
    /// The canonical navmesh content ID.
    path: String,
) -> Result<List<String>> {
}

/// Loads the baked agent profile from a cooked navmesh that best fits `radius` (the smallest profile with agentRadius >= radius, or the largest available profile): a fresh copy, as og.nav.load's.
#[og::returns("Refused for a path that is not a cooked navmesh.")]
pub fn loadForRadius(
    /// The world.
    world: World,
    /// The canonical navmesh content ID.
    path: String,
    /// Desired agent radius in metres.
    radius: f32,
) -> Result<NavMeshInfo> {
}

/// A navmesh over a flat floor with boxes carved out, built now: for procedural levels (a level with slopes and stairs is baked at cook time with og.nav.load). Free it with og.nav.destroy.
#[og::returns("Refused for an empty floor.")]
pub fn build(
    /// The world.
    world: World,
    /// The floor, the boxes and the agent.
    desc: NavMeshDesc,
) -> Result<NavMeshInfo> {
}

/// Bake a navmesh now from a level's triangles, as og cook bakes one: voxelised tile by tile, with slopes, steps the agent climbs, headroom and walls kept the agent's radius away. The same triangles bake the same navmesh on every host. A session asset: a snapshot does not hold it, so a session that restores a save bakes it again. Baking is work for a loading screen or GameDesc.start, not for every tick: bake the level once and og.nav.rebuildTile what changes. Free it with og.nav.destroy.
#[og::aliases(
    "runtime navmesh, bake navmesh at run time, navmesh from mesh, procedural level navigation, Recast, NavMeshSurface.BuildNavMesh"
)]
#[og::returns(
    "Refused for no triangles, positions or indices that are not whole triangles, an index past the vertices, a position or a number of the bake that is not finite, a level of more than 16 million cells (raise cellSize), or an agentRadius that borders a tile to more than that (lower it or raise cellSize)."
)]
pub fn bakeTriangles(
    /// The world.
    world: World,
    /// The triangles and the agent.
    desc: NavBakeDesc,
) -> Result<NavMeshInfo> {
}

/// Bake one tile of a navmesh again from the level's triangles as they are now (a wall built, a bridge fallen, a terrain edited): the triangles that reach the tile are voxelised, the others ignored, so the whole level's or only those near the tile do. The obstacles, areas and links set on the mesh stay, its other tiles are untouched, and agents on the mesh re-plan. No triangle under the tile leaves it empty. NavMeshInfo's origin, tileSize and cellSize place a tile. A snapshot does not hold the rebuilt tile, so a session that restores a save rebuilds its tiles again.
#[og::aliases("update navmesh, navmesh tile rebuild, dynamic navmesh, NavMeshSurface.UpdateNavMesh")]
#[og::returns(
    "Refused for an unknown navmesh, a tile outside its tiles, or triangles og.nav.bakeTriangles refuses."
)]
pub fn rebuildTile(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The tile along x, from 0.
    tx: u32,
    /// The tile along z, from 0.
    tz: u32,
    /// The level's vertices in world space, x, y, z each.
    positions: Float32Array,
    /// Three indices into the vertices a triangle, counter-clockwise seen from the side that is walked on. Empty: every three vertices are a triangle.
    indices: Uint32Array,
) -> Result<NavRebuild> {
}

/// Set, move or (with no box) remove an obstacle on a navmesh: the spans under the box (grown by the agent radius) are blocked and only the tiles it touches, and their neighbours, are rebuilt. Agents on the mesh re-plan. World state.
#[og::returns("Refused for an unknown navmesh.")]
pub fn setObstacle(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The obstacle's id, the game's own (a door's number).
    id: u32,
    /// The box; omitted removes the obstacle.
    #[og::optional]
    obstacle: NavBox,
) -> Result<NavRebuild> {
}

/// og.nav.setObstacle for any shape: a turned box (a door ajar, a fallen log), a cylinder (a pillar, a barrel) or a convex prism. The cells whose centres the shape covers, grown by the agent radius, are blocked and only the tiles it touches, and their neighbours, are rebuilt. Shares og.nav.setObstacle's ids. World state.
#[og::returns("Refused for an unknown navmesh or a convex shape of fewer than three points.")]
pub fn carve(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The obstacle's id.
    id: u32,
    /// The shape; omitted removes the obstacle.
    #[og::optional]
    shape: NavShape,
) -> Result<NavRebuild> {
}

/// Replace a reserved range of og.nav.carve obstacle ids in one edit per loaded profile. Each solid 3D collider piece (including instances) within horizontal reach of the mesh contributes its world axis-aligned box, in input order. Height is tested against each floor. Call again with the same firstId and capacity after moving colliders or updating instances; omit colliders to clear the range. Only changed boxes dirty tiles. The boxes are world state, not live bindings. In a system declare reads of og.Collider and og.Transform.
#[og::returns(
    "Refused for an unknown mesh, unreadable collider or an empty, overflowing or insufficient id range."
)]
pub fn carveColliders(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// First obstacle id reserved by the game for this batch.
    firstId: u32,
    /// Number of ids reserved, including unused slots. Do not overlap other obstacles.
    capacity: u32,
    /// Entities with og.Collider; omitted removes all obstacles in the range.
    #[og::optional]
    colliders: List<Entity>,
) -> Result<NavRebuild> {
}

/// Set, move or (with no desc) remove a run-time area on a navmesh (water, mud, a road): its tiles rebuild so no polygon mixes areas, and agents re-plan, weighing it by their og.NavFilter. World state.
#[og::returns("Refused for an unknown navmesh or an area past 63.")]
pub fn setArea(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The area's id, the game's own.
    id: u32,
    /// The shape and the area; omitted removes it.
    #[og::optional]
    desc: NavAreaDesc,
) -> Result<NavRebuild> {
}

/// Set, move or (with no desc) remove an off-mesh link on a navmesh. Paths cross it where it is cheaper than walking; an agent that reaches its start crosses it (NAV_ON_LINK, og.NavLinkReached) and lands at its end. Links baked in the navmesh asset (`link` lines) have the ids they were given. World state.
#[og::returns(
    "Whether both ends are on the mesh (a link with an end off it is kept but never crossed). Refused for an unknown navmesh."
)]
pub fn setLink(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The link's id, the game's own.
    id: u32,
    /// The link; omitted removes it.
    #[og::optional]
    desc: NavLinkDesc,
) -> Result<bool> {
}

/// Open or close an off-mesh link (a door): a closed one is never planned across, and agents on the mesh re-plan. World state.
#[og::aliases(
    "door, gate, open or close a passage, off-mesh link, Unity NavMeshLink, Godot NavigationLink"
)]
#[og::returns("Refused for an unknown navmesh or link.")]
pub fn setLinkOpen(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The link's id.
    id: u32,
    /// Open.
    open: bool,
) -> Result<Void> {
}

/// Whether two handles are of one cooked navmesh: each og.nav.load gives a copy of its own, a scene's og.Door names another, and each agent profile has its own, yet all share their links. To find the og.Door an agent waits at (NAV_AT_DOOR), compare its `link` with the agent's `activeLink` and its `mesh` with the agent's `nav` by this, not by `===`.
#[og::aliases("compare navmesh handles, which door is the agent at, find the door of a link")]
#[og::returns("True for equal handles too; false for meshes of different assets, and for two og.nav.build made.")]
pub fn sameMesh(
    /// The world.
    world: World,
    /// A navmesh.
    a: Navigation,
    /// Another.
    b: Navigation,
) -> bool {
}

/// End a crossing the game moves (NavLinkDesc.game): the agent lands at the link's end as og.nav next runs and goes on along its path.
#[og::returns("False when it is not crossing such a link.")]
pub fn finishLink(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
) -> bool {
}

/// Cancel an active off-mesh link crossing: emits og.NavLinkAborted, re-snaps the agent to the surface on the next tick, and forces a re-plan.
#[og::returns("False when the agent is not currently crossing a link.")]
pub fn cancelLink(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
) -> bool {
}

/// The point on a navmesh nearest a world point, within `extent` (half sizes).
#[og::returns("Null when no polygon is within the box.")]
pub fn nearest(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// A world point.
    point: Vector3,
    /// The search box's half sizes; zero: 2 2 2.
    #[og::optional]
    extent: Vector3,
) -> Option<Vector3> {
}

/// Result of a navmesh surface raycast.
pub struct NavRayHit {
    /// Fractional distance along the segment (0..1; 1 means reached target without hitting a wall).
    pub t: f32,
    /// World point where the ray stopped.
    #[og::unit(m)]
    pub position: Vector3,
    /// Outward wall normal if a boundary edge was struck (zero if unobstructed).
    pub normal: Vector3,
    /// True if the ray struck a navmesh boundary before reaching `to`.
    pub hitWall: bool,
}

/// Cast a ray across a navmesh's walkable polygons from `from` toward `to`.
pub fn raycast(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// Start world point.
    from: Vector3,
    /// End world point.
    to: Vector3,
) -> Option<NavRayHit> {
}

/// Sample a deterministic random walkable point on a navmesh (using an explicit seed).
pub fn randomPoint(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// Deterministic RNG seed.
    seed: u32,
) -> Option<Vector3> {
}

/// Remove a streaming tile `(tx, tz)` from a navmesh; returns true if a tile was removed.
pub fn removeTile(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// Tile X index.
    tx: u32,
    /// Tile Z index.
    tz: u32,
) -> Result<bool> {
}

/// The path an agent follows now (its corners from where it planned), for debugging and playtests; `dump_nav:<entity>` writes the same.
#[og::returns("Null for an entity that has not planned.")]
pub fn pathOf(
    /// The world.
    world: World,
    /// An entity with an og.NavAgent.
    entity: Entity,
) -> Option<NavPath> {
}
