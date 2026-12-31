#![og::part(procgen)]

/// Which height of the ground under a building its ground floor stands at.
pub enum BuildingLevel {
    /// The lowest: the floor meets the ground at its lowest point, downhill; uphill the ground stands above the floor, against the walls.
    lowest,
    /// The highest: the floor meets the ground at its highest point, uphill, so no wall is buried; downhill the foundation shows below the floor.
    highest,
    /// The mean.
    mean,
    /// BuildingFoundation.height.
    fixed,
}

/// The ground under a building and what it stands on.
pub struct BuildingFoundation {
    /// Which height of the ground the floor stands at.
    pub level: BuildingLevel,
    /// The height for `fixed`, and the height without a ground.
    #[og::unit(m)]
    pub height: f64,
    /// Metres the ground floor stands above its level.
    #[og::min(0)]
    #[og::unit(m)]
    pub plinth: f64,
    /// Metres the foundation reaches below the lowest ground under the footprint.
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f64,
}

/// One storey of a building's massing.
pub struct BuildingStorey {
    /// Floor to floor.
    #[og::default(3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres its footprint is set in from the storey below's (the ring left is a walkable terrace).
    #[og::min(0)]
    #[og::unit(m)]
    pub inset: f64,
    /// Its floor slab's thickness: the storey below's ceiling is this far under its floor.
    #[og::min(0)]
    #[og::unit(m)]
    pub slab: f64,
    /// Each of its own rooms' share of its floor (a taproom below, bedrooms above); omitted or empty: BuildingInterior.rooms.
    #[og::optional]
    pub rooms: List<f64>,
}

/// A block standing out of a wall over or under an opening: a sill, a lintel, a canopy.
pub struct BuildingTrim {
    /// Its thickness, up the wall.
    #[og::default(0.1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres it stands out of the wall's outer face.
    #[og::min(0)]
    #[og::unit(m)]
    pub projection: f64,
    /// Metres it reaches past the opening on each side.
    #[og::min(0)]
    #[og::unit(m)]
    pub overhang: f64,
}

/// What fills an opening inside its frame.
pub enum BuildingFill {
    /// Nothing: an open doorway or arch.
    none,
    /// A pane (`glass`), one face facing out (give its material doubleSided and an opacity or transmission), solid.
    glass,
    /// A door leaf: no part of the building's meshes or collision but its own meshes in its BuildingDoor.leaf, which the game swings. Only a door (sill 0) takes one.
    leaf,
}

/// How a door leaf is made, within its own width, height and thickness.
#[og::desc]
pub struct BuildingLeafMake {
    /// A board's width, about: upright boards with a groove between each two outside; 0: one smooth slab.
    #[og::default(0.16)]
    #[og::min(0)]
    #[og::unit(m)]
    pub board: f64,
    /// Level planks across its inner side, holding the boards.
    #[og::default(3)]
    #[og::max(16)]
    pub ledges: u32,
    /// Ironwork (label `iron`): strap hinges outside and a pull on both sides, standing up to 5 cm out of the leaf.
    #[og::default(true)]
    pub iron: bool,
}

/// An opening's dressing, built as parts: `frame` (its frame and glazing bars), `glass` or `leaf`, `sill`, `lintel`, `canopy`.
pub struct BuildingDressing {
    /// The frame's width across its face (0: none).
    #[og::min(0)]
    #[og::unit(m)]
    pub frame: f64,
    /// The frame's depth into the wall.
    #[og::min(0)]
    #[og::unit(m)]
    pub frameDepth: f64,
    /// Metres the frame sits in from the wall's outer face (the reveal showing in front of it).
    #[og::min(0)]
    #[og::unit(m)]
    pub inset: f64,
    /// What fills it.
    pub fill: BuildingFill,
    /// How a door leaf is made. Omitted: BuildingLeafMake's defaults, boards on three ledges with their ironwork.
    #[og::optional]
    pub leaf: BuildingLeafMake,
    /// Vertical glazing bars.
    pub mullions: u32,
    /// Horizontal glazing bars.
    pub transoms: u32,
    /// A glazing bar's width.
    #[og::min(0)]
    #[og::unit(m)]
    pub bar: f64,
    /// A sill under a window; absent, none (a door never has one).
    pub sill: Option<BuildingTrim>,
    /// A lintel over it; absent, none.
    pub lintel: Option<BuildingTrim>,
    /// A canopy over the lintel (or the head); absent, none.
    pub canopy: Option<BuildingTrim>,
}

/// An opening cut through a wall, with its reveals, and the piece placed in it.
pub struct BuildingOpening {
    /// Its width.
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Its bottom above the storey's floor; 0 makes it a door (a walkable threshold, steps down outside the ground floor).
    #[og::min(0)]
    #[og::unit(m)]
    pub sill: f64,
    /// How far its head rises from where it springs: an arch of wedges, up to half the width (a half circle). 0: flat. Above 0 only in BuildingDesc.stonework, without a dressing.
    #[og::min(0)]
    #[og::unit(m)]
    pub rise: f64,
    /// The piece's kind (the game's window or door model), placed at the opening's bottom middle facing out.
    pub kind: u32,
    /// Metres the piece sits in from the wall's outer face.
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f64,
    /// Its frame, fill, sill, lintel and canopy, built as parts; absent, a bare hole for the piece.
    pub dressing: Option<BuildingDressing>,
}

/// A band round a storey's outer walls, cut where an opening crosses it: a plinth, a string course, a cornice.
pub struct BuildingCourse {
    /// Its part's label.
    pub label: String,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Its bottom above the storey's floor (below 0: down the plinth).
    #[og::unit(m)]
    pub bottom: f64,
    /// Its height.
    #[og::default(0.2)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres it stands out of the walls.
    #[og::min(0)]
    #[og::unit(m)]
    pub projection: f64,
}

/// Blocks (`quoin`) stacked up every storey's convex corners, alternately long and short along each side.
pub struct BuildingQuoins {
    /// A long block's length along a wall.
    #[og::default(0.6)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub long: f64,
    /// A short block's.
    #[og::default(0.35)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub short: f64,
    /// A block's height.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres between two blocks, up the corner.
    #[og::min(0)]
    #[og::unit(m)]
    pub gap: f64,
    /// Metres they stand out of the walls.
    #[og::default(0.03)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub projection: f64,
}

/// How a wall's stones are cut and laid. joint, recess, ease, rough, relief and chipSize are each at most 0.4 of the smallest of course, length and bed.
#[og::desc]
pub struct MasonryDesc {
    /// A course's height, about.
    #[og::default(0.3)]
    #[og::min(0.02)]
    #[og::unit(m)]
    pub course: f64,
    /// A stone's length, about.
    #[og::default(0.5)]
    #[og::min(0.02)]
    #[og::unit(m)]
    pub length: f64,
    /// How far heights and lengths stray from those.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub vary: f64,
    /// A stone's depth into the wall: a wall no thicker than two is laid one stone deep, a thicker one as two leaves over a core.
    #[og::default(0.3)]
    #[og::min(0.02)]
    #[og::unit(m)]
    pub bed: f64,
    /// The gap between two stones.
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::unit(m)]
    pub joint: f64,
    /// How far the mortar stands behind the stones' faces.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::unit(m)]
    pub recess: f64,
    /// The width of a stone's worn edge.
    #[og::default(0.01)]
    #[og::min(0)]
    #[og::unit(m)]
    pub ease: f64,
    /// The most a stone's face stands in from the wall's.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::unit(m)]
    pub rough: f64,
    /// How deep a stone's faces dip and its edges waver; 0 leaves them flat and takes far fewer triangles.
    #[og::default(0.008)]
    #[og::min(0)]
    #[og::unit(m)]
    pub relief: f64,
    /// The chance a stone's corner has broken off.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub chip: f64,
    /// The most such a corner lost.
    #[og::default(0.06)]
    #[og::min(0)]
    #[og::unit(m)]
    pub chipSize: f64,
    /// The chance a stone a ruin's break crosses snaps there; else it is gone or stands whole.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub snap: f64,
    /// The size of the pieces a ruin breaks away in: over about that much of a wall, courses hold on together past the break's line or are gone together below it, by up to as much. 0: every stone by itself.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub bite: f64,
    /// How much darker than the lightest the darkest stone is (BuildingPart.colors).
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub tone: f64,
    /// How far apart in warmth two stones may be (BuildingPart.colors): the share of red one gains and of blue it loses over the other.
    #[og::default(0.03)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub hue: f64,
    /// The most a stone's texture leans off level either way: bedded stone such as sandstone is never cut or laid quite true.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub turn: f64,
}

/// Outer walls broken down to a line. Every storey's floor whose wall is broken below it is gone, with its rooms, and the roof with any of the wall under it.
#[og::desc]
pub struct RuinDesc {
    /// How high the walls still stand: points of metres along the outer walls (x, from the footprint's first corner on round, counter-clockwise from above, ascending) and metres over the ground floor (y); straight between them, and on from the last to the first.
    #[og::unit(m)]
    pub broken: List<Vector2>,
    /// The share of what fell that still lies at the walls' foot, as stones and earth, clear of the doors.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub left: f64,
}

/// Outer walls laid stone by stone from the foundation up, in place of flat panels. Walls that turn less than 40 degrees at a corner are one wall, so a facade goes on a round tower's whole ring, its middle at the front's. It takes no courses or quoins; its parapet has no coping.
#[og::desc]
pub struct StoneworkDesc {
    /// How the stones are cut and laid.
    pub masonry: MasonryDesc,
    /// How deep the stones over an opening are, up the wall: an arch's wedges, a lintel.
    #[og::default(0.4)]
    #[og::min(0.02)]
    #[og::unit(m)]
    pub ring: f64,
    /// Broken down to a line; absent, whole.
    pub ruin: Option<RuinDesc>,
}

/// How a facade part takes its length along a wall.
pub enum BuildingSize {
    /// Exactly its length.
    abs,
    /// Its length, stretched with the other fill parts to what the absolute parts leave.
    fill,
    /// As many copies of its length as fit, stretched to fill (at least one).
    repeat,
}

/// One part of a facade's split along a wall.
pub struct BuildingFacadePart {
    /// How it takes its length.
    pub size: BuildingSize,
    /// Its length.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub length: f64,
    /// The opening at its middle, its index in BuildingDesc.openings.
    pub opening: Option<u32>,
}

/// A facade: its parts along a wall, left to right seen from outside. A ground floor door (an opening with `sill` 0) that would have the next wall across its way in, near an acute corner, changes places with the parts beside it until there are 1.4 m of floor behind it; a building with no such place is an error, and a plot or lot it was for goes to another rule or stays empty.
pub struct BuildingFacade {
    /// Its parts.
    pub parts: List<BuildingFacadePart>,
}

/// Which walls of a storey a facade goes on.
pub enum BuildingSides {
    /// Every wall.
    all,
    /// The footprint's first edge; on a district's corner lot, every edge on a street.
    front,
    /// The edges facing away from the front.
    back,
    /// The others.
    sides,
}

/// Where a facade goes. Each wall takes the last use naming its storey and side.
pub struct BuildingFacadeUse {
    /// The facade, its index in BuildingDesc.facades.
    pub facade: u32,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Which walls.
    pub sides: BuildingSides,
}

/// A roof kind. Every one but flat and shed is built over the footprint's straight skeleton, so any simple footprint (an L, T or U) takes it.
pub enum BuildingRoofKind {
    /// Flat, with an optional parapet.
    flat,
    /// Slopes from the long sides, a gable on each edge whose corners both turn convex and that is shorter than both neighbours.
    gable,
    /// A slope from every edge.
    hip,
    /// A gable roof that breaks `rise` above the eaves to the `upper` pitch.
    gambrel,
    /// A hip roof that breaks `rise` above the eaves to the `upper` pitch (0: flat on top).
    mansard,
    /// One slope rising from the front edge, a wall under it on every other edge.
    shed,
}

/// Chimneys on a pitched roof: stacks through its ridges, the longest first, or at its point. A flat roof has none.
#[og::desc]
pub struct BuildingChimneys {
    /// How many, as far as the ridges have room; 0 none. Absent: a house of panelled walls has one, two along a ridge of 9 m or more, and stonework none.
    pub count: Option<u32>,
    /// A stack's size along the ridge.
    #[og::default(0.9)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub width: f64,
    /// Its size across the ridge.
    #[og::default(0.55)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub depth: f64,
    /// How far it stands above the highest roof it comes through.
    #[og::default(0.9)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub height: f64,
    /// How far the outermost stand in from the walls their ridge ends over. One alone stands at either end, by the seed.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(m)]
    pub inset: f64,
    /// The thickness of its cap; 0 none.
    #[og::default(0.14)]
    #[og::min(0)]
    #[og::unit(m)]
    pub cap: f64,
    /// How far the cap stands out all round.
    #[og::default(0.06)]
    #[og::min(0)]
    #[og::unit(m)]
    pub projection: f64,
    /// Pots on each. Absent: as many as stand clear of each other.
    #[og::max(64)]
    pub pots: Option<u32>,
    /// A pot's height; 0 none.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub potHeight: f64,
    /// Its radius at the foot.
    #[og::default(0.14)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub potRadius: f64,
    /// The label of a stack and its cap: a material of its own, or a wall's.
    #[og::default("wall")]
    pub label: String,
    /// The label of the pots.
    #[og::default("roof")]
    pub potLabel: String,
}

/// A building's roof over its top storey.
pub struct BuildingRoof {
    /// Its kind.
    pub kind: BuildingRoofKind,
    /// Degrees from level.
    #[og::default(35)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub angle: f64,
    /// Gambrel and mansard: degrees from level above the break.
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub upper: f64,
    /// Gambrel and mansard: metres from the eaves up to the break.
    #[og::min(0)]
    #[og::unit(m)]
    pub rise: f64,
    /// How far the eaves stand out past the walls. Pitched: the top storey's walls rise as far as its openings and their lintels and canopies need for the soffit to clear them.
    #[og::min(0)]
    #[og::unit(m)]
    pub overhang: f64,
    /// Pitched: the roof's build-up. Soffits (`eave`) hang this far under the slopes, closing them onto the walls; fascia and barge boards (`fascia`) this deep run along every free edge (0: soffits only); the top storey's ceiling hangs this far under the walls' top.
    #[og::min(0)]
    #[og::unit(m)]
    pub thickness: f64,
    /// Flat: metres the walls go on up past the roof.
    #[og::min(0)]
    #[og::unit(m)]
    pub parapet: f64,
    /// Flat with a parapet: metres its coping (`coping`) stands out past both faces (0: the wall's own cap).
    #[og::min(0)]
    #[og::unit(m)]
    pub coping: f64,
    /// Pitched: its chimneys. Omitted: BuildingChimneys' defaults, which stand one on a house; `count` 0 for none.
    #[og::optional]
    pub chimneys: BuildingChimneys,
}

/// Which way winding stairs climb, seen from above.
pub enum BuildingTurn {
    /// Whichever fits, clockwise first.
    either,
    /// To the right going up.
    clockwise,
    /// To the left going up.
    counterclockwise,
}

/// What stairs wind round: a newel post, or with `open` a well as wide as the game likes (a tower's stairs along its wall round an open middle).
#[og::desc]
pub struct BuildingSpiral {
    /// Metres from the middle to the steps' inner ends: a post's radius, or an open well's. Round a thinner post the same treads turn further a storey, so they are cut shorter to leave the headroom.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub newel: f64,
    /// Whether the middle is open, a rail round it, instead of a post.
    pub open: bool,
    /// Which way they climb.
    pub turn: BuildingTurn,
    /// Metres a step reaches below the one before it.
    #[og::default(0.12)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub thickness: f64,
    /// The least height over every step, under the turn or the floor above it. The floor above is open over the steps that leave less under it, and from 0.4 m before them.
    #[og::default(1.95)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub headroom: f64,
}

/// Stairs from each storey up to the next. Straight, a flight has a landing before its first step and past its last, as deep as it is wide and 1.1 m at least, clear of 0.85 m before every door and of the flight below and its landing (so three storeys and more stack). With `spiral` they wind round one middle from the bottom storey to the top, each storey's flight going on from the landing the one below arrives on. The floor's hole above has its slab edge closed and a rail (`rail`, 0.95 m) along each open side.
///
/// A navmesh leads up a flight 2·ceil(agentRadius / cellSize) + 3 cells wide, and through a door 2 cells wider than the same radius: 1 m stairs and 0.9 m doors need `cellSize` 0.1 and `agentRadius` 0.3. The defaults of og.nav.bake (0.25, 0.4) need straight stairs 1.75 m and doors 1.5 m wide, those of file.navmesh (0.2, 0.4) 1.4 m and 1.2 m. Winding stairs need `cellSize` 0.05 with `agentRadius` 0.3: in 0.1 m cells the narrow ends of their steps leave some flights no way up.
pub struct BuildingStairs {
    /// The room they climb in, its index on the storey they start from; winding stairs go on from there at the same place on every storey.
    pub room: u32,
    /// Their width.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// The most one step rises.
    #[og::default(0.18)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub riser: f64,
    /// A tread's depth, at the middle of the width where they wind.
    #[og::default(0.28)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub tread: f64,
    /// Whether a straight flight is open beneath: treads and risers between two strings. Else each step is a block down to the floor.
    pub open: bool,
    /// What they wind round; absent, they climb straight along a wall.
    pub spiral: Option<BuildingSpiral>,
}

/// Each storey's floor planned into rooms by recursive cuts square to the front, each cut a partition wall with a door, so every room is reached. The facades are solved first: a cut meets the outer walls between their openings (on a pier), never across the 1.1 m hall behind an outer door, never through the stair well below.
pub struct BuildingInterior {
    /// Each room's share of a storey's floor, in the order they are laid out: every storey's that has no BuildingStorey.rooms.
    pub rooms: List<f64>,
    /// A partition wall's thickness.
    #[og::default(0.12)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub partition: f64,
    /// The opening of every inner door, its index in BuildingDesc.openings.
    pub door: u32,
    /// The chance two rooms beside one cut, other than the pair it already joins, get a door too.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub loops: f64,
    /// Stairs up to each next storey; absent, none.
    pub stairs: Option<BuildingStairs>,
    /// The groups of pieces its rooms take by role, rule by rule in order: each places among what the rules before it placed.
    pub furnish: List<BuildingFurnish>,
}

/// What a room is for, read from its storey's plan: the room the ground floor's first outer door opens into is the `hall` (even when the stair well is in it); the room holding a storey's stair well is `stair`. Of the rest, the smallest room on an upper storey of three rooms or more and any room under 4 m² is a `store`; on the ground floor the largest left is `living`, the next largest sharing 0.5 m of wall with it or the hall `kitchen`, others `bedroom`; above, every other room is a `bedroom`. Ties go to the earlier room.
pub enum BuildingRole {
    /// The room the entrance opens into.
    hall,
    /// The ground floor's largest room.
    living,
    /// The ground floor's next largest, beside the living room or the hall.
    kitchen,
    /// A room to sleep in.
    bedroom,
    /// A small room.
    store,
    /// The room holding the stair well.
    stair,
}

/// Where a furnishing group's main piece stands in a room.
pub enum BuildingFurnishAt {
    /// Back to a wall, facing into the room.
    wall,
    /// Back to a wall and one side to the next, in a corner whose two walls are both free.
    corner,
    /// In the open, square to the room's longest wall and `clear` from every wall, nearest the room's middle first.
    middle,
    /// Hung from the ceiling, its satellites too: `count` of them, but no more than fit side by side, evenly along the room's longest wall and midway across it, each only where it keeps `clear`.
    ceiling,
}

/// One piece of a furnishing group: its kinds by weight and its `width` × `depth` footprint on the floor (`depth` along the way it faces).
pub struct BuildingFurniture {
    /// The pieces, each drawn by weight; empty: nothing stands here (a group with no main piece places nothing).
    pub pieces: List<ModularPick>,
    /// Its footprint across the way it faces.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// Its footprint along the way it faces.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub depth: f64,
    /// Its height: it stands under a window only if no taller than the sill. 0: nothing to walk round, as a rug.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f64,
    /// How far its foot hangs over the floor, or in a `ceiling` group its top under the ceiling. From the inner doors' height over the floor up it is in nobody's way; pieces may share a footprint one over the other.
    #[og::min(0)]
    #[og::unit(m)]
    pub up: f64,
    /// Metres before it kept free of other groups, doorways and stairs, as its doors and drawers open there, and to which one can walk from the room's doors; 0 needs none. Fronts may share their room, and its own group may stand in it (a desk's chair).
    #[og::min(0)]
    #[og::unit(m)]
    pub front: f64,
}

/// Which side of a group's main piece a satellite stands at.
pub enum BuildingGroupSide {
    /// The side the main piece faces.
    front,
    /// Its back.
    back,
    /// Its own left: its frame's +x, with +z the way it faces.
    left,
    /// Its own right.
    right,
}

/// Which way a satellite faces.
pub enum BuildingGroupFacing {
    /// Toward the main piece (chairs round a table, a low table before a sofa).
    toward,
    /// The way the main piece faces (side tables at a bed's head, counters in a run).
    along,
}

/// A piece standing at a side of a group's main piece, its footprint `gap` metres off the main piece's.
pub struct BuildingSatellite {
    /// The piece.
    pub piece: BuildingFurniture,
    /// The side it stands at.
    pub side: BuildingGroupSide,
    /// The way it faces.
    pub facing: BuildingGroupFacing,
    /// Metres from the middle of that side: toward the main piece's front at its left or right (a bed's side tables at its head: minus half the bed's depth less half the table's), toward its left at its front or back.
    #[og::unit(m)]
    pub offset: f64,
    /// Metres between the main piece's footprint and its own.
    #[og::min(0)]
    #[og::unit(m)]
    pub gap: f64,
}

/// A group of pieces a room takes, placed whole or not at all: a main piece `at` a wall, a corner or the middle, with its satellites round it (a table and its chairs, a bed and its side tables). Every piece keeps clear of each door's swing and the 0.85 m before it, a 0.8 m way between the room's doors and stair landings, and the stairs; stays `clear` metres from doorways, the stairs and earlier groups; stands under a window only below its sill; and leaves a way on foot between the room's doors and to every front. Seeded candidates (in the open, nearest the middle first) are tried and the first that fits is taken, up to `count` per room; BuildingResult.unplaced lists what found no place.
pub struct BuildingFurnish {
    /// The roles of the rooms it furnishes; empty: every role.
    pub roles: List<BuildingRole>,
    /// The rooms it furnishes, by their index on their storey, for a room whose purpose the game knows; omitted or empty: every one.
    #[og::optional]
    pub rooms: List<u32>,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Where the main piece stands.
    pub at: BuildingFurnishAt,
    /// The main piece.
    pub main: BuildingFurniture,
    /// The pieces round it.
    pub satellites: List<BuildingSatellite>,
    /// The most groups it places in one room.
    #[og::default(1)]
    pub count: u32,
    /// Metres every piece keeps from doorways (either side), the stairs and the other groups; in the open, from the walls too.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f64,
}

/// Steps down from each ground-floor door to the ground where they end (riser 0: none), inside BuildingDesc.plot: straight out, the door's width plus `margin` on each side wide; else a landing before the door and steps down along the facade, each that width clear between the wall and its cheek wall, so what walks the one walks the other; neither fitting the plot refuses the building, naming the wall and opening. Every open side standing over 0.6 m above the ground takes a cheek wall of the steps (0.95 m high, 0.2 m thick).
pub struct BuildingSteps {
    /// Its riser.
    #[og::min(0)]
    #[og::unit(m)]
    pub riser: f64,
    /// Its tread.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub tread: f64,
    /// Metres they reach past the door on each side.
    #[og::min(0)]
    #[og::unit(m)]
    pub margin: f64,
}

/// A building from a footprint (a plot): foundation on the ground, storeys, facades split into parts with openings, a roof, rooms, doors and stairs. The engine lays out what the game states; every number and every piece is the game's.
#[og::desc]
pub struct BuildingDesc {
    /// Corners in world x and z (a Vector2's y is z), either way round; the first edge is the front.
    #[og::unit(m)]
    pub footprint: List<Vector2>,
    /// The plot it stands on, corners in world x and z, either way round: its outdoor steps stay inside it (straight out, else from a landing along the facade); empty: no bound.
    #[og::unit(m)]
    pub plot: List<Vector2>,
    /// Seeds the extra doors' draws.
    pub seed: u32,
    /// The ground under it; absent, it stands at foundation.height.
    pub ground: Option<SplineGround>,
    /// What it stands on.
    pub foundation: BuildingFoundation,
    /// Its storeys, from the ground up.
    pub storeys: List<BuildingStorey>,
    /// The outer walls' thickness.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wall: f64,
    /// Lays the outer walls of stones; absent, flat panels.
    pub stonework: Option<StoneworkDesc>,
    /// The openings its facades and doors cut.
    pub openings: List<BuildingOpening>,
    /// The facades its walls may take.
    pub facades: List<BuildingFacade>,
    /// Which facade each wall takes.
    pub uses: List<BuildingFacadeUse>,
    /// Its roof.
    pub roof: BuildingRoof,
    /// Its rooms, doors and stairs; absent, its storeys are open.
    pub interior: Option<BuildingInterior>,
    /// Steps down from its ground-floor doors.
    pub steps: BuildingSteps,
    /// A piece's kind placed at every outer corner of every storey (pilasters, drainpipes).
    pub corner: Option<u32>,
    /// Bands round the outer walls.
    pub courses: List<BuildingCourse>,
    /// Blocks up the corners; absent, none.
    pub quoins: Option<BuildingQuoins>,
}

/// One label's triangles: wall, interior, reveal, floor, ceiling, terrace, foundation, roof, gable, eave, fascia, coping, stairs, rail, steps, frame, glass, sill, lintel, canopy, quoin, or a course's own label; of stonework stone, break (the fresh stone a chip or a break lays bare), mortar and rubble (the earth at a ruin's foot) in place of wall, interior, reveal and foundation (a leaf is its BuildingDoor.leaf's own meshes, `leaf` and `iron`).
pub struct BuildingPart {
    /// The label.
    pub label: String,
    /// Its triangles, uvs in metres.
    pub mesh: SplineMesh,
    /// Linear r g b a per vertex, each stone a little darker or lighter, for og.render.bufferGeometry's colors; null: white.
    pub colors: Option<Float32Array>,
}

/// A triangle mesh with positions only (a collider's or a navmesh bake's input).
pub struct BuildingShape {
    /// x y z per vertex.
    pub positions: Float32Array,
    /// Triangles, counter-clockwise from their front.
    pub indices: Uint32Array,
}

/// A piece placed in an opening, at a corner or in a room.
pub struct BuildingPiece {
    /// Its kind.
    pub kind: u32,
    /// The opening's bottom middle, the corner's foot, or a furnishing piece's footprint's middle at its foot (at its top where it hangs from the ceiling).
    pub position: Vector3,
    /// Radians about +y turning the piece's +z out of its wall (a furnishing's: into its room).
    pub yaw: f64,
    /// The opening it fills (0 for a corner; a furnishing's footprint width).
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
    /// Its storey, from 0.
    pub storey: u32,
}

/// A room of a storey.
pub struct BuildingRoom {
    /// Its storey, from 0.
    pub storey: u32,
    /// Its index in BuildingInterior.rooms.
    pub room: u32,
    /// What it is for, read from the storey's plan.
    pub role: BuildingRole,
    /// Its floor's height.
    #[og::unit(m)]
    pub floor: f64,
    /// Its floor's corners in x and z (a Vector2's y is z), counter-clockwise seen from above.
    pub polygon: List<Vector2>,
}

/// A door: the rooms it joins (4294967295 the outside), its threshold's middle and width, and the leaf its dressing fills it with.
pub struct BuildingDoor {
    /// Its storey, from 0.
    pub storey: u32,
    /// The room on its inner side (an outer door's room inside; an inner door's, the room its leaf's -z faces).
    pub a: u32,
    /// The room on its other side (4294967295: the outside), the one its leaf's +z faces.
    pub b: u32,
    /// Its threshold's middle.
    pub position: Vector3,
    /// Its width.
    #[og::unit(m)]
    pub width: f64,
    /// Its leaf, when its opening's dressing fills it with one: the game swings it, and a navmesh links across it.
    pub leaf: Option<BuildingLeaf>,
}

/// A door leaf, its mesh in its own frame: the hinge's foot at the origin, +x across the doorway, +y up, +z out of its wall (out of the building, or toward its door's room `b`).
pub struct BuildingLeaf {
    /// Its hinge's foot, closed.
    pub position: Vector3,
    /// Radians about +y turning its frame into the building's.
    pub yaw: f64,
    /// Across the doorway.
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
    /// Its thickness, along its z.
    #[og::unit(m)]
    pub thickness: f64,
    /// Its boards' triangles (label `leaf`), uvs in metres, v along the grain.
    pub mesh: SplineMesh,
    /// Its ironwork's (label `iron`), which turns with it; without triangles when it has none.
    pub iron: SplineMesh,
}

/// What an outer opening is.
pub enum BuildingOutwardUse {
    /// A door: its sill is the floor.
    door,
    /// A window.
    window,
    /// A shop's window: the ground floor's, 1.8 m wide or more.
    shop,
}

/// An opening in an outer wall, seen from outside: where a sign, an awning, a shutter or a window box goes, or which windows light up at night.
pub struct BuildingOutward {
    /// Its index in BuildingDesc.openings.
    pub opening: u32,
    /// A door, a window or a shop's window.
    pub r#use: BuildingOutwardUse,
    /// Its storey, from 0.
    pub storey: u32,
    /// The room behind it, as BuildingRoom.room (4294967295: none).
    pub room: u32,
    /// Its wall, the index in BuildingResult.walls.
    pub wall: u32,
    /// Its bottom middle on the wall's outer face.
    pub position: Vector3,
    /// Radians about +y turning +z out of its wall.
    pub yaw: f64,
    /// Its width.
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
}

/// A pitched roof's edge over a wall, where a gutter hangs.
pub struct BuildingEave {
    /// The height of its underside.
    #[og::unit(m)]
    pub height: f64,
    /// How far it stands out from the wall's outer face.
    #[og::unit(m)]
    pub out: f64,
    /// How deep the board along it is, up from `height`.
    #[og::unit(m)]
    pub depth: f64,
}

/// A stretch of outer wall on one storey, between two corners.
pub struct BuildingWall {
    /// Its storey, from 0.
    pub storey: u32,
    /// Its left end seen from outside, on the outer face at its foot.
    pub from: Vector3,
    /// Its right end.
    pub to: Vector3,
    /// Radians about +y turning +z out of it.
    pub yaw: f64,
    /// The height of its top.
    #[og::unit(m)]
    pub top: f64,
    /// The eaves over it; null under a gable, a parapet or another storey.
    pub eave: Option<BuildingEave>,
}

/// What keeps a furnishing group from a place, in the order it is looked for.
pub enum BuildingUnfit {
    /// The room is too small or too low.
    size,
    /// A window whose sill is lower than the piece's top.
    window,
    /// A doorway, or the way between two.
    door,
    /// The stairs or their landings.
    stairs,
    /// Another group, or what it keeps free before it.
    group,
    /// No room for its own `front`.
    front,
    /// It would shut off a door or another's front.
    way,
}

/// The groups of a furnishing rule that found no place in a room.
pub struct BuildingUnplaced {
    /// The rule, its index in BuildingInterior.furnish.
    pub rule: u32,
    /// The room's storey, from 0.
    pub storey: u32,
    /// The room, as BuildingRoom.room.
    pub room: u32,
    /// How many fewer than the rule's `count` stand there.
    pub groups: u32,
    /// What kept them from the place that came nearest to fitting.
    pub why: BuildingUnfit,
}

/// What og.procgen.building made.
pub struct BuildingResult {
    /// One mesh per label, in label order.
    pub parts: List<BuildingPart>,
    /// Every solid surface: walls, floors, roof, stairs (a static mesh collider).
    pub collision: BuildingShape,
    /// Every surface a character stands on: floors, terraces, thresholds, treads, steps (a navmesh bake's input).
    pub walkable: BuildingShape,
    /// The pieces to place: in the outer openings and at corners, then in the inner doors, then the furnishings (each group's main piece, then its satellites).
    pub pieces: List<BuildingPiece>,
    /// The furnishing groups that found no place; empty when every rule stands its `count` in every room it furnishes.
    pub unplaced: List<BuildingUnplaced>,
    /// Every storey's rooms.
    pub rooms: List<BuildingRoom>,
    /// Outer doors and the doors between rooms, each with its leaf; every room reaches every other on its storey.
    pub doors: List<BuildingDoor>,
    /// Every opening of the outer walls, doors too, storey by storey; none of a ruin's.
    pub outward: List<BuildingOutward>,
    /// The outer walls, storey by storey; none of a ruin's.
    pub walls: List<BuildingWall>,
    /// The ground floor's height.
    #[og::unit(m)]
    pub floor: f64,
    /// The top of the walls, where the roof starts.
    #[og::unit(m)]
    pub top: f64,
}

/// Build a whole building on a plot: foundation conformed to the ground, storeys with setbacks, facades split into parts with openings, a roof of six kinds over any simple footprint, rooms with doors and stairs, furnishing hooks the game's rules fill. Returns meshes by label, a collision mesh, walkable floors, the pieces to place and the room graph.
#[og::aliases(
    "procedural building, house generator, building generator, facade, floor plan, rooms, interior generation, roof, straight skeleton, foundation on slope, modular building, plot, spiral stairs, staircase, stone wall, masonry, round tower, arch, gate, ruin, broken wall, castle"
)]
#[og::returns(
    "Refused for a footprint that has no area or crosses itself, a storey, opening or facade value outside its range, an index naming nothing, an opening wider than its part or above its ceiling, a storey too small for its rooms, stairs that fit nowhere in their room or leave too little height over a turn, stairs or walls that leave a room, or the next flight, no way in for a body 0.6 m wide (0.2 m less than the doors or stairs, where they are narrower than 0.8 m), an arched opening outside stonework, or one that leaves no wall beside it."
)]
pub fn building(
    /// The plot, the ground, the massing, the facades, the roof and the interior.
    desc: BuildingDesc,
) -> Result<BuildingResult> {
}

/// og.procgen.building beside the game, for one the player should not wait for: the first call asks for it and answers null, and so does every later call with the same desc until it is ready; then one call answers it, and the next would ask anew. Call it every tick until it answers: one asked for and dropped is made all the same, and held until the world ends. It is made on a thread of its own, one building at a time (og.loading.idle is false meanwhile). In the world's first tick (and in GameDesc.start) the first call waits and answers the building: the opening scene has it, and one asked for later comes in play. What was asked for is world state: decide it from the simulation, never from the camera or the frame time. A save, a rollback and a replay answer it at the same tick. On the web it is made as a tick starts and holds that frame up as og.procgen.building does: cook what can be known ahead.
#[og::aliases(
    "background generation, asynchronous building, generate without a hitch, building on a thread, async procgen"
)]
#[og::returns(
    "The building, or null while it is not ready. Refused, when it is due, for what og.procgen.building refuses (its reason)."
)]
pub fn buildingLater(
    /// The world the building is for.
    world: World,
    /// The building, as og.procgen.building's.
    desc: BuildingDesc,
    /// Ticks from the first call to the tick it is ready: give it the time such a building takes. A scripted run (og test, og render) and an og.net session wait for one that takes longer; on the display it is ready when it is made, at a tick og.load.completions records.
    delayTicks: u32,
) -> Result<Option<BuildingResult>> {
}
