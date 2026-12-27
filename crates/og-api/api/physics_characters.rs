#![og::part(physics)]

/// One-shot velocity operation consumed by CharacterController or PlatformerController next step.
pub enum VelocityOp {
    /// No velocity operation.
    none,
    /// Add `velocityArg` to velocity.
    add,
    /// Replace full velocity with `velocityArg`.
    set,
    /// Replace horizontal X velocity with `velocityArg.x`.
    setX,
    /// Replace vertical Y velocity with `velocityArg.y`.
    setY,
    /// Replace horizontal XZ velocity with `velocityArg.x`/`z`.
    setXZ,
}

/// Column storage for `VelocityOp` (`Uint32Array`).
#[og::column(array = Uint32Array, stride = 1, value = VelocityOp)]
pub struct VelocityOp;

/// A kinematic character (3D, or top-down 2D): the entity's capsule (or any og.Collider) moved by `move` each tick, sliding along walls, climbing slopes up to `maxSlope` and steps up to `stepHeight`, snapped to the ground, carried by the moving platform it stands on and falling by gravity. It keeps `skin` off every surface. What blocks it is every solid collider its og.Collider's `layers` and `mask` interact with, as for bodies. It needs an og.Transform and an og.Collider; the step makes it a kinematic body that pushes dynamic bodies (`pushBodies`, `pushStrength`).
#[og::aliases(
    "player controller, kinematic character, Unity CharacterController, Godot CharacterBody3D"
)]
#[og::component]
pub struct CharacterController {
    /// Virtual mass in kg for contact-point pushing and weight. Zero pushes nothing.
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// Velocity added once next step, then cleared: knockback or a spring.
    #[og::unit(mps)]
    pub addVelocity: Vector3,
    /// One-shot velocity operation consumed next step, then reset to `none`.
    pub velocityOp: VelocityOp,
    /// Operand vector for `velocityOp`, reset to zero after consumption.
    #[og::unit(mps)]
    pub velocityArg: Vector3,
    /// Animation displacement consumed once by the character sweep, including vertical travel; cleared after the move.
    #[og::unit(m)]
    pub rootDelta: Vector3,
    /// Walking and jumping up axis; normalized when nonzero. Zero derives up opposite Physics.gravity each step; zero world gravity supplies no inferred up.
    pub up: Vector3,
    /// Seconds a jump press remains buffered. Zero disables buffering, not rising-edge jumps.
    #[og::min(0)]
    #[og::unit(s)]
    pub jumpBuffer: f32,
    /// Share of supporting platform velocity retained on leaving it (default 1); zero inherits none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub platformInherit: f32,
    /// Written: unconsumed jump buffer time.
    #[og::readonly]
    pub buffer: f32,
    /// Written: retained inertia from airborne vertical motion, knockback and platforms.
    #[og::unit(mps)]
    #[og::readonly]
    pub inheritedVelocity: Vector3,
    /// Written: supporting collider parent body, including compound platforms.
    #[og::readonly]
    pub groundBody: Entity,
    /// Written: supporting contact point in world space.
    #[og::worldspace(world)]
    #[og::readonly]
    pub groundPoint: Vector3,
    /// Written: supporting frame position at the last controller move.
    #[og::worldspace(world)]
    #[og::readonly]
    pub groundPosition: Vector3,
    /// Written: supporting frame rotation at the last controller move.
    #[og::readonly]
    pub groundQuaternion: Quaternion,
    /// Wanted world-space velocity across the ground. The up-axis component is ignored while walking, or used as a swimming stroke with og.Buoyancy. With gravityScale zero or no explicit or gravity-derived up, all components move freely. Set it every tick.
    #[og::unit(mps)]
    pub r#move: Vector3,
    /// Held to jump: a jump starts on the tick it becomes true while grounded (or in coyote time).
    pub jump: bool,
    /// The upward speed of a jump.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub jumpSpeed: f32,
    /// Multiplies og.Physics.gravity; 0 for top-down movement in any direction.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// The steepest slope it walks up.
    #[og::default(45)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    #[og::tunable]
    pub maxSlope: f32,
    /// The highest step it climbs without jumping: the ground beyond the step at most this over the ground it stands on (0: none).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub stepHeight: f32,
    /// How far below it the ground still holds it (stairs down, slopes): 0 lets it leave every edge.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub snapDistance: f32,
    /// The gap kept between it and every surface.
    #[og::default(0.02)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub skin: f32,
    /// After leaving an edge, a jump still starts within this time.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub coyoteTime: f32,
    /// The fastest fall.
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxFallSpeed: f32,
    /// Push dynamic bodies it walks into, with at most `pushStrength`.
    #[og::default(true)]
    pub pushBodies: bool,
    /// Maximum side-push force: contacts share an impulse budget of this times dt, using virtual mass and dynamic contact-point effective mass. Standing weight is applied separately. Zero disables all pushing, as mass zero or pushBodies false does.
    #[og::default(1000)]
    #[og::min(0)]
    #[og::unit(newton)]
    #[og::tunable]
    pub pushStrength: f32,
    /// The share of `move` it makes fully under water, with og.Buoyancy beside it: wading and swimming slow it by how much of it is under.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub waterSpeed: f32,
    /// Metres along the ground per CHARACTER_FOOTSTEP. Zero disables it. Moving platforms and conveyors do not count.
    #[og::min(0)]
    #[og::unit(m)]
    pub stepLength: f32,
    /// Hold the feet of its humanoid (the og.Skeleton on it or on its child) on the ground, as an og.FootLock on each foot with this `stepHeight` does: planted feet do not slide, and bend to slopes and steps. An og.FootLock on that skeleton takes over both feet; bones not named as a humanoid's, or an og.Gait, are left alone. false: the feet stay where the clips put them.
    #[og::default(true)]
    pub footLock: bool,
    /// Written: fraction of the step completed. Resets in the air or when disabled.
    #[og::readonly]
    #[og::min(0)]
    #[og::max(1)]
    pub stepPhase: f32,
    /// Written: standing on walkable ground after the step.
    #[og::readonly]
    pub grounded: bool,
    /// Written: sliding down a slope steeper than maxSlope.
    #[og::readonly]
    pub sliding: bool,
    /// Written: the velocity it moved at this tick (the platform's carry included).
    #[og::unit(mps)]
    #[og::readonly]
    pub velocity: Vector3,
    /// Written: the ground's normal (zero in the air).
    #[og::readonly]
    pub groundNormal: Vector3,
    /// Written: seconds left in which a jump may still start (coyote time).
    #[og::readonly]
    pub coyote: f32,
    /// Written: `jump` as the last step saw it (a jump starts on its rising edge).
    #[og::readonly]
    pub jumpWasHeld: bool,
    /// Written: the entity it stands on (0 in the air); a moving one carries it.
    #[og::readonly]
    pub ground: Entity,
}

/// A 2D platformer character (the 2D profile): run, jump and fall with designer units (jump height and time to apex, not gravity), coyote time, jump buffering, variable jump height, apex hang, air jumps, wall slide and wall jump, one-way platforms (`oneWayMask`; hold `down` to drop through), moving platforms and corner correction. What blocks it is every solid collider its og.Collider's `layers` and `mask` interact with, as for bodies. It needs an og.Transform and an og.Collider (a box or capsule); it becomes a kinematic body that pushes dynamic bodies (`pushBodies`, `pushStrength`).
#[og::component]
pub struct PlatformerController {
    /// Virtual mass in kg for contact-point pushing and weight. Zero pushes nothing.
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// Share of supporting platform velocity retained on leaving it (default 1); zero inherits none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub platformInherit: f32,
    /// Seconds a wall jump remains available after leaving the wall; zero disables it.
    #[og::min(0)]
    #[og::unit(s)]
    pub wallCoyoteTime: f32,
    /// Written: wall coyote time remaining.
    #[og::readonly]
    pub wallCoyote: f32,
    /// Written: last contacted wall side, for wall coyote time.
    #[og::readonly]
    pub lastWall: i32,
    /// Written: supporting collider parent body.
    #[og::readonly]
    pub groundBody: Entity,
    /// Written: supporting contact point in world space.
    #[og::worldspace(world)]
    #[og::readonly]
    pub groundPoint: Vector3,
    /// Written: supporting frame position at the last controller move.
    #[og::worldspace(world)]
    #[og::readonly]
    pub groundPosition: Vector3,
    /// Written: supporting frame rotation at the last controller move.
    #[og::readonly]
    pub groundQuaternion: Quaternion,
    /// Written: only this one-way entity is ignored until the character bounds clear it; replaces dropTime.
    #[og::readonly]
    pub droppingThrough: Entity,
    /// The run input, -1 (left) to 1 (right). Set it every tick.
    #[og::min(-1)]
    #[og::max(1)]
    pub run: f32,
    /// Held to jump: a press is buffered for jumpBuffer; releasing while rising cuts the jump.
    pub jump: bool,
    /// Held to drop through a one-way platform.
    pub down: bool,
    /// A velocity change to take on the next step (a knock-back, a spring, a recoil): added to `velocity`, then set back to zero. One with an upward y leaves the ground; the run's acceleration and gravity act on the result from then on.
    #[og::unit(mps)]
    pub addVelocity: Vector2,
    /// One-shot velocity operation consumed next step, then reset to `none`.
    pub velocityOp: VelocityOp,
    /// Operand vector for `velocityOp`, reset to zero after consumption.
    #[og::unit(mps)]
    pub velocityArg: Vector2,
    /// The top running speed.
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxSpeed: f32,
    /// How fast it reaches maxSpeed on the ground.
    #[og::default(70)]
    #[og::min(0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub acceleration: f32,
    /// How fast it stops on the ground without input.
    #[og::default(80)]
    #[og::min(0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub deceleration: f32,
    /// Acceleration in the air.
    #[og::default(45)]
    #[og::min(0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub airAcceleration: f32,
    /// Deceleration in the air without input.
    #[og::default(25)]
    #[og::min(0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub airDeceleration: f32,
    /// How high a full jump goes.
    #[og::default(3.2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub jumpHeight: f32,
    /// How long a full jump takes to reach its height (sets gravity and the jump speed).
    #[og::default(0.4)]
    #[og::min(0.05)]
    #[og::unit(s)]
    #[og::tunable]
    pub timeToApex: f32,
    /// Gravity multiplier while falling (snappier landings above 1).
    #[og::default(1.8)]
    #[og::min(0)]
    #[og::tunable]
    pub fallGravity: f32,
    /// Gravity multiplier while rising with jump released (variable jump height; 1 disables it).
    #[og::default(2.5)]
    #[og::min(1)]
    #[og::tunable]
    pub jumpCut: f32,
    /// Gravity multiplier near the apex while jump is held (hang time; 1 disables it).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub apexGravity: f32,
    /// The vertical speed below which the apex multiplier applies.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub apexThreshold: f32,
    /// The fastest fall.
    #[og::default(20)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxFallSpeed: f32,
    /// After running off an edge, a jump still starts within this time.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub coyoteTime: f32,
    /// A jump pressed this long before landing starts on landing.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub jumpBuffer: f32,
    /// Extra jumps in the air (1: a double jump).
    #[og::min(0)]
    #[og::max(8)]
    pub airJumps: u32,
    /// Slide down walls it pushes against (and jump off them).
    #[og::default(true)]
    pub wallJumps: bool,
    /// The fastest slide down a wall.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wallSlideSpeed: f32,
    /// A wall jump's velocity: x away from the wall, y up.
    #[og::default(8, 12)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wallJump: Vector2,
    /// After a wall jump, the run input is ignored for this long (so it leaves the wall).
    #[og::default(0.14)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub wallJumpLock: f32,
    /// The collision layers that are one-way platforms (solid from above only), as bits.
    pub oneWayMask: u32,
    /// How far a rising jump that clips a ceiling corner is nudged sideways past it (0: never).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub cornerCorrection: f32,
    /// The steepest slope it runs up.
    #[og::default(50)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    #[og::tunable]
    pub maxSlope: f32,
    /// How far below it the ground still holds it (slopes, small drops).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub snapDistance: f32,
    /// The gap kept between it and every surface.
    #[og::default(0.01)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub skin: f32,
    /// Push dynamic bodies it runs into, with at most `pushStrength`.
    #[og::default(true)]
    pub pushBodies: bool,
    /// The most force it pushes with: each tick the bodies it runs into share an impulse of at most this times the tick's length (mass times the speed it asks of them, capped). 0 leaves every body where it is, as `pushBodies` false does.
    #[og::default(1000)]
    #[og::min(0)]
    #[og::unit(newton)]
    #[og::tunable]
    pub pushStrength: f32,
    /// The share of `maxSpeed` it reaches fully under water, with og.Buoyancy beside it: wading and swimming slow it by how much of it is under.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub waterSpeed: f32,
    /// Written: standing on ground after the step.
    #[og::readonly]
    pub grounded: bool,
    /// Written: -1 sliding on a wall to its left, 1 to its right, 0 none.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::readonly]
    pub onWall: i32,
    /// Written: -1 facing left, 1 right (the last run direction).
    #[og::default(1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::readonly]
    pub facing: i32,
    /// Written: the velocity after the step (the platform's carry excluded).
    #[og::unit(mps)]
    #[og::readonly]
    pub velocity: Vector3,
    /// Written: rising from a jump (until the apex or a release cut).
    #[og::readonly]
    pub jumping: bool,
    /// Written: air jumps left before landing.
    #[og::readonly]
    pub airJumpsLeft: u32,
    /// Written: seconds of coyote time left.
    #[og::readonly]
    pub coyote: f32,
    /// Written: seconds a buffered jump press stays valid.
    #[og::readonly]
    pub buffer: f32,
    /// Written: seconds the run input stays locked after a wall jump.
    #[og::readonly]
    pub wallLock: f32,
    /// Written: `jump` as the last step saw it.
    #[og::readonly]
    pub jumpWasHeld: bool,
    /// Written: the entity it stands on (0 in the air); a moving one carries it.
    #[og::readonly]
    pub ground: Entity,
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

/// `CharacterEvent.kind`: opposing solid surfaces crushed the character.
pub const CHARACTER_CRUSHED: u32 = 7;

/// `CharacterEvent.kind`: a grounded stride. Use the controller's groundPoint, groundNormal and groundBody for sound, ripples and dust. At most one per tick.
pub const CHARACTER_FOOTSTEP: u32 = 8;

/// Something a CharacterController or PlatformerController did this step: the hooks for dust, squash, sounds and camera kicks. Read the next tick: the controllers move in the physics step, after the game's systems, so a jump pressed in tick T moves the character in T and its CHARACTER_JUMPED is read in T + 1.
#[og::event]
pub struct CharacterEvent {
    /// The character.
    pub entity: Entity,
    /// CHARACTER_JUMPED 1, LANDED 2, WALL_JUMPED 3, AIR_JUMPED 4, LEFT_GROUND 5, BUMPED 6, CRUSHED 7, FOOTSTEP 8.
    #[og::min(0)]
    #[og::max(8)]
    pub kind: u32,
    /// Support-relative speed for footsteps, otherwise vertical speed (negative on landing).
    #[og::unit(mps)]
    pub speed: f32,
}

/// Resize a character capsule after checking headroom and the final volume. Keeps its feet fixed by adjusting Collider.offset, preserves body velocity and joints, and returns false without changing anything when blocked. Works in both physics profiles, inside a system or between ticks; inside a system read Transform, Parent and the controller and write Collider.
#[og::returns(
    "True when resized, false when blocked; refused for invalid sizes or a non-capsule/non-controller entity."
)]
pub fn resizeCharacter(
    /// The world.
    world: World,
    /// An entity with CharacterController or PlatformerController and a capsule Collider.
    entity: Entity,
    /// New cylindrical segment height (as Collider.height), excluding caps; finite and >= 0.
    height: f32,
    /// New capsule radius; finite and > 0.
    radius: f32,
) -> Result<bool> {
}
