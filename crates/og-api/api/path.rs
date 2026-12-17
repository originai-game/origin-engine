//! Paths: a curve through or controlled by points, measured by arc length so a parameter t from 0 to 1 moves along it at an even speed. catmullRom passes through every point (tension 0.5), bezier chains cubic segments `p0 c0 c1 p1 c2 c3 p2 ...`, linear joins straight segments; a closed path joins its last point to its first and wraps t.
//! Make one with og.path.create, or declare it in a scene and find it with og.path.find. Paths are assets, not world state.
#![og::module(path, core(Path, CurveDesc, PathFollower, create, find))]

/// A path: its points, kind and arc-length table.
#[og::handle]
pub struct Path;

/// A Path handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Path)]
pub struct Path;

/// How the points make the curve.
pub enum PathKind {
    /// Through every point, as three.js CatmullRomCurve3: tension scales the tangents (0.5 is Catmull-Rom).
    catmullRom,
    /// Cubic Bezier segments: anchor, two controls, anchor, ... (3n + 1 points open, 3n closed).
    bezier,
    /// Straight segments between the points.
    linear,
}

/// A PathKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = PathKind)]
pub struct PathKind;

/// What makes a path (three.js's Curve; PathDesc is og.nav's path query).
#[og::desc]
pub struct CurveDesc {
    /// The points, in order: at least 2 (catmullRom, linear), 3n + 1 open or 3n closed (bezier).
    pub points: List<Vector3>,
    /// Join the last point to the first; t wraps.
    pub closed: bool,
    /// How the points make the curve.
    pub kind: PathKind,
    /// catmullRom's tangent scale, as three.js's tension.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub tension: f32,
}

/// A point of a path.
pub struct PathSample {
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// The unit direction of travel.
    pub tangent: Vector3,
    /// A unit up perpendicular to the tangent: world +Y made perpendicular (world +Z where the path runs straight up or down).
    pub up: Vector3,
}

/// Parallel xyz triples in parameter order, with the same frame as og.path.sample.
pub struct PathSamples {
    /// World positions in metres.
    pub positions: Float32Array,
    /// Unit directions of travel.
    pub tangents: Float32Array,
    /// Unit up vectors perpendicular to the tangents.
    pub ups: Float32Array,
}

/// The point of a path nearest another point.
pub struct PathNearest {
    /// Its arc-length parameter, 0 to 1.
    #[og::unit(ratio)]
    pub t: f32,
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// How far it is from the point asked about.
    #[og::unit(m)]
    pub distance: f32,
}

/// Moves the entity along a path at `speed`, by the engine's og.path system after the game's systems and before physics: og.Transform.position is the path's point at `distance` plus `offset` (in the path's frame with align, else in world axes). Advanced by scaled time (slow motion, hit stop). The distance is the component's own field, so a snapshot, a restore and the world hash carry it, and writing it moves the entity there.
#[og::component]
pub struct PathFollower {
    /// The path (og.path.create or og.path.find); 0 does nothing.
    pub path: Path,
    /// Metres per second along the path; negative goes backwards.
    #[og::default(1)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How far along the path it is, from its start; written every tick, set it to place the entity.
    #[og::unit(m)]
    pub distance: f32,
    /// Wrap at the end (and the start, going backwards); otherwise stop there and set `finished`.
    #[og::default(true)]
    pub r#loop: bool,
    /// Turn og.Transform.quaternion to face along the tangent: the entity's forward (+Z) along it and +Y the path's up. For a camera riding the path, sample it and use og.transform.lookAt.
    pub align: bool,
    /// Added to the path's point: along the path's right, up and backward axes with align, else world x, y and z.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Moves while true.
    #[og::default(true)]
    pub playing: bool,
    /// Written: a path without loop reached its end.
    #[og::readonly]
    pub finished: bool,
}

/// Make a path from points. Free it with og.path.destroy.
#[og::returns(
    "Refused for too few points for the kind (bezier needs 3n + 1 open, 3n closed) or a point that is not finite."
)]
pub fn create(
    /// The world.
    world: World,
    /// The points, kind, closed and tension.
    desc: CurveDesc,
) -> Result<Path> {
}

/// Free a path og.path.create made. Its handle then names nothing and is never given to another path: og.path.sample and the other reads refuse it, and a PathFollower, CameraRail or river that names it (a world restored to before the free) does nothing, as with 0. Not in a snapshot: restoring one does not bring it back. Call it between ticks, after despawning or re-pointing what follows it.
#[og::aliases("free path, delete path, remove spline")]
#[og::returns(
    "Refused for a path og.path.create did not make (a scene's stays, kept by its name) or one destroyed, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroy(
    /// The world.
    world: World,
    /// The path og.path.create answered.
    path: Path,
) -> Result<Void> {
}

/// A path a loaded scene declares (`path "<name>" { ... }`), by name.
#[og::returns("Refused for a name no spawned scene declares; the reason lists the names.")]
pub fn find(
    /// The world.
    world: World,
    /// The path's name in its scene.
    name: String,
) -> Result<Path> {
}

/// The point at arc-length parameter t: 0 the start, 1 the end (a closed path wraps, an open one clamps). Equal steps of t are equal lengths along the curve.
#[og::returns("Refused for a dead path.")]
pub fn sample(
    /// The world.
    world: World,
    /// The path.
    path: Path,
    /// The parameter, 0 to 1.
    t: f32,
) -> Result<PathSample> {
}

/// Sample a path in one call for ribbons, roads or placement. Closed paths wrap and open paths clamp each parameter.
#[og::returns("Refused for a dead path or unless given 1 to 1048576 finite parameters.")]
pub fn sampleMany(
    /// The world.
    world: World,
    /// The path.
    path: Path,
    /// Arc-length parameters, 0 to 1.
    parameters: Float32Array,
) -> Result<PathSamples> {
}

/// Its length along the curve.
#[og::returns("Metres; refused for a dead path.")]
pub fn length(
    /// The world.
    world: World,
    /// The path.
    path: Path,
) -> Result<f32> {
}

/// The point of the path nearest a point, with its parameter: snapping to a track, projecting a pointer onto a rail.
#[og::returns("Refused for a dead path.")]
pub fn nearest(
    /// The world.
    world: World,
    /// The path.
    path: Path,
    /// The point.
    point: Vector3,
) -> Result<PathNearest> {
}
