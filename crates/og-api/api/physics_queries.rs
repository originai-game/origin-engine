#![og::part(physics)]

/// QueryFilter.kindFlags bit: include dynamic bodies.
pub const QUERY_DYNAMIC: u32 = 1;

/// QueryFilter.kindFlags bit: include fixed bodies and static colliders.
pub const QUERY_FIXED: u32 = 2;

/// QueryFilter.kindFlags bit: include kinematic bodies and controllers.
pub const QUERY_KINEMATIC: u32 = 4;

/// Which colliders a scene query considers. The zero value considers every solid collider on every layer.
#[og::desc]
pub struct QueryFilter {
    /// Layers to consider: a collider counts when its layers meet this; 0 means every layer.
    pub mask: u32,
    /// Also report sensors.
    pub includeSensors: bool,
    /// An entity to ignore, such as the caster itself.
    pub exclude: Option<Entity>,
    /// Body kinds to consider (QUERY_DYNAMIC | QUERY_FIXED | QUERY_KINEMATIC); 0 means all.
    pub kindFlags: u32,
}

/// A ray for og.physics.castRay.
#[og::desc]
pub struct RaycastDesc {
    /// Where the ray starts.
    #[og::unit(m)]
    pub origin: Vector3,
    /// Where it points; it need not be normalised and must not be zero (in 2D, not zero in xy).
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How far it reaches; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// A ray starting inside a solid collider hits immediately at distance 0; false reports where it exits the surface.
    #[og::default(true)]
    pub solid: bool,
    /// Which colliders count.
    pub filter: QueryFilter,
}

/// The nearest collider a ray meets.
pub struct RaycastHit {
    /// Local feature kind: 0 unknown, 1 vertex, 2 edge, 3 face.
    pub featureKind: u32,
    /// Rapier feature index within this shape, not stable across geometry edits.
    pub featureIndex: u32,
    /// The collider's entity.
    pub entity: Entity,
    /// The body the collider belongs to: its own entity, or for a compound child collider (an og.Collider on a child of an og.RigidBody) the ancestor body it is part of.
    pub body: Entity,
    /// From the origin along the normalised direction.
    #[og::unit(m)]
    pub distance: f32,
    /// Where the ray meets the collider.
    pub point: Vector3,
    /// The surface normal there (z is 0 in 2D).
    pub normal: Vector3,
    /// Surface material tag of the hit collider at the point (`og.Collider.surfaceTag`, or on a terrain the layer's there, `TerrainLayerDesc.surfaceTag`).
    pub surfaceTag: u32,
}

/// A ray for og.physics.castRayAll: og.physics.castRay's fields and a cap on the hits.
#[og::desc]
pub struct RaycastAllDesc {
    /// Where the ray starts.
    #[og::unit(m)]
    pub origin: Vector3,
    /// Where it points; it need not be normalised and must not be zero (in 2D, not zero in xy).
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How far it reaches; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// A ray starting inside a solid collider hits immediately at distance 0; false reports where it exits the surface.
    #[og::default(true)]
    pub solid: bool,
    /// Which colliders count.
    pub filter: QueryFilter,
    /// The most hits returned, nearest first; 0 is MAX_RAYCAST_HITS (256), and more is held to it.
    #[og::min(0)]
    #[og::max(256)]
    pub maxHits: u32,
}

/// A point for og.physics.projectPoint.
#[og::desc]
pub struct ProjectPointDesc {
    /// The point to project (its z is ignored in 2D).
    #[og::unit(m)]
    pub point: Vector3,
    /// How far a collider may be; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// A point inside a collider is its own projection (distance 0); false projects it onto the collider's surface.
    #[og::default(true)]
    pub solid: bool,
    /// Which colliders count.
    pub filter: QueryFilter,
}

/// Where a point projects onto the nearest collider.
pub struct PointProjection {
    /// The collider's entity.
    pub entity: Entity,
    /// The body it belongs to (RaycastHit.body).
    pub body: Entity,
    /// The nearest point on the collider, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// Unit direction out of the collider at the point, towards a point outside it (from a point inside, still outward); zero when the distance is 0.
    pub normal: Vector3,
    /// From the queried point to `point`.
    #[og::unit(m)]
    pub distance: f32,
    /// Whether the queried point is inside the collider.
    pub inside: bool,
    /// Surface material tag of the nearest collider at the point (`og.Collider.surfaceTag`, or on a terrain the layer's there, `TerrainLayerDesc.surfaceTag`).
    pub surfaceTag: u32,
}

/// The shape of a shape cast or an overlap test: the shape fields of a Collider. The zero value is a 1 m box.
#[og::desc]
pub struct ShapeDesc {
    /// The shape, as Collider.shape; a cast or an overlap is made for box, sphere, capsule, cylinder, cone, convex, trimesh and polyline.
    pub shape: ColliderShape,
    /// Full extents of a box.
    #[og::default(1, 1, 1)]
    #[og::unit(m)]
    pub size: Vector3,
    /// Radius of a sphere, circle, capsule, cylinder or cone.
    #[og::default(0.5)]
    #[og::unit(m)]
    pub radius: f32,
    /// Capsule, cylinder or cone height.
    #[og::default(1)]
    #[og::unit(m)]
    pub height: f32,
    /// The geometry of a convex, triangle-mesh or polyline shape.
    pub mesh: Geometry,
}

/// A shape turning and translating over the interval [0, 1].
#[og::desc]
pub struct MotionCastDesc {
    /// Moving shape.
    pub shape: ShapeDesc,
    /// Starting world position.
    pub position: Vector3,
    /// Starting world rotation.
    pub quaternion: Quaternion,
    /// Centre of rotation in the shape's local frame.
    pub pivot: Vector3,
    /// World displacement of the pivot in metres.
    pub linear: Vector3,
    /// World rotation vector (axis times radians, z in 2D).
    pub angular: Vector3,
    /// Which colliders count.
    pub filter: QueryFilter,
}

/// First contact along a motion.
pub struct MotionCastHit {
    /// Collider entity.
    pub entity: Entity,
    /// Owning rigid body.
    pub body: Entity,
    /// Fraction of the motion completed, zero for initial overlap.
    pub fraction: f32,
    /// World point on the collider.
    pub point: Vector3,
    /// Outward world normal.
    pub normal: Vector3,
    /// Surface material at the hit.
    pub surfaceTag: u32,
}

/// Target and controller state for one velocity correction.
#[og::desc]
pub struct PidDesc {
    /// Target world position.
    pub position: Vector3,
    /// Target world rotation.
    pub quaternion: Quaternion,
    /// Target linear velocity.
    pub linear: Vector3,
    /// Target angular velocity.
    pub angular: Vector3,
    /// Elapsed seconds, positive.
    pub dt: f32,
    /// Proportional gain.
    pub kp: f32,
    /// Integral gain, zero for PD.
    pub ki: f32,
    /// Derivative gain.
    pub kd: f32,
    /// Previous accumulated position error, initially zero.
    pub linearIntegral: Vector3,
    /// Previous accumulated rotation error, initially zero.
    pub angularIntegral: Vector3,
}

/// Velocity changes and the integrals to keep in world state for the next call.
pub struct PidCorrection {
    /// Add to Velocity.linear.
    pub linear: Vector3,
    /// Add to Velocity.angular.
    pub angular: Vector3,
    /// Updated position integral.
    pub linearIntegral: Vector3,
    /// Updated rotation integral.
    pub angularIntegral: Vector3,
}

/// A shape swept along a direction for og.physics.castShape.
#[og::desc]
pub struct ShapeCastDesc {
    /// The swept shape.
    pub shape: ShapeDesc,
    /// Where the sweep starts.
    #[og::unit(m)]
    pub position: Vector3,
    /// The shape's rotation; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Where it sweeps; it need not be normalised and must not be zero.
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How far it sweeps; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// Which colliders count.
    pub filter: QueryFilter,
}

/// A shape swept along a direction for og.physics.castShapeAll: castShape's fields and a cap on the hits.
#[og::desc]
pub struct ShapeCastAllDesc {
    /// The swept shape.
    pub shape: ShapeDesc,
    /// Where the sweep starts.
    #[og::unit(m)]
    pub position: Vector3,
    /// The shape's rotation; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Where it sweeps; it need not be normalised and must not be zero.
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How far it sweeps; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// Which colliders count.
    pub filter: QueryFilter,
    /// The most hits returned, nearest first; 0 is MAX_RAYCAST_HITS (256), and more is held to it.
    #[og::min(0)]
    #[og::max(256)]
    pub maxHits: u32,
}

/// A collider a swept shape meets.
pub struct ShapeCastHit {
    /// The collider's entity.
    pub entity: Entity,
    /// The body the collider belongs to: its own entity, or for a compound child collider the ancestor body it is part of.
    pub body: Entity,
    /// How far the shape travelled before touching.
    #[og::unit(m)]
    pub distance: f32,
    /// The contact point on the hit collider, in world space.
    pub point: Vector3,
    /// The hit collider's surface normal there, in world space.
    pub normal: Vector3,
    /// Surface material tag of the hit collider at the point (`og.Collider.surfaceTag`, or on a terrain the layer's there, `TerrainLayerDesc.surfaceTag`).
    pub surfaceTag: u32,
}

/// A shape placed in the world for og.physics.overlap.
#[og::desc]
pub struct OverlapDesc {
    /// The shape.
    pub shape: ShapeDesc,
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Which colliders count.
    pub filter: QueryFilter,
}

/// A point placed in the world for og.physics.overlapPoint.
#[og::desc]
pub struct PointOverlapDesc {
    /// The point to test (z is ignored in 2D).
    #[og::unit(m)]
    pub point: Vector3,
    /// Which colliders count.
    pub filter: QueryFilter,
}

/// A body's mass properties as computed by the solver.
pub struct MassProperties {
    /// Total mass in kilograms (0 for static and kinematic bodies).
    #[og::unit(kg)]
    pub mass: f32,
    /// World-space centre of mass.
    #[og::unit(m)]
    pub centerOfMass: Vector3,
    /// Local principal angular inertia (in 2D only z is non-zero).
    pub inertia: Vector3,
}

/// A solid collider that an entity touches (og.physics.contacts).
pub struct TouchingContact {
    /// The entity's own collider in the contact: itself, or for a compound body one of its children.
    pub collider: Entity,
    /// The collider it touches.
    pub other: Entity,
    /// The body `other` belongs to; `other` itself when it has none.
    pub otherBody: Entity,
    /// The middle of the points where they touch, each weighed by how hard it presses.
    #[og::unit(m)]
    pub point: Vector3,
    /// The unit normal there, out of `other` towards the entity (z is 0 in 2D).
    pub normal: Vector3,
    /// How hard `other` pushes the entity along `normal`: the solver's normal impulse over the tick's last physics substep (og.Physics.substeps; with 1, the whole tick) divided by that substep's length, so it reads the same at any substep count. A resting box presses with its weight. Friction is not in it.
    #[og::min(0)]
    #[og::unit(newton)]
    pub force: f32,
    /// How hard `other` drags the entity along the surface, over the same substep.
    #[og::unit(newton)]
    pub friction: Vector3,
    /// The entity's velocity along the surface at `point`, relative to `other`: not zero while it slides.
    #[og::unit(mps)]
    pub slip: Vector3,
    /// The entity's surface tag at the point (Collider.surfaceTag).
    pub surfaceTag: u32,
    /// `other`'s surface tag at the point (Collider.surfaceTag, or a terrain layer's).
    pub otherSurfaceTag: u32,
}

/// Geometry for convex, triangle-mesh and polyline colliders, in the mesh's own space.
#[og::desc]
pub struct MeshDesc {
    /// Vertex positions (2D polygons use x and y).
    pub positions: List<Vector3>,
    /// Triangles as triples of indices into positions; a convex hull ignores them; a polyline uses empty for an open chain or [a, b, a] triples per segment.
    pub indices: List<u32>,
}

/// The nearest collider along a ray in the live Rapier simulation. Before og.physics a system sees tick-start colliders, not what was spawned, moved or removed since; after it, this tick's stepped colliders. Between ticks it also sees the edits made since the last step: new and removed colliders, changed static ones and moved fixed bodies. Before the first step queries initialize the simulation without advancing time; a restore immediately replaces it.
#[og::aliases(
    "ray, line trace, hit test, mouse picking, Unity Physics.Raycast, Godot intersect_ray, Unreal LineTraceSingle"
)]
#[og::returns("The hit, or null when nothing is hit; refused for a zero direction.")]
pub fn castRay(
    /// The world.
    world: World,
    /// The ray and the filter.
    desc: RaycastDesc,
) -> Result<Option<RaycastHit>> {
}

/// castRay for many rays at once: the same answers, in one call. The colliders are read once for all of them, which between ticks is most of what a single castRay costs, and more the more colliders there are: cast the hundreds of rays that place a level's props, or sample a cone, this way.
#[og::aliases("batch raycast, many rays, Unity RaycastCommand")]
#[og::returns(
    "One answer per ray, in order: its nearest hit, or null. One bad ray refuses them all, naming its index."
)]
pub fn castRays(
    /// The world.
    world: World,
    /// The rays, each with its own filter.
    rays: List<RaycastDesc>,
) -> Result<List<Option<RaycastHit>>> {
}

/// Every collider along a ray within its reach, one hit each at its first crossing, nearest first (ties in collider entity order, so every host and run list them alike), at most `maxHits`: what a piercing shot passes through, everything under a cursor. The same view of the colliders as og.physics.castRay; its first hit is castRay's.
#[og::returns("The hits, nearest first; empty when nothing is hit; refused for a zero direction.")]
pub fn castRayAll(
    /// The world.
    world: World,
    /// The ray, the filter and the cap.
    desc: RaycastAllDesc,
) -> Result<List<RaycastHit>> {
}

/// The nearest point on any collider to a point, within maxDistance: snapping to a surface, the closest cover, whether a point is inside a solid. The same view of the colliders as og.physics.castRay.
#[og::returns(
    "The projection, or null when no collider is within reach; refused for a point that is not finite."
)]
pub fn projectPoint(
    /// The world.
    world: World,
    /// The point, its reach, solid or surface, and the filter.
    desc: ProjectPointDesc,
) -> Result<Option<PointProjection>> {
}

/// Sweep with translation and rotation against the current scene.
#[og::returns("First hit or null.")]
pub fn castMotion(
    /// The world.
    world: World,
    /// Motion and filter.
    desc: MotionCastDesc,
) -> Result<Option<MotionCastHit>> {
}

/// Compute a Rapier PID correction from the last simulated body pose without applying it.
#[og::returns("Correction and next integrals, or null without a simulated body.")]
pub fn pidCorrection(
    /// The world.
    world: World,
    /// The controlled body.
    entity: Entity,
    /// Target, gains and prior integrals.
    desc: PidDesc,
) -> Result<Option<PidCorrection>> {
}

/// The first collider a shape meets when swept along a direction; the same view of the colliders as castRay.
#[og::returns("The hit, or null; refused for a zero direction or an unknown mesh.")]
pub fn castShape(
    /// The world.
    world: World,
    /// The shape, its sweep and the filter.
    desc: ShapeCastDesc,
) -> Result<Option<ShapeCastHit>> {
}

/// castShape for many sweeps at once: the same answers, in one call, as castRays is to castRay.
#[og::returns(
    "One answer per sweep, in order: its first hit, or null. One bad sweep refuses them all, naming its index."
)]
pub fn castShapes(
    /// The world.
    world: World,
    /// The sweeps, each with its own shape and filter.
    casts: List<ShapeCastDesc>,
) -> Result<List<Option<ShapeCastHit>>> {
}

/// Every collider a shape meets when swept along a direction, nearest first (ties in entity order), at most `maxHits`; the same view of the colliders as castRay.
#[og::returns("The hits, nearest first; refused for a zero direction or an unknown mesh.")]
pub fn castShapeAll(
    /// The world.
    world: World,
    /// The shape, its sweep, the filter and the cap.
    desc: ShapeCastAllDesc,
) -> Result<List<ShapeCastHit>> {
}

/// Every collider overlapping a shape, sorted by entity id; the same view of the colliders as castRay.
#[og::aliases(
    "overlap sphere, area query, shapes in range, Unity Physics.OverlapSphere, Godot intersect_shape"
)]
pub fn overlap(
    /// The world.
    world: World,
    /// The shape, its placement and the filter.
    desc: OverlapDesc,
) -> Result<List<Entity>> {
}

/// Every collider containing a point, sorted by entity id; the same view of the colliders as castRay.
pub fn overlapPoint(
    /// The world.
    world: World,
    /// The point and the filter.
    desc: PointOverlapDesc,
) -> Result<List<Entity>> {
}

/// The solid colliders an entity touches and how hard, for as long as they touch: a scrape's sound and sparks, a pressure plate, what a crate stands on. Always what the last physics step left: an update system reads the previous tick's, a late one (after og.physics) this tick's, and between ticks it is the last tick's, without the edits made since. Nothing before the first step. After a restore or a rollback it is what it was when the snapshot was taken; after og.resetWorld nothing until a step, and never a despawned entity. Changes nothing and costs a game that does not ask nothing. For the moment of a hit read og.CollisionStarted.
#[og::aliases(
    "contact force, pressure plate, scrape, sliding sound, Unity OnCollisionStay, Collision.contacts, Godot get_contact_impulse"
)]
#[og::returns(
    "One entry per pair of colliders, by the entity's collider, then the other, in entity order; empty when it touches nothing."
)]
pub fn contacts(
    /// The world.
    world: World,
    /// A body, one of its child colliders, or a collider without a body.
    entity: Entity,
) -> Result<List<TouchingContact>> {
}

/// The live simulation's computed mass, world centre of mass and local principal inertia for a RigidBody entity, or null if not a body. Uses the same initialization and tick boundary as castRay.
pub fn massProperties(
    /// The world.
    world: World,
    /// The body's entity.
    entity: Entity,
) -> Result<Option<MassProperties>> {
}

/// The live simulation's world-space linear velocity of a RigidBody entity at a world-space point (linear + angular × (point - com)), or null if not a body. Uses the same initialization and tick boundary as castRay.
pub fn velocityAtPoint(
    /// The world.
    world: World,
    /// The body's entity.
    entity: Entity,
    /// The world-space point.
    point: Vector3,
) -> Result<Option<Vector3>> {
}

/// Every entity inside a sensor now, each once, sorted by entity id: who stands on a pressure plate, what lies in a pickup zone, how many are in a capture area. It is what og.SensorEntered and og.SensorExited have added up to, read from og.Contact (the pairs of the last step), so inside a system the system lists og.Contact in its reads; it is world state, the same after a restore and while a hit stop holds the step. Something that passes through a sensor within one step is never in it, and sends neither event.
#[og::aliases(
    "trigger contents, who is in the trigger, Godot get_overlapping_bodies, Unity OnTriggerStay, Unreal GetOverlappingActors, pressure plate occupants, entities in zone"
)]
#[og::returns(
    "Empty when nothing is inside; refused for an entity without a sensor collider, and inside a system that does not read og.Contact."
)]
pub fn sensorContents(
    /// The world.
    world: World,
    /// The sensor: an entity whose og.Collider has `sensor` set.
    sensor: Entity,
) -> Result<List<Entity>> {
}

/// Push a dynamic body with a force (N, world axes) over the next physics step, at a world point or its centre of mass: call it every tick for a steady force (thrust, wind, a car's downforce or an anti-roll assist). Applied by the og.physics step after the systems, in the order given, then gone; a hit stop drops it. Kinematic and static bodies ignore it. Pushes not yet applied are world state (in snapshots and the hash).
#[og::aliases("force, thrust, push over time, Unity AddForce, Godot apply_force")]
#[og::returns(
    "Refused for an entity without an og.RigidBody, or a force or point that is not finite."
)]
pub fn applyForce(
    /// The world.
    world: World,
    /// The body's entity (an og.RigidBody).
    entity: Entity,
    /// The force in newtons (2D uses x and y).
    force: Vector3,
    /// Where it acts, in world space; omitted is the centre of mass (no spin).
    #[og::optional]
    point: Vector3,
) -> Result<Void> {
}

/// Give a dynamic body an impulse (N·s, world axes) at a world point or its centre of mass: a sudden change of momentum (a kick, a hit, a jump: its velocity changes by impulse / mass), applied by the next physics step (after a hit stop ends). As applyForce otherwise.
#[og::aliases(
    "knockback, push, hit force, Unity AddForce ForceMode.Impulse, Godot apply_impulse, Unreal AddImpulse"
)]
#[og::returns(
    "Refused for an entity without an og.RigidBody, or an impulse or point that is not finite."
)]
pub fn applyImpulse(
    /// The world.
    world: World,
    /// The body's entity (an og.RigidBody).
    entity: Entity,
    /// The impulse in newton-seconds (2D uses x and y).
    impulse: Vector3,
    /// Where it acts, in world space; omitted is the centre of mass.
    #[og::optional]
    point: Vector3,
) -> Result<Void> {
}

/// Turn a dynamic body with a torque (N·m about each world axis; 2D uses z) over the next physics step, as applyForce: call it every tick for a steady twist.
#[og::returns("Refused for an entity without an og.RigidBody, or a torque that is not finite.")]
pub fn applyTorque(
    /// The world.
    world: World,
    /// The body's entity (an og.RigidBody).
    entity: Entity,
    /// The torque in newton-metres.
    torque: Vector3,
) -> Result<Void> {
}

/// Give a dynamic body an angular impulse (N·m·s about each world axis; 2D uses z): its spin changes at once, as applyImpulse.
#[og::returns("Refused for an entity without an og.RigidBody, or a value that is not finite.")]
pub fn applyTorqueImpulse(
    /// The world.
    world: World,
    /// The body's entity (an og.RigidBody).
    entity: Entity,
    /// The angular impulse in newton-metre-seconds.
    torque: Vector3,
) -> Result<Void> {
}

/// Register (or replace) the geometry a convex or triangle-mesh Collider names by its mesh handle. Loaded glTF geometries are registered under their own handles already; meshes are assets, not world state: world.snapshot carries a mesh, convex-hull or height-field collider by its handle and scale, not its triangles, and world.restore rebuilds the collider from the geometry registered then (so load or register it before restoring; a save naming one that is not is refused).
#[og::returns("Refused for an empty, non-finite or out-of-range mesh.")]
pub fn setMesh(
    /// The world.
    world: World,
    /// The handle colliders name in Collider.mesh.
    mesh: Geometry,
    /// Positions and triangles.
    desc: MeshDesc,
) -> Result<Void> {
}

/// A wheel of an og.Vehicle as the last step left it, for drawing.
pub struct WheelPose {
    /// The wheel's centre in world space.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation (steering and spin) in world space.
    pub quaternion: Quaternion,
    /// Actual yaw about chassis-local +Y without wheel spin, for hubs and brake calipers. Zero in 2D.
    #[og::unit(rad)]
    pub steering: f32,
    /// Whether it touches the ground.
    pub contact: bool,
    /// Regularised combined slip in either profile: zero gripping, towards one sliding; zero airborne.
    #[og::min(0)]
    #[og::max(1)]
    pub slip: f32,
    /// How fast the tyre's contact moves sideways over the ground (along its axle; 0 in the air and in 2D): a slide's speed, for the squeal's pitch or a skid mark's darkness.
    #[og::unit(mps)]
    pub sideSpeed: f32,
    /// The wheel's og.VehicleWheel entity; 0 for a vehicle's implicit wheels.
    pub entity: Entity,
    /// Rest length minus current suspension length in metres; negative at droop.
    #[og::unit(m)]
    pub suspensionCompression: f32,
    /// Normal load in newtons; zero airborne.
    pub load: f32,
    /// Contact point in world space; zero airborne.
    pub contactPoint: Vector3,
    /// Ground normal in world space; zero airborne.
    pub contactNormal: Vector3,
    /// Ground collider entity; zero airborne.
    pub groundEntity: Entity,
    /// Wheel angular speed in rad/s, positive forwards in either profile.
    pub angularVelocity: f32,
    /// How deep it has pressed the soft ground under it (TerrainSoftDesc); 0 on hard ground and in 2D.
    #[og::unit(m)]
    pub sunk: f32,
}

/// The collider fitted along a ragdoll bone.
pub enum RagdollBoneShape {
    /// Capsule along the bone axis.
    capsule,
    /// Box along the bone axis.
    r#box,
    /// Sphere at the bone's midpoint.
    sphere,
}

/// A ragdoll joint's angular degrees of freedom.
pub enum RagdollJointKind {
    /// Swing cone and twist about twistAxis.
    coneTwist,
    /// One angular degree of freedom about hingeAxis.
    hinge,
}

/// A rest-pose bone: a shaped collider along axis for length, with explicit mass and joint constraints.
#[og::desc]
pub struct RagdollBoneDesc {
    /// The parent bone's index (it must come earlier); -1 for the root.
    #[og::default(-1)]
    pub parent: i32,
    /// The bone's rest position relative to the entity.
    #[og::unit(m)]
    pub position: Vector3,
    /// The bone's rest rotation relative to the entity; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// How long the bone is (to its child).
    #[og::default(0.25)]
    #[og::unit(m)]
    pub length: f32,
    /// The direction the bone points in its own frame (towards its child).
    #[og::default(0, 1, 0)]
    pub axis: Vector3,
    /// The skeleton joint (its index in the skin) the bone stands for, so the model is drawn with it; -1 for none.
    #[og::default(-1)]
    pub joint: i32,
    /// Per-bone mass in kg; zero disables the override and uses Ragdoll.mass distributed by length.
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// How thick the bone is: half its width. Zero takes Ragdoll.thickness times its length, too thin for a trunk of several short bones.
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Collider shape along the bone.
    pub shape: RagdollBoneShape,
    /// Cone/twist about twistAxis, or hinge about hingeAxis. In 2D all joints rotate about Z.
    pub jointKind: RagdollJointKind,
    /// Cone's twist axis in the bone's rest-local frame. Zero uses the collider axis.
    pub twistAxis: Vector3,
    /// Hinge axis in the bone's rest-local frame; required for a hinge.
    pub hingeAxis: Vector3,
    /// Cone half-angle; zero leaves swing unrestricted. Ignored for hinges and in 2D.
    #[og::min(0)]
    #[og::unit(rad)]
    pub swing: f32,
    /// Least twist or hinge angle from rest; both bounds zero leave rotation about this axis unrestricted.
    #[og::unit(rad)]
    pub twistMin: f32,
    /// Greatest twist or hinge angle from rest; both bounds zero leave rotation about this axis unrestricted.
    #[og::unit(rad)]
    pub twistMax: f32,
}

/// The bones of a ragdoll, parents first, for og.physics.setRagdollRig; og.physics.ragdollRigFromSkeleton makes one from a model's skeleton.
#[og::desc]
pub struct RagdollRigDesc {
    /// Skin whose joint indices the bones use. Match og.Skeleton.skin.
    pub skin: u32,
    /// The bones.
    pub bones: List<RagdollBoneDesc>,
    /// The skeleton the bones' joints belong to (0: none): the entity's posed model is drawn blended towards the bones by og.Ragdoll.blend.
    pub skeleton: SkeletonAsset,
}

/// A ragdoll bone's pose as the last step left it (blended with the animation by og.Ragdoll.weight).
pub struct BonePose {
    /// The bone's position in world space.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation in world space.
    pub quaternion: Quaternion,
}

/// An og.Rope's points after the last step, from its entity to its end (empty before its first step). The engine draws visible ropes itself; this is for game logic and custom drawing.
#[og::returns("Refused for an entity without an og.Rope.")]
pub fn ropePoints(
    /// The world.
    world: World,
    /// The rope's entity.
    entity: Entity,
) -> Result<List<Vector3>> {
}

/// An og.Garment's simulation points after the last step, in the world. Without a proxy, seams share a point in first-use order. Generated wear and imported cloth with positive proxySpacing return coarse points, not draw vertices. Visual mode returns skin targets, never GPU readback.
#[og::returns(
    "Refused for an entity without an og.Garment, or one not simulated yet (it needs og.Model, og.Skeleton and a loaded og.load.animation of the model)."
)]
pub fn garmentPoints(
    /// The world.
    world: World,
    /// The garment's entity.
    entity: Entity,
) -> Result<List<Vector3>> {
}

/// An og.Cloth's points after the last step, row by row (`columns` per row, rows downwards from the top edge).
#[og::returns("Refused for an entity without an og.Cloth.")]
pub fn clothPoints(
    /// The world.
    world: World,
    /// The cloth's entity.
    entity: Entity,
) -> Result<List<Vector3>> {
}

/// An og.SoftBody's surface after the last step.
pub struct SoftBodyPoints {
    /// Its points, in world space.
    pub points: List<Vector3>,
    /// Its triangles, three indices into `points` each, wound outwards (2D: a fan over the ring).
    pub indices: List<u32>,
}

/// An og.SoftBody's points and the triangles of its surface after the last step (none before its first step). The engine draws visible soft bodies itself; this is for game logic (where it touches, how squashed it is) and custom drawing.
#[og::returns("Refused for an entity without an og.SoftBody.")]
pub fn softBodyPoints(
    /// The world.
    world: World,
    /// The soft body's entity.
    entity: Entity,
) -> Result<SoftBodyPoints> {
}

/// Whether any particle centre is strictly inside a world-space XY rectangle after the last step. Stops at the first match without copying particles.
#[og::returns("Refused for an invalid rectangle or a missing or unstepped Fluid2D.")]
pub fn fluidOverlaps(
    /// The world.
    world: World,
    /// The fluid's entity.
    entity: Entity,
    /// Lower bounds.
    min: Vector2,
    /// Upper bounds.
    max: Vector2,
) -> Result<bool> {
}

/// An og.Fluid2D's particle positions after the last step, in world space.
#[og::returns("Refused for an entity without an og.Fluid2D.")]
pub fn fluidParticles(
    /// The world.
    world: World,
    /// The fluid's entity.
    entity: Entity,
) -> Result<List<Vector2>> {
}

/// An og.Fluid3D's particle positions after the last step, in world space (emitted particles last, in the order they appeared).
#[og::returns("Refused for an entity without an og.Fluid3D.")]
pub fn fluid3dParticles(
    /// The world.
    world: World,
    /// The fluid's entity.
    entity: Entity,
) -> Result<List<Vector3>> {
}

/// An og.Vehicle's wheels after the last step. Implicit wheels run front to rear, +X then −X on each axle in 3D. Explicit og.VehicleWheel children are in entity order.
#[og::returns("Refused for an entity without a vehicle.")]
pub fn vehicleWheels(
    /// The world.
    world: World,
    /// The vehicle's entity.
    entity: Entity,
) -> Result<List<WheelPose>> {
}

/// How deep an entity stands in soft ground (TerrainSoftDesc) after the last step, in metres: an og.Vehicle's deepest wheel, an og.CharacterController's last print, a body's own mark. For grip, drag and slower steps.
#[og::returns("0 on hard ground.")]
pub fn sunk(
    /// The world.
    world: World,
    /// The entity.
    entity: Entity,
) -> Result<f32> {
}

/// How deep the soft ground at a point on its surface is pressed after the last step, in metres: whether something came this way.
#[og::returns("0 where nothing pressed it.")]
pub fn pressed(
    /// The world.
    world: World,
    /// The point, in world space, within 0.75 m of the ground's surface.
    point: Vector3,
) -> Result<f32> {
}

/// A track that something left in soft ground before now: a line on the ground, and what bore on it.
#[og::desc]
pub struct GroundTrackDesc {
    /// The line its middle ran along, on the ground's surface, in the order it went (two or more).
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// How wide it bore on the ground: a car's tyre 0.2 to 0.3.
    #[og::default(0.25)]
    #[og::min(0.01)]
    #[og::max(20)]
    #[og::unit(m)]
    pub width: f32,
    /// What it bore with: a wheel of a car about 3500, of a truck 20000.
    #[og::default(3500)]
    #[og::min(0)]
    #[og::unit(newton)]
    pub load: f32,
}

/// Lay a tyre's track in soft ground (TerrainSoftDesc), as if a wheel had rolled along it: the ruts of whoever drove the road before the game began. The next step presses it as it presses a wheel's, so it is as deep as its ground gives there, a second one over it goes deeper, and it takes its place among the world's 16384 marks, about one every 4 m of it. Hard ground takes none. A track laid before `ground` has its og.Collider waits for it and is saved with the world; what of it lies past that ground's edge is not laid, so where each tile of a terrain is an entity, lay a road's track on each as it is mounted for the first time (its marks outlast it).
#[og::returns("Refused for fewer than two points or one that is not finite.")]
pub fn layTrack(
    /// The world.
    world: World,
    /// The ground: the entity with the og.Terrain, solid.
    ground: Entity,
    /// The track.
    track: GroundTrackDesc,
) -> Result<Void> {
}

/// Skin selection for a rest-pose ragdoll.
#[og::desc]
pub struct RagdollSkinDesc {
    /// Match og.Skeleton.skin. Defaults to the first skin.
    pub skin: u32,
}

/// Build a rest-pose rig from explicitly selected joints, parents first. Each bone goes to its first selected child; the last of a chain goes on for 0.6 of its parent's length, and a person's foot to its toes or, with none, ahead. Measurable humanoid joints use the animation rig's limits. Other joints start with swing 0.9 and twist from -0.9 to 0.9 radians. Edit each bone before setRagdollRig; zero swing and two zero twist bounds leave the joint unrestricted.
#[og::returns("Refused for a skeleton that is not loaded or has no skin.")]
pub fn ragdollRigFromSkeleton(
    /// The world.
    world: World,
    /// The skeleton.
    skeleton: SkeletonAsset,
    /// Explicit nonempty whitelist of skin joint indices.
    bones: List<u32>,
    /// Which skin owns the selected joints.
    desc: RagdollSkinDesc,
) -> Result<RagdollRigDesc> {
}

/// Give an entity with an og.Ragdoll its bones (and, from og.physics.ragdollRigFromSkeleton, the skeleton they stand for: its og.Model is then drawn blended from the animation towards the bones by og.Ragdoll.blend). While weight is 0 the bones follow the rig's rest pose at the entity. Rigs are assets, not world state: kept by the engine and given again to a reloaded world.
#[og::returns("Refused for an empty rig or a parent that does not come before its child.")]
pub fn setRagdollRig(
    /// The world.
    world: World,
    /// The ragdoll's entity.
    entity: Entity,
    /// The bones, parents first.
    desc: RagdollRigDesc,
) -> Result<Void> {
}

/// An og.Ragdoll's bones after the last step, in rig order (empty before its first step).
#[og::returns("Refused for an entity without a ragdoll.")]
pub fn ragdollPose(
    /// The world.
    world: World,
    /// The ragdoll's entity.
    entity: Entity,
) -> Result<List<BonePose>> {
}

/// Apply a world-space impulse at a world-space point to one dynamic ragdoll bone.
#[og::returns("Refused for an absent or non-dynamic bone or nonfinite input.")]
pub fn applyRagdollImpulse(
    /// The world.
    world: World,
    /// The ragdoll owner.
    entity: Entity,
    /// The bone in rig order.
    boneIndex: u32,
    /// Impulse in N*s.
    impulse: Vector3,
    /// World-space application point.
    point: Vector3,
) -> Result<Void> {
}

/// One phase of the last physics step, for og.physics.stats.
pub struct PhysicsPhase {
    /// The phase: gather, sync, joints, ragdolls, water, rapier, readout, controllers, soft, fluids, fluids3d or writeBack.
    pub name: String,
    /// Wall-clock time it took (0 where the host has no clock); never world state.
    #[og::unit(ms)]
    pub ms: f64,
    /// Whether any of its work ran on the lanes pool: rapier's stages when the step went to the pool, the other phases when they split by bodies, contact pairs, ragdolls, soft bodies or particles.
    pub split: bool,
}

/// What the last physics step cost, phase by phase, and where it ran: for finding where physics time goes. Timings are wall clock and vary run to run; the simulation never reads them.
pub struct PhysicsStats {
    /// The tick the step ran (0 before the first).
    pub tick: f64,
    /// The rapier bodies it stepped (with ragdoll bones and vehicle wheels).
    pub bodies: u32,
    /// The lanes pool's threads at the time (1: lanes off or single-threaded).
    pub threads: u32,
    /// Whether the whole step ran on the lanes pool (from a number of bodies per thread count), where rapier splits its broad phase, narrow phase and solver.
    pub pool: bool,
    /// Wall-clock time of the whole og.physics system, gather to write-back.
    #[og::unit(ms)]
    pub ms: f64,
    /// Every phase, in the order they run.
    pub phases: List<PhysicsPhase>,
}

/// What the last physics step cost: each phase's time and whether it ran on the lanes pool. All zero before the first step.
#[og::returns("Refused for an engine without physics.")]
pub fn stats(
    /// The world.
    world: World,
) -> Result<PhysicsStats> {
}
