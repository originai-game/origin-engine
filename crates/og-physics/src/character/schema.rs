//! The reflected types of the controllers (og.CharacterController,
//! og.PlatformerController, their events) and of ragdolls.

use og_core::Reflect;
use og_core::glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// One-shot velocity operation consumed by [`CharacterController`] or
/// [`PlatformerController`] on the next physics tick, then reset to `None`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VelocityOp {
    #[default]
    None = 0,
    Add = 1,
    Set = 2,
    SetX = 3,
    SetY = 4,
    SetXZ = 5,
}

pub const VELOCITY_OP_NONE: u32 = VelocityOp::None as u32;
pub const VELOCITY_OP_ADD: u32 = VelocityOp::Add as u32;
pub const VELOCITY_OP_SET: u32 = VelocityOp::Set as u32;
pub const VELOCITY_OP_SET_X: u32 = VelocityOp::SetX as u32;
pub const VELOCITY_OP_SET_Y: u32 = VelocityOp::SetY as u32;
pub const VELOCITY_OP_SET_XZ: u32 = VelocityOp::SetXZ as u32;

impl VelocityOp {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Add,
            2 => Self::Set,
            3 => Self::SetX,
            4 => Self::SetY,
            5 => Self::SetXZ,
            _ => Self::None,
        }
    }

    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

/// A kinematic character (3D, or top-down 2D): the entity's capsule (or any
/// og.Collider) moved by `move` each tick, sliding along walls, climbing
/// slopes up to `maxSlope` and steps up to `stepHeight`, snapped to the
/// ground, carried by the moving platform it stands on and falling by
/// gravity. It keeps `skin` off every surface, standing that far over the
/// ground; a step is climbed when the ground beyond it is at most
/// `stepHeight` over the ground it stands on. What blocks it is every solid
/// collider its og.Collider's `layers` and `mask` interact with (each one's
/// layers meeting the other's mask), as for bodies. The entity needs an
/// og.Transform and an og.Collider; the step makes it a kinematic body and
/// pushes dynamic bodies it walks into.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.CharacterController")]
pub struct CharacterController {
    /// Virtual mass for pushing and weight; zero pushes nothing.
    #[reflect(min = 0, unit = "kg")]
    pub mass: f32,
    /// Velocity added once next tick, then cleared (knockback or a spring).
    #[reflect(name = "addVelocity", unit = "m/s")]
    pub add_velocity: Vec3,
    /// One-shot velocity operation consumed next tick (`none`, `add`, `set`, `setX`, `setY`, `setXZ`).
    #[reflect(
        name = "velocityOp",
        variants = ["none", "add", "set", "setX", "setY", "setXZ"]
    )]
    pub velocity_op: u32,
    /// Vector operand for `velocityOp`, reset to zero after consumption.
    #[reflect(name = "velocityArg", unit = "m/s")]
    pub velocity_arg: Vec3,
    /// Animation displacement consumed once by the character sweep, including vertical travel.
    #[reflect(name = "rootDelta", unit = "m")]
    pub root_delta: Vec3,
    /// Up axis for walking, jumping and slopes. Zero derives up opposite world gravity.
    pub up: Vec3,
    /// How long a jump press remains buffered; zero disables buffering.
    #[reflect(name = "jumpBuffer", min = 0, unit = "s")]
    pub jump_buffer: f32,
    /// Share of platform velocity retained on leaving it; zero inherits none.
    #[reflect(name = "platformInherit", min = 0, max = 1)]
    pub platform_inherit: f32,
    /// Written: unconsumed buffered jump time.
    pub buffer: f32,
    /// Written: retained airborne vertical, knockback and platform inertia.
    #[reflect(name = "inheritedVelocity", unit = "m/s")]
    pub inherited_velocity: Vec3,
    /// Written: supporting collider's parent body (compound platforms).
    #[reflect(name = "groundBody")]
    pub ground_body: u64,
    /// Written: last supporting point in world space.
    #[reflect(name = "groundPoint", worldspace = "world")]
    pub ground_point: Vec3,
    /// Written: supporting frame at the last controller move.
    #[reflect(name = "groundPosition", worldspace = "world")]
    pub ground_position: Vec3,
    /// Written: supporting frame rotation at the last controller move.
    #[reflect(name = "groundQuaternion")]
    pub ground_quaternion: Quat,
    /// Wanted world velocity across the ground; its up component is ignored
    /// while walking, or used as a swimming stroke. With gravityScale zero or
    /// no explicit or gravity-derived up, all components move freely. Set it every tick.
    #[reflect(name = "move", unit = "m/s")]
    pub movement: Vec3,
    /// Held to jump: a jump starts on the tick it becomes true while grounded (or in coyote time).
    pub jump: bool,
    /// The upward speed of a jump.
    #[reflect(name = "jumpSpeed", min = 0, unit = "m/s", default = 6, tunable)]
    pub jump_speed: f32,
    /// Multiplies og.Physics.gravity; 0 for top-down movement in any direction.
    #[reflect(name = "gravityScale", min = 0, max = 10, default = 1, tunable)]
    pub gravity_scale: f32,
    /// The steepest slope it walks up.
    #[reflect(
        name = "maxSlope",
        min = 0,
        max = 89,
        unit = "deg",
        default = 45,
        tunable
    )]
    pub max_slope: f32,
    /// The highest step it climbs without jumping (0: none).
    #[reflect(name = "stepHeight", min = 0, unit = "m", default = 0.3, tunable)]
    pub step_height: f32,
    /// How far below it the ground still holds it (stairs down, slopes): 0 lets it leave every edge.
    #[reflect(name = "snapDistance", min = 0, unit = "m", default = 0.2, tunable)]
    pub snap_distance: f32,
    /// The gap kept between it and every surface.
    #[reflect(min = 0.001, unit = "m", default = 0.02)]
    pub skin: f32,
    /// After leaving an edge, a jump still starts within this time.
    #[reflect(name = "coyoteTime", min = 0, unit = "s", default = 0.1, tunable)]
    pub coyote_time: f32,
    /// The fastest fall.
    #[reflect(name = "maxFallSpeed", min = 0, unit = "m/s", default = 40, tunable)]
    pub max_fall_speed: f32,
    /// Push dynamic bodies it walks into (with at most pushStrength).
    #[reflect(name = "pushBodies", default = 1)]
    pub push_bodies: bool,
    /// The most force it pushes with: each tick the bodies it walks into
    /// share an impulse of at most this times the tick's length, so a body
    /// whose friction holds more (a heavy crate) does not move.
    #[reflect(name = "pushStrength", min = 0, unit = "N", default = 1000, tunable)]
    pub push_strength: f32,
    /// The share of `move` it makes fully under water, with og.Buoyancy
    /// beside it: wading and swimming slow it by how much of it is under.
    #[reflect(name = "waterSpeed", min = 0, max = 1, default = 0.5, tunable)]
    pub water_speed: f32,
    /// Metres along the support per footfall, zero to disable.
    #[reflect(name = "stepLength", min = 0, unit = "m")]
    pub step_length: f32,
    /// Its humanoid's feet hold the ground though no og.FootLock names them.
    #[reflect(name = "footLock", default = 1)]
    pub foot_lock: bool,
    /// Fraction of the current step completed.
    #[reflect(name = "stepPhase", min = 0, max = 1)]
    pub step_phase: f32,
    /// Written: standing on walkable ground after the step.
    pub grounded: bool,
    /// Written: sliding down a slope steeper than maxSlope.
    pub sliding: bool,
    /// Written: the velocity it moved at this tick (the platform's carry included).
    #[reflect(unit = "m/s")]
    pub velocity: Vec3,
    /// Written: the ground's normal (zero in the air).
    #[reflect(name = "groundNormal")]
    pub ground_normal: Vec3,
    /// Written: seconds left in which a jump may still start (coyote time).
    pub coyote: f32,
    /// Written: `jump` as the last step saw it (a jump starts on its rising edge).
    #[reflect(name = "jumpWasHeld")]
    pub jump_was_held: bool,
    /// Written: the entity it stands on (0 in the air); a moving one carries it.
    pub ground: u64,
}

impl Default for CharacterController {
    fn default() -> Self {
        CharacterController {
            mass: 0.0,
            add_velocity: Vec3::ZERO,
            velocity_op: VELOCITY_OP_NONE,
            velocity_arg: Vec3::ZERO,
            root_delta: Vec3::ZERO,
            up: Vec3::ZERO,
            jump_buffer: 0.0,
            platform_inherit: 1.0,
            buffer: 0.0,
            inherited_velocity: Vec3::ZERO,
            ground_body: 0,
            ground_point: Vec3::ZERO,
            ground_position: Vec3::ZERO,
            ground_quaternion: Quat::IDENTITY,
            movement: Vec3::ZERO,
            jump: false,
            jump_speed: 6.0,
            gravity_scale: 1.0,
            max_slope: 45.0,
            step_height: 0.3,
            snap_distance: 0.2,
            skin: 0.02,
            coyote_time: 0.1,
            max_fall_speed: 40.0,
            push_bodies: true,
            push_strength: DEFAULT_PUSH_STRENGTH,
            water_speed: 0.5,
            step_length: 0.0,
            foot_lock: true,
            step_phase: 0.0,
            grounded: false,
            sliding: false,
            velocity: Vec3::ZERO,
            ground_normal: Vec3::ZERO,
            coyote: 0.0,
            jump_was_held: false,
            ground: 0,
        }
    }
}

/// Default side-push force budget in N. A zero controller mass still
/// disables pushing, regardless of this budget.
pub const DEFAULT_PUSH_STRENGTH: f32 = 1000.0;

/// A 2D platformer character (the 2D profile): run, jump and fall with
/// designer units (jump height and time to apex, not gravity), coyote time,
/// jump buffering, variable jump height (releasing jump while rising cuts
/// the jump), apex hang, air jumps, wall slide and wall jump, one-way
/// platforms (colliders on `oneWayMask` are solid from above only; hold
/// `down` to drop through), moving platforms (it rides what it stands on)
/// and corner correction (a jump that clips a ceiling corner by less than
/// `cornerCorrection` slides past it). It keeps `skin` off every surface;
/// what blocks it is every solid collider its og.Collider's `layers` and
/// `mask` interact with (each one's layers meeting the other's mask), as
/// for bodies. The entity needs an og.Transform and an og.Collider (a box
/// or capsule); it becomes a kinematic body and pushes the dynamic bodies
/// it runs into (`pushBodies`) with at most `pushStrength`, so a heavy one
/// holds where a light one is shoved.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.PlatformerController")]
pub struct PlatformerController {
    /// Virtual mass for pushing and weight; zero pushes nothing.
    #[reflect(min = 0, unit = "kg")]
    pub mass: f32,
    /// Share of platform velocity inherited on leaving it; zero inherits none.
    #[reflect(name = "platformInherit", min = 0, max = 1)]
    pub platform_inherit: f32,
    /// How long a wall jump remains available after leaving a wall.
    #[reflect(name = "wallCoyoteTime", min = 0, unit = "s")]
    pub wall_coyote_time: f32,
    /// Written: seconds of wall coyote time remaining.
    #[reflect(name = "wallCoyote")]
    pub wall_coyote: f32,
    /// Written: the last wall's side, used during wall coyote time.
    #[reflect(name = "lastWall")]
    pub last_wall: i32,
    /// Written: supporting collider's parent body.
    #[reflect(name = "groundBody")]
    pub ground_body: u64,
    /// Written: last supporting point in world space.
    #[reflect(name = "groundPoint", worldspace = "world")]
    pub ground_point: Vec3,
    /// Written: supporting frame at the last controller move.
    #[reflect(name = "groundPosition", worldspace = "world")]
    pub ground_position: Vec3,
    /// Written: supporting frame rotation at the last controller move.
    #[reflect(name = "groundQuaternion")]
    pub ground_quaternion: Quat,
    /// Written: only this one-way entity is ignored until its bounds clear.
    #[reflect(name = "droppingThrough")]
    pub dropping_through: u64,
    /// The run input, -1 (left) to 1 (right). Set it every tick.
    #[reflect(min = -1, max = 1)]
    pub run: f32,
    /// Held to jump: a press is buffered for jumpBuffer; releasing while rising cuts the jump.
    pub jump: bool,
    /// Held to drop through a one-way platform.
    pub down: bool,
    /// A velocity change to take on the next step (a knock-back, a spring, a
    /// recoil): added to `velocity`, then set back to zero. One with an
    /// upward y leaves the ground; the run's acceleration and gravity act
    /// on the result from then on.
    #[reflect(name = "addVelocity", unit = "m/s")]
    pub add_velocity: Vec2,
    /// One-shot velocity operation consumed next tick (`none`, `add`, `set`, `setX`, `setY`, `setXZ`).
    #[reflect(
        name = "velocityOp",
        variants = ["none", "add", "set", "setX", "setY", "setXZ"]
    )]
    pub velocity_op: u32,
    /// Vector operand for `velocityOp`, reset to zero after consumption.
    #[reflect(name = "velocityArg", unit = "m/s")]
    pub velocity_arg: Vec2,
    /// The top running speed.
    #[reflect(name = "maxSpeed", min = 0, unit = "m/s", default = 8, tunable)]
    pub max_speed: f32,
    /// How fast it reaches maxSpeed on the ground.
    #[reflect(min = 0, unit = "m/s2", default = 70, tunable)]
    pub acceleration: f32,
    /// How fast it stops on the ground without input.
    #[reflect(min = 0, unit = "m/s2", default = 80, tunable)]
    pub deceleration: f32,
    /// Acceleration in the air.
    #[reflect(
        name = "airAcceleration",
        min = 0,
        unit = "m/s2",
        default = 45,
        tunable
    )]
    pub air_acceleration: f32,
    /// Deceleration in the air without input.
    #[reflect(
        name = "airDeceleration",
        min = 0,
        unit = "m/s2",
        default = 25,
        tunable
    )]
    pub air_deceleration: f32,
    /// How high a full jump goes.
    #[reflect(name = "jumpHeight", min = 0, unit = "m", default = 3.2, tunable)]
    pub jump_height: f32,
    /// How long a full jump takes to reach its height (sets gravity and the jump speed).
    #[reflect(name = "timeToApex", min = 0.05, unit = "s", default = 0.4, tunable)]
    pub time_to_apex: f32,
    /// Gravity multiplier while falling (snappier landings above 1).
    #[reflect(name = "fallGravity", min = 0, default = 1.8, tunable)]
    pub fall_gravity: f32,
    /// Gravity multiplier while rising with jump released (variable jump height; 1 disables it).
    #[reflect(name = "jumpCut", min = 1, default = 2.5, tunable)]
    pub jump_cut: f32,
    /// Gravity multiplier near the apex while jump is held (hang time; 1 disables it).
    #[reflect(name = "apexGravity", min = 0, max = 1, default = 0.6, tunable)]
    pub apex_gravity: f32,
    /// The vertical speed below which the apex multiplier applies.
    #[reflect(name = "apexThreshold", min = 0, unit = "m/s", default = 1.5, tunable)]
    pub apex_threshold: f32,
    /// The fastest fall.
    #[reflect(name = "maxFallSpeed", min = 0, unit = "m/s", default = 20, tunable)]
    pub max_fall_speed: f32,
    /// After running off an edge, a jump still starts within this time.
    #[reflect(name = "coyoteTime", min = 0, unit = "s", default = 0.1, tunable)]
    pub coyote_time: f32,
    /// A jump pressed this long before landing starts on landing.
    #[reflect(name = "jumpBuffer", min = 0, unit = "s", default = 0.12, tunable)]
    pub jump_buffer: f32,
    /// Extra jumps in the air (1: a double jump).
    #[reflect(name = "airJumps", min = 0, max = 8)]
    pub air_jumps: u32,
    /// Slide down walls it pushes against (and jump off them).
    #[reflect(name = "wallJumps", default = 1)]
    pub wall_jumps: bool,
    /// The fastest slide down a wall.
    #[reflect(name = "wallSlideSpeed", min = 0, unit = "m/s", default = 3, tunable)]
    pub wall_slide_speed: f32,
    /// A wall jump's velocity: x away from the wall, y up.
    #[reflect(name = "wallJump", unit = "m/s", default = [8, 12], tunable)]
    pub wall_jump: Vec2,
    /// After a wall jump, the run input is ignored for this long (so it leaves the wall).
    #[reflect(name = "wallJumpLock", min = 0, unit = "s", default = 0.14, tunable)]
    pub wall_jump_lock: f32,
    /// The collision layers that are one-way platforms (solid from above), as bits.
    #[reflect(name = "oneWayMask")]
    pub one_way_mask: u32,
    /// How far a rising jump is nudged sideways past a ceiling corner (0: never).
    #[reflect(
        name = "cornerCorrection",
        min = 0,
        unit = "m",
        default = 0.15,
        tunable
    )]
    pub corner_correction: f32,
    /// The steepest slope it runs up.
    #[reflect(
        name = "maxSlope",
        min = 0,
        max = 89,
        unit = "deg",
        default = 50,
        tunable
    )]
    pub max_slope: f32,
    /// How far below it the ground still holds it (slopes, small drops).
    #[reflect(name = "snapDistance", min = 0, unit = "m", default = 0.1, tunable)]
    pub snap_distance: f32,
    /// The gap kept between it and every surface.
    #[reflect(min = 0.001, unit = "m", default = 0.01)]
    pub skin: f32,
    /// Push dynamic bodies it runs into (with at most pushStrength).
    #[reflect(name = "pushBodies", default = 1)]
    pub push_bodies: bool,
    /// The most force it pushes with: each tick the bodies it runs into
    /// share an impulse of at most this times the tick's length, so a body
    /// whose friction holds more (a heavy crate) does not move.
    #[reflect(name = "pushStrength", min = 0, unit = "N", default = 1000, tunable)]
    pub push_strength: f32,
    /// The share of `maxSpeed` it reaches fully under water, with og.Buoyancy
    /// beside it: wading and swimming slow it by how much of it is under.
    #[reflect(name = "waterSpeed", min = 0, max = 1, default = 0.5, tunable)]
    pub water_speed: f32,
    /// Written: standing on ground after the step.
    pub grounded: bool,
    /// Written: -1 sliding on a wall to its left, 1 to its right, 0 none.
    #[reflect(name = "onWall", min = -1, max = 1)]
    pub on_wall: i32,
    /// Written: -1 facing left, 1 right (the last run direction).
    #[reflect(min = -1, max = 1, default = 1)]
    pub facing: i32,
    /// Written: the velocity after the step (the platform's carry excluded).
    #[reflect(unit = "m/s")]
    pub velocity: Vec3,
    /// Written: rising from a jump (until the apex or a release cut).
    pub jumping: bool,
    /// Written: air jumps left before landing.
    #[reflect(name = "airJumpsLeft")]
    pub air_jumps_left: u32,
    /// Written: seconds of coyote time left.
    pub coyote: f32,
    /// Written: seconds a buffered jump press stays valid.
    pub buffer: f32,
    /// Written: seconds the run input stays locked after a wall jump.
    #[reflect(name = "wallLock")]
    pub wall_lock: f32,
    /// Written: `jump` as the last step saw it.
    #[reflect(name = "jumpWasHeld")]
    pub jump_was_held: bool,
    /// Written: the entity it stands on (0 in the air); a moving one carries it.
    pub ground: u64,
}

impl Default for PlatformerController {
    fn default() -> Self {
        PlatformerController {
            mass: 0.0,
            platform_inherit: 1.0,
            wall_coyote_time: 0.0,
            wall_coyote: 0.0,
            last_wall: 0,
            ground_body: 0,
            ground_point: Vec3::ZERO,
            dropping_through: 0,
            ground_position: Vec3::ZERO,
            ground_quaternion: Quat::IDENTITY,
            run: 0.0,
            jump: false,
            down: false,
            add_velocity: Vec2::ZERO,
            velocity_op: VELOCITY_OP_NONE,
            velocity_arg: Vec2::ZERO,
            max_speed: 8.0,
            acceleration: 70.0,
            deceleration: 80.0,
            air_acceleration: 45.0,
            air_deceleration: 25.0,
            jump_height: 3.2,
            time_to_apex: 0.4,
            fall_gravity: 1.8,
            jump_cut: 2.5,
            apex_gravity: 0.6,
            apex_threshold: 1.5,
            max_fall_speed: 20.0,
            coyote_time: 0.1,
            jump_buffer: 0.12,
            air_jumps: 0,
            wall_jumps: true,
            wall_slide_speed: 3.0,
            wall_jump: Vec2::new(8.0, 12.0),
            wall_jump_lock: 0.14,
            one_way_mask: 0,
            corner_correction: 0.15,
            max_slope: 50.0,
            snap_distance: 0.1,
            skin: 0.01,
            push_bodies: true,
            push_strength: DEFAULT_PUSH_STRENGTH,
            water_speed: 0.5,
            grounded: false,
            on_wall: 0,
            facing: 1,
            velocity: Vec3::ZERO,
            jumping: false,
            air_jumps_left: 0,
            coyote: 0.0,
            buffer: 0.0,
            wall_lock: 0.0,
            jump_was_held: false,
            ground: 0,
        }
    }
}

/// `CharacterEvent.kind`: a jump from the ground (or in coyote time).
pub const CHARACTER_JUMPED: u32 = 1;
/// `CharacterEvent.kind`: touched the ground after being in the air.
pub const CHARACTER_LANDED: u32 = 2;
/// `CharacterEvent.kind`: a jump off a wall.
pub const CHARACTER_WALL_JUMPED: u32 = 3;
/// `CharacterEvent.kind`: a jump in the air (PlatformerController.airJumps).
pub const CHARACTER_AIR_JUMPED: u32 = 4;
/// `CharacterEvent.kind`: left the ground without jumping (ran off an edge).
pub const CHARACTER_LEFT_GROUND: u32 = 5;
/// `CharacterEvent.kind`: hit a ceiling while rising.
pub const CHARACTER_BUMPED: u32 = 6;
/// `CharacterEvent.kind`: opposing solids crushed the character.
pub const CHARACTER_CRUSHED: u32 = 7;
/// `CharacterEvent.kind`: completed a step along the supporting surface.
pub const CHARACTER_FOOTSTEP: u32 = 8;

/// Something a CharacterController or PlatformerController did this step:
/// the hooks for dust, squash, sounds and camera kicks. Read the next tick.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.CharacterEvent")]
pub struct CharacterEvent {
    /// The character.
    pub entity: u64,
    /// CHARACTER_JUMPED 1, LANDED 2, WALL_JUMPED 3, AIR_JUMPED 4, LEFT_GROUND 5, BUMPED 6, CRUSHED 7, FOOTSTEP 8.
    #[reflect(min = 1, max = 8)]
    pub kind: u32,
    /// Support-relative speed for footsteps, otherwise vertical speed (negative on landing).
    #[reflect(unit = "m/s")]
    pub speed: f32,
}

/// A ragdoll over an og.Skeleton: a capsule body per bone with a parent,
/// joints with limits between them (ball joints with cone limits in 3D; in
/// 2D hinges about z, the bones rapier2d bodies in the xy plane at their
/// animated z, for a skeleton laid out in that plane), built from the
/// skeleton's rest pose. `weight` is where the pose comes from: 0 the
/// animation (the bodies follow it kinematically), 1 the physics (the
/// bodies are dynamic, starting with the animation's velocity); the pose
/// drawn blends between them over `blendTime`, both ways. The bodies are
/// world state (the og.physics state block), not entities.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Ragdoll")]
pub struct Ragdoll {
    /// Rig indices of dynamic bones; an empty list enables none.
    #[reflect(name = "boneMask")]
    pub bone_mask: og_core::List<u32, 64>,
    /// Joint motor restoring stiffness; zero disables position drive.
    #[reflect(name = "motorStiffness", min = 0, tunable)]
    pub motor_stiffness: f32,
    /// Joint motor velocity damping; zero disables it.
    #[reflect(name = "motorDamping", min = 0, tunable)]
    pub motor_damping: f32,
    /// Move the entity with the first simulated root bone.
    #[reflect(name = "driveTransform")]
    pub drive_transform: bool,
    /// Collision memberships and filters; zero disables contacts.
    pub layers: u32,
    pub mask: u32,
    /// 0 animated, 1 ragdoll. Set it to 1 on a hit; back to 0 to recover.
    #[reflect(min = 0, max = 1, tunable)]
    pub weight: f32,
    /// How long the blend between animation and physics takes, both ways.
    #[reflect(name = "blendTime", min = 0, unit = "s", default = 0.25, tunable)]
    pub blend_time: f32,
    /// The whole body's mass, shared by the bones by length.
    #[reflect(min = 0.1, unit = "kg", default = 60, tunable)]
    pub mass: f32,
    /// A bone capsule's radius as a fraction of its length.
    #[reflect(min = 0.01, max = 1, default = 0.22, tunable)]
    pub thickness: f32,
    /// How far each joint bends from the rest pose.
    #[reflect(
        name = "jointLimit",
        min = 0,
        max = 3.1,
        unit = "rad",
        default = 0.9,
        tunable
    )]
    pub joint_limit: f32,
    /// How much of their motion the bones lose per second.
    #[reflect(min = 0, max = 20, unit = "1/s", default = 0.6, tunable)]
    pub damping: f32,
    /// An impulse given to every bone when weight first goes up (a hit).
    #[reflect(unit = "N*s")]
    pub impulse: Vec3,
    /// Written: the blend in use (0 animation .. 1 physics).
    pub blend: f32,
}

impl Default for Ragdoll {
    fn default() -> Self {
        Ragdoll {
            bone_mask: Default::default(),
            motor_stiffness: 0.0,
            motor_damping: 0.0,
            drive_transform: false,
            layers: 0,
            mask: 0,
            weight: 0.0,
            blend_time: 0.25,
            mass: 60.0,
            thickness: 0.22,
            joint_limit: 0.9,
            damping: 0.6,
            impulse: Vec3::ZERO,
            blend: 0.0,
        }
    }
}
