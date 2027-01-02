//! Rigid bodies over rapier (rapier3d in the 3D profile, rapier2d in 2D, both with enhanced determinism): game code owns the components, the engine's og.physics system steps them after the game's systems and writes the dynamic bodies back.
//! The profile is 2D in a `form "2d"` project. In 2D, bodies move in the xy plane and rotate about z; a transform keeps its z. A collider without a RigidBody is static at its transform.
//! The rapier world persists between ticks and is world state: snapshots, restore and the world hash cover the whole simulation. Events sent in tick N are read in tick N + 1.
#![og::module(
    physics,
    split(physics),
    core(
        RigidBody,
        Collider,
        Velocity,
        CharacterController,
        Vehicle,
        ColliderShape
    )
)]

/// The most hits og.physics.castRayAll returns.
pub const MAX_RAYCAST_HITS: u32 = 256;

/// RigidBody.lock bit: no translation along x.
pub const LOCK_TRANSLATION_X: u32 = 1;

/// RigidBody.lock bit: no translation along y.
pub const LOCK_TRANSLATION_Y: u32 = 2;

/// RigidBody.lock bit: no translation along z.
pub const LOCK_TRANSLATION_Z: u32 = 4;

/// RigidBody.lock bit: no rotation about x.
pub const LOCK_ROTATION_X: u32 = 8;

/// RigidBody.lock bit: no rotation about y.
pub const LOCK_ROTATION_Y: u32 = 16;

/// RigidBody.lock bit: no rotation about z (the 2D profile's only rotation).
pub const LOCK_ROTATION_Z: u32 = 32;

/// Physics.profile: rapier2d, bodies in the xy plane rotating about z.
pub const PROFILE_2D: u32 = 2;

/// Physics.profile: rapier3d.
pub const PROFILE_3D: u32 = 3;

/// A body's simulation mode. Fixed has Rapier's meaning; kinematic is the engine's combined Velocity/Transform contract.
pub enum RigidBodyType {
    /// Moved by the solver; Transform and Velocity are written back every tick.
    dynamic,
    /// Not moved by the solver; collides with dynamic bodies.
    fixed,
    /// Velocity moves it each tick; a Transform write teleports it first. Without Velocity it stays at Transform. It pushes dynamic bodies and carries controllers. Transform is not a next-position target from which velocity is inferred.
    kinematic,
}

/// A RigidBodyType field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = RigidBodyType)]
pub struct RigidBodyType;

/// A body the physics step simulates. It needs an og.Transform and usually has an og.Collider; a dynamic body without an og.Velocity gets one.
/// Changing a RigidBody, a Collider or Transform.scale rebuilds the body (it loses its contacts' warm starts); a Transform or Velocity that game code changed moves it (a teleport).
#[og::aliases(
    "physics body, Rigidbody, RigidBody3D, dynamic body, kinematic body, continuous collision detection, bullet passes through a wall, tunneling"
)]
#[og::component]
pub struct RigidBody {
    /// dynamic is simulated, fixed is not moved by the solver, kinematic follows Velocity and Transform writes.
    #[og::label("Kind")]
    pub kind: RigidBodyType,
    /// Mass; 0 derives it from the collider's density and volume.
    #[og::min(0)]
    #[og::unit(kg)]
    #[og::tunable]
    pub mass: f32,
    /// How fast linear velocity decays (0: none).
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub linearDamping: f32,
    /// How fast angular velocity decays (0: none).
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub angularDamping: f32,
    /// Multiplies Physics.gravity for this body: 0 floats, 1 is normal.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Locked axes, a sum of the LOCK_* bits: 1, 2, 4 no translation along x, y, z; 8, 16, 32 no rotation about x, y, z (2D uses 1, 2 and 32).
    #[og::min(0)]
    #[og::max(63)]
    pub lock: u32,
    /// Meets what it would otherwise pass through within a tick. Set it on what moves fast, dynamic or kinematic: a bullet, a thrown ball, a swung bat; of two that meet it is enough that one has it. Without it a fast dynamic body is still stopped by static colliders, and passes moving bodies thinner than the way it goes in a tick; a kinematic body passes them too. A body that turns more than a quarter turn in a tick can still miss: raise Physics.substeps. In a pile where every body has it, physics costs 10 to 20 percent more in 3D and 25 to 40 percent more in 2D.
    pub ccd: bool,
    /// Moves the centre of mass from where the collider puts it (its shape's centre), in the entity's own frame and scaled by og.Transform.scale like Collider.offset; the inertia stays the shape's. Needs an og.Collider.
    #[og::unit(m)]
    #[og::tunable]
    pub centerOfMass: Vector3,
    /// Principal moments about the body's local axes in kg m², independent of scale. Zero vector uses collider inertia. Otherwise supply positive x, y, z (2D uses only z).
    pub inertia: Vector3,
    /// On a kinematic body without a character controller, move to the target in one tick, pushing dynamic bodies. Overrides Velocity until cleared. Writing Transform still teleports.
    pub useTarget: bool,
    /// World position to reach this tick when useTarget is true.
    #[og::worldspace(world)]
    #[og::unit(m)]
    pub targetPosition: Vector3,
    /// World rotation to reach this tick, along the shortest arc.
    pub targetQuaternion: Quaternion,
    /// How fast the air carries the body (0: not at all): its velocity closes on the air's where it is, og.Wind and every og.WindMotor reaching it. In still air it slows the body like linearDamping.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub airDrag: f32,
    /// Whether the body may sleep when Physics.sleepTicks is set. A body sleeps only with every dynamic body it touches, so false keeps it and what touches it awake (a player's ball, a body game code moves every tick).
    #[og::default(true)]
    pub canSleep: bool,
    /// Written: true while the body sleeps (Physics.sleepTicks). Write false to wake it; physics then writes it back as the body is.
    pub sleeping: bool,
    /// Dominance group (-127..=127): a body in a higher group treats bodies in lower groups as having zero mass during contact resolution.
    #[og::min(-127)]
    #[og::max(127)]
    #[og::tunable]
    pub dominance: i32,
    /// Whether this body participates in simulation and collision.
    #[og::default(true)]
    pub enabled: bool,
    /// Enable gyroscopic torque (Dzhanibekov effect / spinning-top stability, 3D only).
    #[og::default(true)]
    pub gyroscopic: bool,
    /// Extra solver iterations applied to islands containing this body.
    #[og::min(0)]
    #[og::max(32)]
    pub additionalSolverIterations: u32,
}

/// What a collider is shaped as: Collider.shape and ShapeDesc.shape.
pub enum ColliderShape {
    /// A box of `size` (both profiles).
    r#box,
    /// A sphere of `radius` (a circle in 2D).
    sphere,
    /// A capsule along y of `radius`, with `height` between the cap centres (both profiles).
    capsule,
    /// A cylinder along y of `radius` and `height` (3D only).
    cylinder,
    /// The convex hull of the vertices of `mesh` (3D), or of their xy (a convex polygon, 2D).
    convex,
    /// The triangles of `mesh` (for static and kinematic bodies); in 2D the outline of their xy (the edges no two triangles share) as a hollow polyline, which stops what comes from outside.
    trimesh,
    /// The height field registered as `mesh`, centred on the entity (3D grid or 2D profile). An og.Terrain brings its own; write one for another friction, layers or mask, `mesh` its TerrainInfo.geometry.
    heightfield,
    /// A rhombus whose diagonals are size.x (along x) and size.y (along y), an isometric tile's diamond; in 3D a prism size.z deep (both profiles).
    diamond,
    /// A pointy-top hexagon in the box size.x by size.y, corners at the top and bottom middles and a quarter down each side, a hex tile's (turn it a quarter about z for a flat-top one); in 3D a prism size.z deep (both profiles).
    hexagon,
    /// A cone along y of base `radius` and `height` (3D only).
    cone,
    /// An open or multi-segment polyline from `mesh` (both profiles).
    polyline,
    /// A cooked glTF primitive's `extras.ogCapsules`: an array of [ax, ay, az, bx, by, bz, radius] in local metres. Set mesh to that primitive's geometry. Works with instances; the endpoints scale per axis and radius by the largest absolute scale (3D only).
    capsules,
    /// The filled cells of the grid `mesh` (og.voxels.create), its low corner at the entity: static ground, on an entity without a RigidBody of its own or above it (both profiles).
    voxels,
}

/// A ColliderShape field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ColliderShape)]
pub struct ColliderShape;

/// How two colliders' friction or restitution coefficients combine.
pub enum CombineRule {
    /// Arithmetic mean of both colliders.
    average,
    /// Minimum of both colliders.
    min,
    /// Product of both colliders.
    multiply,
    /// Maximum of both colliders.
    max,
}

/// A CombineRule field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = CombineRule)]
pub struct CombineRule;

/// The shape an entity collides with, attached to its RigidBody (or, without one, a static collider at its Transform). Sizes are scaled by og.Transform.scale.
/// A Collider without a RigidBody whose og.Parent chain reaches one is part of the nearest such body (a compound), placed relative to it; its density adds to the body's mass, and its friction, restitution, layers and sensor flag are its own. Events and queries name the collider's entity; RaycastHit.body and PointProjection.body name the body. A controller's body takes no children.
#[og::aliases(
    "trigger, sensor, hitbox, collision shape, Unity Collider isTrigger, Godot CollisionShape"
)]
#[og::component]
pub struct Collider {
    /// What it is shaped as: box, sphere (a circle in 2D), capsule, cylinder (3D), convex (the hull of `mesh`; a polygon in 2D), trimesh (the triangles of `mesh`; its outline in 2D), heightfield (`mesh` is a height field), diamond, hexagon, cone (3D), polyline, capsules (a cooked chain of segments) or voxels (`mesh` is a grid of cells).
    #[og::label("Shape")]
    pub shape: ColliderShape,
    /// Full extents of a box, as three.js BoxGeometry(width, height, depth).
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: Vector3,
    /// Radius of a sphere, circle, capsule, cylinder or cone.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// A capsule's distance between its cap centres (three.js CapsuleGeometry length); a cylinder's or cone's height.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// The geometry whose vertices a convex, triangle-mesh or polyline shape uses: a loaded glTF's geometry (registered automatically) or one given to og.physics.setMesh; for a heightfield shape, a terrain's height field (og.terrain.load's TerrainInfo.geometry); for voxels, og.voxels.create's grid.
    pub mesh: Geometry,
    /// Position of the shape relative to the entity.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Rotation of the shape relative to the entity.
    pub quaternion: Quaternion,
    /// Coulomb friction (0 is ice, 1 rubber); combined according to `frictionCombine`.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub friction: f32,
    /// Bounciness (0 no bounce, 1 elastic); combined according to `restitutionCombine`.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub restitution: f32,
    /// Density, used when RigidBody.mass is 0.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(kgPerM3)]
    #[og::tunable]
    pub density: f32,
    /// A sensor reports SensorEntered and SensorExited and pushes nothing; false is a solid.
    pub sensor: bool,
    /// The collision layers this collider is on, as bits; on none, nothing meets it and no query finds it.
    #[og::default(1)]
    pub layers: u32,
    /// The layers it collides with, as bits. Two colliders interact when each one's layers meet the other's mask.
    #[og::default(4294967295)]
    pub mask: u32,
    /// Rounding radius added around polygonal shapes (box, cylinder, cone, convex, diamond, hexagon); 0 is sharp.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub roundRadius: f32,
    /// How far off its shape contacts hold the collider; two colliders' skins add up. 0, the default, is touching. Give it to a trimesh that thin or small bodies (cards, plates, coins, debris) are pressed through: 0.005 on the mesh stops nine in ten of them and costs nothing, where the same on the small bodies does little. It leaves a gap that wide, which drawing the mesh that much higher hides. Only contacts between rigid bodies have it: queries, characters, soft bodies, ropes and fluids meet the shape itself.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub contactSkin: f32,
    /// How friction combines with another collider: average, min, multiply or max.
    pub frictionCombine: CombineRule,
    /// How restitution combines with another collider: average, min, multiply or max.
    pub restitutionCombine: CombineRule,
    /// Solver layers (bits) for contact force resolution; 0 inherits `layers`.
    pub solverLayers: u32,
    /// Solver mask (bits) for contact force resolution; 0 inherits `mask`.
    pub solverMask: u32,
    /// Whether this collider is active in collision detection and queries.
    #[og::default(true)]
    pub enabled: bool,
    /// Stands the shape at each of this set's instances of `instanceKind` instead of once, each moved, turned and scaled by its instance in the entity's frame (a wood's trunks, a field's rocks): one fixed collider for them all. For a static collider (no RigidBody, or a fixed one). None: the shape once.
    pub instances: InstanceSet,
    /// The kind of `instances` that collides.
    #[og::max(65535)]
    pub instanceKind: u32,
    /// Optional game-defined surface material tag (0 = default; a terrain's layers can each name their own, TerrainLayerDesc.surfaceTag), propagated onto RaycastHit, ShapeCastHit, PointProjection, CollisionStarted, HitEvent and SurfaceContact.
    pub surfaceTag: u32,
}

/// Inertial reference frame: binds an entity (such as an airborne CharacterController or dynamic RigidBody) to a moving/rotating frame entity (ship, train, elevator) so it inherits the frame's rigid motion each physics tick without drifting off.
#[og::aliases("moving ship, train deck, inertial frame, local physics frame, spaceship interior")]
#[og::component]
pub struct LocalFrame {
    /// Reference frame entity (moving kinematic/dynamic body or platform); 0 disables.
    pub frame: Entity,
    /// Carry position and linear/tangential velocity with the frame (default true).
    #[og::default(true)]
    pub inheritVelocity: bool,
    /// Rotate orientation with the frame's rotation delta (default true).
    #[og::default(true)]
    pub inheritRotation: bool,
}

/// How an og.ForceField accelerates.
pub enum ForceFieldKind {
    /// Along its `direction`: an updraft, a jump pad, a low-gravity room (up, against gravity).
    directional,
    /// Away from the entity, or towards it with a negative `strength`: a gravity well, a magnet, a blast.
    radial,
    /// Around its `direction` through the entity, counter-clockwise seen against it (from above for the default): a whirlpool, a tornado.
    vortex,
}

/// A ForceFieldKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ForceFieldKind)]
pub struct ForceFieldKind;

/// An acceleration on what is inside the og.Volume on its entity (none: everywhere), whatever its mass, as gravity is. Dynamic bodies, ropes, cloths, garments, soft bodies and fluids take it; a character controller takes its vertical part. The same on every run.
#[og::aliases(
    "gravity zone, low gravity room, gravity well, pull objects towards a point, attract or repel bodies, updraft, jump pad, tractor beam, anti-gravity area, whirlpool"
)]
#[og::component]
pub struct ForceField {
    /// How it accelerates.
    pub kind: ForceFieldKind,
    /// A directional field's direction and a vortex's axis, in the entity's space (it turns with the entity); its length does not matter.
    #[og::default(0, 1, 0)]
    pub direction: Vector3,
    /// Its acceleration inside the volume, fading with the volume's `fade` past it. Negative reverses it: a radial field pulls in.
    #[og::default(10)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub strength: f32,
    /// Whether it acts.
    #[og::default(true)]
    pub enabled: bool,
}

/// Linear and angular velocity, in world space (for a body under a parent too: physics steps every body in the world's frame and writes only its og.Transform back in its parent's). Written for dynamic bodies every tick (added to them by the step when missing); a kinematic body moves by it each tick (never added, never written). Set it to launch or stop a body; push one with og.physics.applyForce, applyImpulse, applyTorque or applyTorqueImpulse.
#[og::component]
pub struct Velocity {
    /// The linear velocity (2D uses x and y). The solver holds a dynamic body to 400 m/s.
    #[og::unit(mps)]
    #[og::tunable]
    pub linear: Vector3,
    /// The angular velocity about each axis (2D uses z). The solver holds a dynamic body to 45 degrees a step, 47 rad/s at 60 ticks a second, unless it is one sphere about its centre; for a wheel or barrel that rolls faster raise Physics.substeps, which raises this with it.
    #[og::unit(radps)]
    #[og::tunable]
    pub angular: Vector3,
}

/// The physics settings of the world. The profile is the project's; the same components serve both profiles.
#[og::resource]
pub struct Physics {
    /// PROFILE_2D (2: rapier2d, the xy plane, rotation about z) or PROFILE_3D (3: rapier3d), from project.ts. Setting the other one at run time makes the next step build that profile's simulation from the components; contacts, joints' warm starts, ropes, cloth, fluids and ragdoll bodies start again.
    #[og::default(3)]
    #[og::min(2)]
    #[og::max(3)]
    #[og::label("Profile")]
    pub profile: u32,
    /// The acceleration of every dynamic body, times its gravityScale; 2D uses x and y.
    #[og::default(0, -9.81, 0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub gravity: Vector3,
    /// Physics steps per tick, each of dt / substeps: more is stiffer stacks and less tunnelling, at more cost. Things of 1 to 2 cm need 4, with contactStiffness.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    #[og::tunable]
    pub substeps: u32,
    /// Solver iterations per step.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(32)]
    #[og::tunable]
    pub solverIterations: u32,
    /// How stiffly touching bodies are pushed apart: the frequency of the spring between them, twice this against a static or kinematic one. Raise it when tall stacks visibly sink into each other or a heavy body into a light one: they sink with one over its square, so at 45 less than half as deep, and nothing else need change. From 60 up raise solverIterations to 8 or more with it, or towers lean and thin bodies are pressed through meshes. Lower is softer, not springier: at 15 a tower of 20 metre boxes sinks 0.4 m. Bodies sink as deep whatever their size, which shows on small ones: of five 2 cm dice in a tower the top sinks by 29% of an edge, by 7% at 60 with 2 substeps and by 2% at 120 with 4, where 200 dice take 3.5 times as long to step. Raise substeps with it: at 120 with 1 such a tower falls.
    #[og::default(30)]
    #[og::min(10)]
    #[og::max(240)]
    #[og::unit(hz)]
    #[og::tunable]
    pub contactStiffness: f32,
    /// A dynamic body touching something, supported with at most 2 mm of overlap and slower than this before and after a step, loses its residual velocity (the same number in m/s and rad/s); 0 disables it.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(mps)]
    #[og::tunable]
    pub restSpeed: f32,
    /// Ticks in a row a dynamic body must stay slower than sleepSpeed before it sleeps, together with every dynamic body it touches (contacts and joints, transitively), and stays asleep until woken. BodySlept and BodyWoke report it. Counted in ticks and saved with the world; 0, the default, never sleeps.
    #[og::min(0)]
    #[og::max(3600)]
    #[og::tunable]
    pub sleepTicks: u32,
    /// The speed under which a body counts towards sleepTicks, before and after each step (the same number in m/s and rad/s).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(mps)]
    #[og::tunable]
    pub sleepSpeed: f32,
}

/// Two solid colliders started touching during the tick: for the rules of the game (og.SurfaceContact is for its sounds and particles). Read in the tick after, when og.Velocity already holds the solver's answer (the bodies parting): how hard they met is `impulse` and `relativeVelocity`, taken in the step itself.
#[og::event]
pub struct CollisionStarted {
    /// The entity with the lower id.
    pub a: Entity,
    /// The entity with the higher id.
    pub b: Entity,
    /// The deepest contact point in world space (z is 0 in 2D).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// The contact normal, from a towards b.
    pub normal: Vector3,
    /// The normal impulse the solver gave the pair in the step that made the contact (every substep, every contact point), in newton-seconds: b took `impulse` along `normal`, a the same against it. Its momentum answer to the hit, at least 0; heavier and faster hits give more.
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    pub impulse: f32,
    /// a's velocity relative to b at `point` as the step began, before the solver answered: each body's linear velocity plus its angular velocity crossed with the offset from its centre of mass (a static collider is still; z is 0 in 2D). Along `normal` it is the closing speed, positive while they approach.
    #[og::unit(mps)]
    pub relativeVelocity: Vector3,
    /// Surface material tag of entity `a` at `point`: its collider's, or on a terrain the layer's there (0 = default).
    pub surfaceTagA: u32,
    /// Surface material tag of entity `b` at `point`: its collider's, or on a terrain the layer's there (0 = default).
    pub surfaceTagB: u32,
}

/// Two solid colliders stopped touching, or one of them went away.
#[og::event]
pub struct CollisionEnded {
    /// The entity with the lower id.
    pub a: Entity,
    /// The entity with the higher id.
    pub b: Entity,
}

/// A collider started overlapping a sensor: something walked into a trigger area (a pressure plate, a pickup, a zone that starts a cutscene). A sensor is an og.Collider with `sensor` set; it reports overlaps and pushes nothing.
#[og::aliases(
    "trigger enter, OnTriggerEnter, Godot Area2D body_entered, Unreal OnComponentBeginOverlap, trigger volume, zone entered"
)]
#[og::event]
pub struct SensorEntered {
    /// The entity whose collider is the sensor.
    pub sensor: Entity,
    /// The entity that entered it.
    pub other: Entity,
}

/// A collider stopped overlapping a sensor, or one of them went away.
#[og::event]
pub struct SensorExited {
    /// The entity whose collider is the sensor.
    pub sensor: Entity,
    /// The entity that left it.
    pub other: Entity,
}

/// A joint broke during the tick: the solver's force or torque on it passed its breakForce or breakTorque. Sent in joint entity order; the joint's `broken` is set, and its bodies part.
#[og::event]
pub struct JointBroken {
    /// The og.Joint's entity.
    pub joint: Entity,
    /// Its first body.
    pub body: Entity,
    /// Its second body; 0 for the world.
    pub other: Entity,
    /// The force it carried when it broke.
    #[og::unit(newton)]
    pub force: f32,
    /// The torque about its anchor it carried when it broke.
    #[og::unit(newtonMetre)]
    pub torque: f32,
}

/// What a collider's contacts do beyond its og.Collider: a one-way platform, a conveyor belt, friction and restitution of its own, entities it passes through. Put it on the collider's entity (a static collider, a body, or a compound child). The solver reads a table of the hooks frozen at the start of the step, on its worker threads: hooks are data, not game callbacks, and run the same on both hosts and in every replay.
/// Rope, cloth, garment, soft-body and fluid points meet colliders as layer 1 with all layers accepted, in both collision and solver groups. They respect oneWay and surfaceVelocity on the collider (or its parent body), and ignore on either entity. They keep their own friction and bounce rules.
#[og::component]
pub struct ContactHook {
    /// A one-way surface: solid only to what is on this side of it, within 45° (world space; up for a platform jumped through from below). What came in from elsewhere passes until it is clear of it. Zero is off.
    pub oneWay: Vector3,
    /// The surface's own velocity along its contacts (world space): what lies on it is carried, as on a conveyor belt, a treadmill or a moving walkway. Zero is off.
    #[og::unit(mps)]
    #[og::tunable]
    pub surfaceVelocity: Vector3,
    /// Its contacts' friction, in place of the pair's mean; negative keeps the colliders' own.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub friction: f32,
    /// Its contacts' restitution, in place of the pair's mean; negative keeps the colliders' own.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub restitution: f32,
    /// Entities it never collides with: colliders or their bodies (a projectile and its shooter, a ghost and a door); 0s are skipped.
    pub ignore: List<Entity, 8>,
}

/// What a mover's underside prints.
pub enum GroundTreadPattern {
    /// Nothing: a runner, a hull, a sledge.
    smooth,
    /// Staggered blocks: an off-road tyre.
    lugs,
    /// Bars across the way: a tractor's tyre, a tank's track.
    bars,
    /// A boot: heel, waist and a sole with bars.
    sole,
}

/// A GroundTreadPattern field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = GroundTreadPattern)]
pub struct GroundTreadPattern;

/// What a mover prints in soft ground (TerrainSoftDesc), in place of the engine's own: an og.Vehicle's wheels lugs as wide as the wheel, an og.CharacterController's feet boots (where an og.FootLock or og.Gait puts them down, else at its strides), a body what it touches the ground with, smooth. Put it on the body, or on an og.VehicleWheel for that wheel alone.
#[og::component]
pub struct GroundTread {
    /// Its pattern.
    pub pattern: GroundTreadPattern,
    /// How wide it bears on the ground; 0: as the mover is.
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// How long it bears along the way it faces; 0: as the mover is.
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub length: f32,
    /// From one bar to the next.
    #[og::default(0.09)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::unit(m)]
    #[og::tunable]
    pub pitch: f32,
    /// How deep it is cut.
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.2)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
}

/// A body fell asleep during the tick (Physics.sleepTicks), with every dynamic body it touches; sent in entity order. Stop a rolling sound, settle a pile's debris.
#[og::event]
pub struct BodySlept {
    /// The body's entity.
    pub entity: Entity,
}

/// A sleeping body woke during the tick: something touched, pushed or moved it, game code wrote to it, or sleep was turned off; sent in entity order.
#[og::event]
pub struct BodyWoke {
    /// The body's entity.
    pub entity: Entity,
}

/// One pair in contact at the end of a step, sent every tick for every touching pair: how a game asks what is touching what right now.
#[og::event]
pub struct Contact {
    /// The entity with the lower id.
    pub a: Entity,
    /// The entity with the higher id.
    pub b: Entity,
    /// 0 for two solids; an overlap with a sensor otherwise: 1 a is the sensor, 2 b is, 3 both are.
    pub sensor: u32,
}

/// How a joint holds its two bodies: Joint.kind.
pub enum JointType {
    /// The two bodies move as one.
    fixed,
    /// A hinge about `axis` (2D: about z), with optional limits and a motor.
    revolute,
    /// A slider along `axis`, with optional limits and a motor.
    prismatic,
    /// A damped spring pulling the anchors to `restLength` apart.
    spring,
    /// A rope: the anchors stay at most `length` apart, free inside it.
    rope,
    /// A ball and socket (3D; the 2D profile treats it as a hinge).
    ball,
    /// A 6-DOF generic joint whose locked axes are `lockAxes`; an og.JointAxes gives each free one its own limits and motor.
    generic,
}

/// A JointType field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = JointType)]
pub struct JointType;

/// What drives a joint: Joint.motor.
pub enum JointMotor {
    /// No motor.
    none,
    /// Drive towards `motorTarget` speed (rad/s or m/s).
    velocity,
    /// Spring towards `motorTarget` angle or position (a servo).
    position,
}

/// A JointMotor field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = JointMotor)]
pub struct JointMotor;

/// How a joint motor interprets stiffness and damping: Joint.motorModel.
pub enum JointMotorModel {
    /// Stiffness and damping act as acceleration (mass-independent).
    acceleration,
    /// Stiffness and damping act as force or torque (N/m or N·m/rad).
    force,
}

/// A JointMotorModel field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = JointMotorModel)]
pub struct JointMotorModel;

/// A joint between two bodies (or a body and a point of the world). The component may sit on one of the bodies (`body` 0) or on an entity of its own, so one body can have several joints. Anchors are in each body's frame (rotated and moved with it, not scaled); without `other` the second anchor is a world point. A joint whose bodies are not both `og.RigidBody` entities does nothing until they are.
#[og::component]
pub struct Joint {
    /// fixed, revolute (a hinge), prismatic (a slider), spring, rope, ball or generic (6-DOF).
    #[og::label("Kind")]
    pub kind: JointType,
    /// The first body; 0 is this entity.
    pub body: Entity,
    /// The second body; 0 joins the first one to the world at `otherAnchor`.
    pub other: Entity,
    /// Where the joint sits on the first body, in its frame.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub anchor: Vector3,
    /// Where it sits on the second body, in its frame (a world point without `other`).
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub otherAnchor: Vector3,
    /// The hinge or slide axis in the first body's frame (a hinge in 2D turns about z).
    #[og::default(1, 0, 0)]
    pub axis: Vector3,
    /// Whether `min`..`max` bound the hinge angle (rad), the slide (m) or a ball joint's swing/twist.
    pub limits: bool,
    /// The lower limit: radians for a hinge, metres for a slider.
    pub min: f32,
    /// The upper limit.
    pub max: f32,
    /// none, velocity (drive at motorTarget speed) or position (spring to motorTarget).
    pub motor: JointMotor,
    /// The motor's target speed (rad/s, m/s) or angle or position (rad, m).
    #[og::tunable]
    pub motorTarget: f32,
    /// A position motor's stiffness; a velocity motor's strength.
    #[og::default(50)]
    #[og::min(0)]
    #[og::tunable]
    pub motorStiffness: f32,
    /// A position motor's damping.
    #[og::default(5)]
    #[og::min(0)]
    #[og::tunable]
    pub motorDamping: f32,
    /// The most force (or torque) the motor applies; 0 is unbounded.
    #[og::min(0)]
    #[og::tunable]
    pub motorMaxForce: f32,
    /// A spring's rest length.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub restLength: f32,
    /// A spring's stiffness (N/m).
    #[og::default(40)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// A spring's damping (N·s/m).
    #[og::default(2)]
    #[og::min(0)]
    #[og::tunable]
    pub damping: f32,
    /// A rope's longest distance between the anchors.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub length: f32,
    /// Whether the two bodies still collide with each other.
    pub collide: bool,
    /// Written: the hinge angle (rad) or the slide (m) after the step; the anchors' distance for springs and ropes.
    #[og::readonly]
    pub value: f32,
    /// The force the joint holds before it breaks (JointBroken, `broken`): the solver's load on it through the step. 0 never breaks.
    #[og::min(0)]
    #[og::unit(newton)]
    #[og::tunable]
    pub breakForce: f32,
    /// The torque about its anchor it holds before it breaks, as breakForce (a shelf bracket, a cantilevered beam); 0 never breaks.
    #[og::min(0)]
    #[og::unit(newtonMetre)]
    #[og::tunable]
    pub breakTorque: f32,
    /// Written: true once the joint broke; a broken joint holds nothing. Write false to mend it, rebuilt where its bodies are now.
    pub broken: bool,
    /// Locked axes for a `generic` joint, using the same LOCK_* bits as RigidBody.lock.
    #[og::min(0)]
    #[og::max(63)]
    pub lockAxes: u32,
    /// How motor stiffness and damping are interpreted: acceleration (mass-independent) or force.
    pub motorModel: JointMotorModel,
    /// Use reduced-coordinate multibody articulation solver (prevents stretching on high-mass-ratio chains/mechs). No load breaks such a joint (`breakForce`, `breakTorque`); writing `broken` does.
    pub multibody: bool,
    /// The og.Joint entity this hinge or slider moves with, as gears, a rack, a belt or a screw do: its turn or slide stays `ratio` times that one's, counted from where the two stood, and a load, limit or motor on either acts on both. Both are `multibody` and share one `other`, or hang from bodies that `multibody` joints join; make that a body (a fixed frame), as all joints to the world are solved as one. Once the followed joint breaks or goes, this one moves freely; 0 moves by itself. Bound the driving motor with `motorMaxForce`: an unbounded one shakes a train that is stuck. A stuck train's og.Velocity keeps a small remainder, so tell it by `value`, which stays.
    pub follow: Entity,
    /// This joint's radians or metres for each of `follow`'s, below 0 the other way. A new ratio holds from where the two then stand.
    #[og::default(1)]
    pub ratio: f32,
}

/// Limits and motors of a `generic` Joint's free axes, each its own, on the joint's entity: a wheel that rides a spring along one axis and spins about another, a turret with a stop and a servo of its own for each turn. The joint's own `limits`, `min`, `max` and `motor` fields then count for nothing, but `motorModel` still does. The axes are the joint's: x along its `axis`, so with the default one they are those the first body had when the joint was made. Vectors hold one number for each axis; 2D reads x and y, and z of the angular ones. An axis has a motor where its stiffness or damping is above 0: stiffness pulls to the target, damping to the velocity, and both together drive along a moving target. In 3D, where more than one axis turns, each angle is read from the one rotation they share, so an axis is its own only while the others turn little: held at half a radian about two axes, each reads about 3% more.
#[og::component]
pub struct JointAxes {
    /// The axes with limits, a sum of the LOCK_* bits: 1, 2, 4 slides along x, y, z; 8, 16, 32 turns about x, y, z (2D uses 1, 2 and 32).
    #[og::min(0)]
    #[og::max(63)]
    pub limits: u32,
    /// The least each limited axis slides.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub min: Vector3,
    /// The most each limited axis slides.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub max: Vector3,
    /// The least each limited axis turns, no more than a full turn below `angularMax`.
    #[og::unit(rad)]
    pub angularMin: Vector3,
    /// The most each limited axis turns.
    #[og::unit(rad)]
    pub angularMax: Vector3,
    /// Where each sliding motor's stiffness pulls to.
    #[og::unit(m)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub target: Vector3,
    /// The speed each sliding motor's damping holds.
    #[og::unit(mps)]
    #[og::tunable]
    pub velocity: Vector3,
    /// Each sliding motor's pull to `target`, in what the joint's `motorModel` says.
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: Vector3,
    /// Each sliding motor's pull to `velocity`.
    #[og::min(0)]
    #[og::tunable]
    pub damping: Vector3,
    /// The most force each sliding motor applies; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(newton)]
    #[og::tunable]
    pub maxForce: Vector3,
    /// The angle each turning motor's stiffness pulls to.
    #[og::unit(rad)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub angularTarget: Vector3,
    /// The speed each turning motor's damping holds.
    #[og::unit(radps)]
    #[og::tunable]
    pub angularVelocity: Vector3,
    /// Each turning motor's pull to `angularTarget`.
    #[og::min(0)]
    #[og::tunable]
    pub angularStiffness: Vector3,
    /// Each turning motor's pull to `angularVelocity`.
    #[og::min(0)]
    #[og::tunable]
    pub angularDamping: Vector3,
    /// The most torque each turning motor applies; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(newtonMetre)]
    #[og::tunable]
    pub maxTorque: Vector3,
    /// Written: how far the first body's anchor stands along each axis after the step.
    #[og::unit(m)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position: Vector3,
    /// Written: how far the first body is turned about each axis after the step.
    #[og::unit(rad)]
    #[og::readonly]
    pub angle: Vector3,
}
