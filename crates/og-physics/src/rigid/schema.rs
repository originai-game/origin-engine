//! The reflected types physics reads and writes. Every field here is what
//! the inspector, the probe, scene text and the TypeScript IDL show, so the
//! doc comments are the user-facing documentation.
//!
//! RigidBody.kind and Collider.shape store stable `u32` codes and reflect
//! public enum names (the `SHAPE_*` consts are those codes, for this
//! crate and the runtime). Other numeric codes are the `pub const`s below.

use og_core::glam::{Quat, Vec3};
use og_core::{List, Reflect};
use serde::{Deserialize, Serialize};

// ---- shared with the rest of the engine -------------------------------------

/// `og.Transform` (bodies are roots; collider sizes scale by its scale)
/// and `og.Parent` (ropes, cloths, fluids, water and ragdolls on child
/// entities sit at their world transform): og-ecs's, shared with every
/// other module.
pub use og_ecs::transform::{Parent, Transform, Velocity};

// ---- components ---------------------------------------------------------------

/// `RigidBody.kind`: moved by the solver; its Transform and Velocity are written back every tick.
pub const BODY_DYNAMIC: u32 = 0;
/// `RigidBody.kind`: never moves; collides with dynamic bodies.
pub const BODY_STATIC: u32 = 1;
/// `RigidBody.kind`: not moved by the solver. With an og.Velocity the step
/// moves it by it each tick and writes its Transform back; a Transform game
/// code writes moves it there first (a teleport). Without one it stays
/// where its Transform puts it.
pub const BODY_KINEMATIC: u32 = 2;

/// `RigidBody.lock` bits: no translation along x, y, z; no rotation about x, y, z.
pub const LOCK_TRANSLATION_X: u32 = 1;
pub const LOCK_TRANSLATION_Y: u32 = 2;
pub const LOCK_TRANSLATION_Z: u32 = 4;
pub const LOCK_ROTATION_X: u32 = 8;
pub const LOCK_ROTATION_Y: u32 = 16;
pub const LOCK_ROTATION_Z: u32 = 32;

/// A body the physics step simulates. Needs an `og.Transform`; usually has
/// an `og.Collider`. In the 2D profile the body moves in the xy plane and
/// rotates about z.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.RigidBody")]
pub struct RigidBody {
    /// dynamic (simulated), fixed (not moved by the solver), kinematic (Velocity each tick, Transform teleports).
    #[reflect(variants = ["dynamic", "fixed", "kinematic"], label = "Kind")]
    pub kind: u32,
    /// Mass in kilograms; 0 derives it from the collider's density and volume.
    #[reflect(min = 0, unit = "kg", tunable)]
    pub mass: f32,
    /// How fast linear velocity decays, per second (0 = none).
    #[reflect(name = "linearDamping", min = 0, max = 100, unit = "1/s", tunable)]
    pub linear_damping: f32,
    /// How fast angular velocity decays, per second (0 = none).
    #[reflect(name = "angularDamping", min = 0, max = 100, unit = "1/s", tunable)]
    pub angular_damping: f32,
    /// Multiplies og.Physics.gravity for this body (0 = floats, 1 = normal).
    #[reflect(name = "gravityScale", min = -10, max = 10, default = 1, tunable)]
    pub gravity_scale: f32,
    /// Locked axes, a sum of bits: 1/2/4 no translation along x/y/z, 8/16/32 no rotation about x/y/z (2D uses 1, 2 and 32).
    #[reflect(min = 0, max = 63)]
    pub lock: u32,
    /// Meets what it would pass within a tick: set it on the body that moves
    /// fast, dynamic or kinematic (the bullet, the swung bat); of two that
    /// meet, one with it is enough. Without it a fast dynamic body is stopped
    /// by static colliders only.
    pub ccd: bool,
    /// Moves the centre of mass from where the collider puts it (its shape's
    /// centre), in the entity's own frame and scaled by og.Transform.scale
    /// like Collider.offset; the inertia stays the shape's. A car's lowered
    /// below its chassis box corners without rolling over. Needs an
    /// og.Collider (a body without one has its mass at its origin).
    #[reflect(name = "centerOfMass", unit = "m", tunable)]
    pub center_of_mass: Vec3,
    /// Principal moments about the local axes, kg m². Zero derives them from the shape.
    pub inertia: Vec3,
    /// Move a kinematic body to the target pose over one tick instead of integrating Velocity.
    #[reflect(name = "useTarget")]
    pub use_target: bool,
    /// World position at the end of the tick.
    #[reflect(name = "targetPosition", unit = "m")]
    pub target_position: Vec3,
    /// World rotation at the end of the tick.
    #[reflect(name = "targetQuaternion", default = [0, 0, 0, 1])]
    pub target_quaternion: Quat,
    /// How fast the air carries the body, per second (0 = not at all): its
    /// velocity closes on the air's where it is (og.Wind and every
    /// og.WindMotor reaching it), so a leaf, a balloon or a sail blows
    /// with the wind and through a fan's gust. In still air it slows the
    /// body like linearDamping.
    #[reflect(name = "airDrag", min = 0, max = 100, unit = "1/s", tunable)]
    pub air_drag: f32,
    /// Whether the body may sleep when og.Physics.sleepTicks is set (it
    /// sleeps only with everything it touches); false keeps it, and what
    /// touches it, awake.
    #[reflect(name = "canSleep", default = 1)]
    pub can_sleep: bool,
    /// Written: true while the body sleeps (og.Physics.sleepTicks). Write
    /// false to wake it; physics writes it back to what the body is.
    pub sleeping: bool,
    /// Dominance group (-127..=127): a body in a higher group treats bodies in
    /// lower groups as having zero mass (infinite dominance) during contact resolution.
    #[reflect(min = -127, max = 127, tunable)]
    pub dominance: i32,
    /// Whether this body participates in simulation and collision.
    #[reflect(default = 1)]
    pub enabled: bool,
    /// Enable gyroscopic torque (Dzhanibekov effect / spinning-top stability, 3D only).
    #[reflect(default = 1)]
    pub gyroscopic: bool,
    /// Extra solver iterations applied to islands containing this body (0..=32).
    #[reflect(name = "additionalSolverIterations", min = 0, max = 32)]
    pub additional_solver_iterations: u32,
}

impl Default for RigidBody {
    fn default() -> Self {
        RigidBody {
            kind: BODY_DYNAMIC,
            mass: 0.0,
            linear_damping: 0.0,
            angular_damping: 0.0,
            air_drag: 0.0,
            gravity_scale: 1.0,
            lock: 0,
            ccd: false,
            center_of_mass: Vec3::ZERO,
            inertia: Vec3::ZERO,
            use_target: false,
            target_position: Vec3::ZERO,
            target_quaternion: Quat::IDENTITY,
            can_sleep: true,
            sleeping: false,
            dominance: 0,
            enabled: true,
            gyroscopic: true,
            additional_solver_iterations: 0,
        }
    }
}

impl RigidBody {
    pub fn dynamic() -> RigidBody {
        RigidBody::default()
    }
    pub fn fixed() -> RigidBody {
        RigidBody {
            kind: BODY_STATIC,
            ..RigidBody::default()
        }
    }
    pub fn kinematic() -> RigidBody {
        RigidBody {
            kind: BODY_KINEMATIC,
            ..RigidBody::default()
        }
    }
}

/// `Collider.shape`: a box of `size` (both profiles).
pub const SHAPE_BOX: u32 = 0;
/// `Collider.shape`: a sphere of `radius` (a circle in 2D).
pub const SHAPE_SPHERE: u32 = 1;
/// `Collider.shape`: a capsule along y: `radius`, `height` between the cap centres (both profiles).
pub const SHAPE_CAPSULE: u32 = 2;
/// `Collider.shape`: a cylinder along y: `radius`, `height` (3D only).
pub const SHAPE_CYLINDER: u32 = 3;
/// `Collider.shape`: the convex hull of the vertices of `mesh` (3D), or of their xy (a convex polygon, 2D).
pub const SHAPE_CONVEX: u32 = 4;
/// `Collider.shape`: the triangles of `mesh` (for static and kinematic
/// bodies). In 2D the outline of their xy (the edges no two triangles
/// share, [`crate::outline`]) as a polyline: hollow, so it stops what
/// comes from outside.
pub const SHAPE_TRIMESH: u32 = 5;
/// `Collider.shape`: the height field registered as `mesh` (3D grid or 2D
/// 1D height curve, static), centred on the entity
/// ([`crate::PhysicsSystem::set_heightfield`]).
pub const SHAPE_HEIGHTFIELD: u32 = 6;
/// `Collider.shape`: a rhombus whose diagonals are `size.x` (along x) and
/// `size.y` (along y): an isometric tile's diamond. In 3D a prism `size.z`
/// deep (both profiles).
pub const SHAPE_DIAMOND: u32 = 7;
/// `Collider.shape`: a pointy-top hexagon in the box `size.x` × `size.y`,
/// its corners at the top and bottom middles and at a quarter and three
/// quarters down each side: a hex tile (turn it a quarter about z for a
/// flat-top one). In 3D a prism `size.z` deep (both profiles).
pub const SHAPE_HEXAGON: u32 = 8;
/// `Collider.shape`: a cone along y: `radius` at its base, `height` tall (3D only).
pub const SHAPE_CONE: u32 = 9;
/// `Collider.shape`: an open or multi-segment polyline from `mesh` (both profiles).
pub const SHAPE_POLYLINE: u32 = 10;
/// `Collider.shape`: authored capsule segments from a cooked primitive (3D).
pub const SHAPE_CAPSULES: u32 = 11;
/// `Collider.shape`: the filled cells of the voxel grid `mesh`
/// ([`crate::PhysicsSystem::create_voxels`]), its first cell's low corner at
/// the entity; static ground only (both profiles).
pub const SHAPE_VOXELS: u32 = 12;

/// `Collider.frictionCombine` / `restitutionCombine`: arithmetic mean of both colliders.
pub const COMBINE_AVERAGE: u32 = 0;
/// `Collider.frictionCombine` / `restitutionCombine`: minimum of both colliders.
pub const COMBINE_MIN: u32 = 1;
/// `Collider.frictionCombine` / `restitutionCombine`: product of both colliders.
pub const COMBINE_MULTIPLY: u32 = 2;
/// `Collider.frictionCombine` / `restitutionCombine`: maximum of both colliders.
pub const COMBINE_MAX: u32 = 3;

/// The xy corners of a [`SHAPE_DIAMOND`] or [`SHAPE_HEXAGON`] of half
/// extents (hx, hy), counter-clockwise from the right (or the top).
pub(crate) fn polygon(shape: u32, hx: f32, hy: f32) -> Vec<[f32; 2]> {
    if shape == SHAPE_DIAMOND {
        vec![[hx, 0.0], [0.0, hy], [-hx, 0.0], [0.0, -hy]]
    } else {
        let q = hy * 0.5;
        vec![
            [0.0, hy],
            [-hx, q],
            [-hx, -q],
            [0.0, -hy],
            [hx, -q],
            [hx, q],
        ]
    }
}

/// The shape an entity collides with, attached to its RigidBody (or, with
/// no RigidBody, a static collider at its Transform). Sizes are scaled by
/// og.Transform.scale.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.Collider")]
pub struct Collider {
    /// box, sphere (circle in 2D), capsule, cylinder (3D), convex hull of `mesh` (polygon in 2D), triangle mesh of `mesh` (its outline in 2D), the height field `mesh` (3D grid or 2D profile), diamond, hexagon, cone (3D), polyline, capsules (3D) and the voxel grid `mesh`: the `SHAPE_*` codes, in order.
    #[reflect(
        variants = [
            "box",
            "sphere",
            "capsule",
            "cylinder",
            "convex",
            "trimesh",
            "heightfield",
            "diamond",
            "hexagon",
            "cone",
            "polyline",
            "capsules",
            "voxels"
        ],
        label = "Shape"
    )]
    pub shape: u32,
    /// Full extents of a box, as three.js BoxGeometry(width, height, depth).
    #[reflect(min = 0, unit = "m", default = [1, 1, 1], tunable)]
    pub size: Vec3,
    /// Radius of a sphere, circle, capsule, cylinder or cone.
    #[reflect(min = 0, unit = "m", default = 0.5, tunable)]
    pub radius: f32,
    /// Capsule: distance between the cap centres (three.js CapsuleGeometry length); cylinder or cone: its height.
    #[reflect(min = 0, unit = "m", default = 1, tunable)]
    pub height: f32,
    /// The mesh handle whose vertices a convex, polygon, triangle-mesh or polyline shape uses (registered with PhysicsSystem::set_mesh), or the height field of a height-field shape (PhysicsSystem::set_heightfield), or the grid of voxels (PhysicsSystem::create_voxels).
    pub mesh: u64,
    /// Position of the shape relative to the entity.
    #[reflect(unit = "m")]
    pub offset: Vec3,
    /// Rotation of the shape relative to the entity.
    #[reflect(default = [0, 0, 0, 1])]
    pub quaternion: Quat,
    /// Coulomb friction (0 = ice, 1 = rubber); combined by `frictionCombine`.
    #[reflect(min = 0, max = 2, default = 0.5, tunable)]
    pub friction: f32,
    /// Bounciness (0 = no bounce, 1 = elastic); combined by `restitutionCombine`.
    #[reflect(min = 0, max = 1, tunable)]
    pub restitution: f32,
    /// Density in kg per cubic metre (per square metre in 2D); ignored when RigidBody.mass is set.
    #[reflect(min = 0, unit = "kg/m3", default = 1, tunable)]
    pub density: f32,
    /// A sensor reports SensorEntered/SensorExited and pushes nothing; false is a solid.
    pub sensor: bool,
    /// The collision layers this collider is on (bits).
    #[reflect(default = 1)]
    pub layers: u32,
    /// The layers it collides with (bits). Two colliders interact when each one's layers meet the other's mask.
    #[reflect(default = 4294967295)]
    pub mask: u32,
    /// Rounding radius added around polygonal shapes (box, cylinder, cone, convex, diamond, hexagon); 0 is sharp.
    #[reflect(name = "roundRadius", min = 0, unit = "m", tunable)]
    pub round_radius: f32,
    /// How far off its shape contacts hold the collider (the two colliders'
    /// add up): a gap that shows; on a mesh, one that thin bodies are not
    /// pressed through. Queries, characters, soft bodies and fluids meet the
    /// shape itself.
    #[reflect(name = "contactSkin", min = 0, unit = "m", tunable)]
    pub contact_skin: f32,
    /// How friction combines with another collider: average, min, multiply or max.
    #[reflect(
        name = "frictionCombine",
        variants = ["average", "min", "multiply", "max"]
    )]
    pub friction_combine: u32,
    /// How restitution combines with another collider: average, min, multiply or max.
    #[reflect(
        name = "restitutionCombine",
        variants = ["average", "min", "multiply", "max"]
    )]
    pub restitution_combine: u32,
    /// Solver layers (bits) for contact force resolution; 0 inherits `layers`.
    #[reflect(name = "solverLayers")]
    pub solver_layers: u32,
    /// Solver mask (bits) for contact force resolution; 0 inherits `mask`.
    #[reflect(name = "solverMask")]
    pub solver_mask: u32,
    /// Whether this collider is active in collision detection and queries.
    #[reflect(default = 1)]
    pub enabled: bool,
    /// The instance set (registered with PhysicsSystem::set_instances) at
    /// each of whose instances of `instanceKind` the shape stands, moved,
    /// turned and scaled by it; 0: the shape once.
    pub instances: u64,
    /// The kind of `instances` that collides.
    #[reflect(name = "instanceKind", max = 65535)]
    pub instance_kind: u32,
    /// Game-defined surface material tag (0 = default), propagated onto queries and collisions.
    #[reflect(name = "surfaceTag")]
    pub surface_tag: u32,
}

impl Default for Collider {
    fn default() -> Self {
        Collider {
            shape: SHAPE_BOX,
            size: Vec3::ONE,
            radius: 0.5,
            height: 1.0,
            mesh: 0,
            offset: Vec3::ZERO,
            quaternion: Quat::IDENTITY,
            friction: 0.5,
            restitution: 0.0,
            density: 1.0,
            sensor: false,
            layers: 1,
            mask: u32::MAX,
            round_radius: 0.0,
            contact_skin: 0.0,
            friction_combine: COMBINE_AVERAGE,
            restitution_combine: COMBINE_AVERAGE,
            solver_layers: 0,
            solver_mask: 0,
            enabled: true,
            instances: 0,
            instance_kind: 0,
            surface_tag: 0,
        }
    }
}

impl Collider {
    /// A box of full extents `size`.
    pub fn cuboid(size: Vec3) -> Collider {
        Collider {
            shape: SHAPE_BOX,
            size,
            ..Collider::default()
        }
    }
    /// A sphere (a circle in 2D).
    pub fn sphere(radius: f32) -> Collider {
        Collider {
            shape: SHAPE_SPHERE,
            radius,
            ..Collider::default()
        }
    }
    /// A capsule along y with `height` between the cap centres.
    pub fn capsule(radius: f32, height: f32) -> Collider {
        Collider {
            shape: SHAPE_CAPSULE,
            radius,
            height,
            ..Collider::default()
        }
    }
    /// A cylinder along y (3D only).
    pub fn cylinder(radius: f32, height: f32) -> Collider {
        Collider {
            shape: SHAPE_CYLINDER,
            radius,
            height,
            ..Collider::default()
        }
    }
    /// The convex hull of a registered mesh (a convex polygon in 2D).
    pub fn convex(mesh: u64) -> Collider {
        Collider {
            shape: SHAPE_CONVEX,
            mesh,
            ..Collider::default()
        }
    }
    /// The triangles of a registered mesh (3D only).
    pub fn trimesh(mesh: u64) -> Collider {
        Collider {
            shape: SHAPE_TRIMESH,
            mesh,
            ..Collider::default()
        }
    }
    /// The same collider as a sensor.
    pub fn as_sensor(self) -> Collider {
        Collider {
            sensor: true,
            ..self
        }
    }
    /// The same collider on `layers`, colliding with `mask`.
    pub fn on_layers(self, layers: u32, mask: u32) -> Collider {
        Collider {
            layers,
            mask,
            ..self
        }
    }
}

// ---- resource -------------------------------------------------------------

/// `Physics.profile`: rapier2d, bodies in the xy plane rotating about z.
pub const PROFILE_2D: u32 = 2;
/// `Physics.profile`: rapier3d.
pub const PROFILE_3D: u32 = 3;

/// The physics settings of a world. The profile picks the 2D or the 3D
/// simulation, and may change at run time; the same components serve both.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Physics")]
pub struct Physics {
    /// 2 for the 2D profile (rapier2d: xy plane, rotation about z), 3 for 3D
    /// (rapier3d). Changed at run time, the next step builds the other
    /// profile's simulation from the components.
    #[reflect(min = 2, max = 3, default = 3, label = "Profile")]
    pub profile: u32,
    /// Acceleration of every dynamic body (times its gravity_scale); 2D uses x and y.
    #[reflect(unit = "m/s2", default = [0, -9.81, 0], tunable)]
    pub gravity: Vec3,
    /// Physics steps per tick, each of dt / substeps (more = stiffer stacks, less tunnelling, more cost).
    #[reflect(min = 1, max = 16, default = 1, tunable)]
    pub substeps: u32,
    /// Solver iterations per step (rapier's internal substeps).
    #[reflect(name = "solverIterations", min = 1, max = 32, default = 4, tunable)]
    pub solver_iterations: u32,
    /// How stiffly touching bodies are pushed apart, as a spring's frequency;
    /// twice it against what does not give way (a static or kinematic one).
    /// Stiffer than its solver iterations carry (60 needs 8), stacks lean
    /// and thin bodies are pressed through meshes.
    #[reflect(
        name = "contactStiffness",
        min = 10,
        max = 240,
        unit = "hz",
        default = 30,
        tunable
    )]
    pub contact_stiffness: f32,
    /// A dynamic body touching something whose speed stays below this before and after a step holds still (velocity zeroed, pose kept); 0 disables. Same number in m/s and rad/s.
    #[reflect(
        name = "restSpeed",
        min = 0,
        max = 1,
        unit = "m/s",
        default = 0.02,
        tunable
    )]
    pub rest_speed: f32,
    /// Ticks in a row a dynamic body must stay slower than `sleepSpeed`
    /// before it sleeps, with every dynamic body it touches (contacts and
    /// joints, transitively) as calm; a sleeping body costs nothing until
    /// something wakes it. 0, the default, never sleeps.
    #[reflect(name = "sleepTicks", min = 0, max = 3600, tunable)]
    pub sleep_ticks: u32,
    /// The speed under which a body counts towards sleepTicks, before and
    /// after each step (the same number in m/s and rad/s).
    #[reflect(
        name = "sleepSpeed",
        min = 0,
        max = 10,
        unit = "m/s",
        default = 0.1,
        tunable
    )]
    pub sleep_speed: f32,
}

impl Default for Physics {
    fn default() -> Self {
        Physics {
            profile: PROFILE_3D,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            substeps: 1,
            solver_iterations: 4,
            contact_stiffness: 30.0,
            rest_speed: 0.02,
            sleep_ticks: 0,
            sleep_speed: 0.1,
        }
    }
}

impl Physics {
    /// Default settings for the 2D profile.
    pub fn profile_2d() -> Physics {
        Physics {
            profile: PROFILE_2D,
            ..Physics::default()
        }
    }
    /// Default settings for the 3D profile.
    pub fn profile_3d() -> Physics {
        Physics::default()
    }
}

// ---- events -----------------------------------------------------------------

/// Two solid colliders started touching during the tick (`a` < `b` by id).
/// Read during the next tick, like every event: by then og.Velocity holds
/// the solver's answer, so the hit itself is in `impulse` and
/// `relative_velocity`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.CollisionStarted")]
pub struct CollisionStarted {
    /// The entity with the lower id.
    pub a: u64,
    /// The entity with the higher id.
    pub b: u64,
    /// The deepest contact point, in world space (z = 0 in 2D).
    #[reflect(unit = "m")]
    pub point: Vec3,
    /// The contact normal, pointing from `a` towards `b`.
    pub normal: Vec3,
    /// The normal impulse the solver applied between the two during the
    /// tick's step (every substep, every contact point), N·s: `a` got
    /// `-impulse * normal`, `b` `+impulse * normal`.
    #[reflect(min = 0, unit = "N*s")]
    pub impulse: f32,
    /// `a`'s velocity relative to `b` at the deepest point as the step
    /// that made the contact began, before the solver answered it: each
    /// body's linear velocity plus its angular velocity crossed with the
    /// point's offset from its centre of mass (z = 0 in 2D). Along
    /// `normal` it is the closing speed, positive while they approach.
    #[reflect(name = "relativeVelocity", unit = "m/s")]
    pub relative_velocity: Vec3,
    /// Surface material tag of entity `a`'s collider (0 = default).
    #[reflect(name = "surfaceTagA")]
    pub surface_tag_a: u32,
    /// Surface material tag of entity `b`'s collider (0 = default).
    #[reflect(name = "surfaceTagB")]
    pub surface_tag_b: u32,
}

/// Two solid colliders stopped touching (or one of them vanished).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.CollisionEnded")]
pub struct CollisionEnded {
    /// The entity with the lower id.
    pub a: u64,
    /// The entity with the higher id.
    pub b: u64,
}

/// A collider started overlapping a sensor.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.SensorEntered")]
pub struct SensorEntered {
    /// The entity whose collider is the sensor.
    pub sensor: u64,
    /// The entity that entered it.
    pub other: u64,
}

/// A collider stopped overlapping a sensor (or one of them vanished).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.SensorExited")]
pub struct SensorExited {
    /// The entity whose collider is the sensor.
    pub sensor: u64,
    /// The entity that left it.
    pub other: u64,
}

/// A body fell asleep during the tick (og.Physics.sleepTicks): it rested
/// that long with everything it touches. Sent in entity order.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.BodySlept")]
pub struct BodySlept {
    /// The body's entity.
    pub entity: u64,
}

/// A sleeping body woke during the tick: something touched, pushed or
/// moved it, or game code wrote to it. Sent in entity order.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.BodyWoke")]
pub struct BodyWoke {
    /// The body's entity.
    pub entity: u64,
}

/// One pair in contact at the end of a step, sent every tick for every
/// touching pair (`a` < `b`). The physics step reads the previous tick's
/// pairs back to derive the Started/Ended/Entered/Exited events, so this is
/// also how a game asks "what is touching what right now".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Reflect)]
#[reflect(name = "og.Contact")]
pub struct Contact {
    /// The entity with the lower id.
    pub a: u64,
    /// The entity with the higher id.
    pub b: u64,
    /// 0 for two solids touching; otherwise an overlap with a sensor: 1 `a` is the sensor, 2 `b` is, 3 both are.
    #[reflect(min = 0, max = 3)]
    pub sensor: u32,
}

/// What a collider's contacts do, beside its og.Collider: a one-way
/// platform, a conveyor, friction and restitution of its own, entities it
/// passes through. Read by the solver from a table frozen at the start of
/// the step (data, not game callbacks: the step runs on worker threads).
mod ignore_serde {
    use og_core::List;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(list: &List<u64, 8>, s: S) -> Result<S::Ok, S::Error> {
        list.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<List<u64, 8>, D::Error> {
        let items = Vec::<u64>::deserialize(d)?;
        let mut out = List::new();
        for id in items.into_iter().take(8) {
            let _ = out.push(id);
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.ContactHook")]
pub struct ContactHook {
    /// A one-way surface: solid only to what is on this side of it (world
    /// space, within 45°; up for a platform jumped through from below);
    /// what came in from elsewhere passes until it is clear. Zero is off.
    #[reflect(name = "oneWay")]
    pub one_way: Vec3,
    /// The surface's own velocity along its contacts (world space, m/s): a
    /// conveyor belt, a treadmill, a moving walkway. Zero is off.
    #[reflect(name = "surfaceVelocity", unit = "m/s", tunable)]
    pub surface_velocity: Vec3,
    /// Its contacts' friction, replacing the pair's mean; negative keeps it.
    #[reflect(min = -1, max = 2, default = -1, tunable)]
    pub friction: f32,
    /// Its contacts' restitution, replacing the pair's mean; negative keeps it.
    #[reflect(min = -1, max = 1, default = -1, tunable)]
    pub restitution: f32,
    /// Entities (colliders or their bodies) it never collides with; 0s
    /// are skipped.
    #[serde(with = "ignore_serde")]
    pub ignore: List<u64, 8>,
}

impl Default for ContactHook {
    fn default() -> Self {
        ContactHook {
            one_way: Vec3::ZERO,
            surface_velocity: Vec3::ZERO,
            friction: -1.0,
            restitution: -1.0,
            ignore: List::new(),
        }
    }
}

/// What a mover prints in soft ground, in place of its own guess.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.GroundTread")]
pub struct GroundTread {
    /// The pattern.
    #[reflect(variants = ["smooth", "lugs", "bars", "sole"])]
    pub pattern: u32,
    /// How wide it bears on the ground (0: as the mover is).
    #[reflect(min = 0, max = 20, unit = "m", tunable)]
    pub width: f32,
    /// How long, along the way it faces (0: as the mover is).
    #[reflect(min = 0, max = 20, unit = "m", tunable)]
    pub length: f32,
    /// From one bar to the next.
    #[reflect(min = 0.01, max = 1, default = 0.09, unit = "m", tunable)]
    pub pitch: f32,
    /// How deep it is cut.
    #[reflect(min = 0, max = 0.2, default = 0.012, unit = "m", tunable)]
    pub depth: f32,
}

impl Default for GroundTread {
    fn default() -> Self {
        GroundTread {
            pattern: 0,
            width: 0.0,
            length: 0.0,
            pitch: 0.09,
            depth: 0.012,
        }
    }
}

/// Inertial reference frame binding: carries an entity (including airborne
/// controllers and dynamic rigid bodies) with a moving or rotating frame entity
/// (ship deck, elevator, moving train) while preserving local relative motion.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.LocalFrame")]
pub struct LocalFrame {
    /// Reference frame entity (0 disables).
    pub frame: u64,
    /// Inherit the frame's translational displacement.
    #[reflect(name = "inheritVelocity", default = 1)]
    pub inherit_velocity: bool,
    /// Inherit the frame's rotational displacement.
    #[reflect(name = "inheritRotation", default = 1)]
    pub inherit_rotation: bool,
}

impl Default for LocalFrame {
    fn default() -> Self {
        LocalFrame {
            frame: 0,
            inherit_velocity: true,
            inherit_rotation: true,
        }
    }
}
