<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-PlatformerController"></a>

### `og.PlatformerController` (component)

A 2D platformer character (the 2D profile): run, jump and fall with designer units (jump height and time to apex, not gravity), coyote time, jump buffering, variable jump height, apex hang, air jumps, wall slide and wall jump, one-way platforms (`oneWayMask`; hold `down` to drop through), moving platforms and corner correction. What blocks it is every solid collider its og.Collider's `layers` and `mask` interact with, as for bodies. It needs an og.Transform and an og.Collider (a box or capsule); it becomes a kinematic body that pushes dynamic bodies (`pushBodies`, `pushStrength`).

Token `og.PlatformerController`, registered under the schema name `og.PlatformerController`; its value type is `PlatformerController`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mass` | `number` | `0` | ≥ 0 | `kg` | — | Virtual mass in kg for contact-point pushing and weight. Zero pushes nothing. |
| `platformInherit` | `number` | `0` | 0 … 1 | — | — | Share of supporting platform velocity retained on leaving it; zero inherits none. |
| `wallCoyoteTime` | `number` | `0` | ≥ 0 | `s` | — | Seconds a wall jump remains available after leaving the wall; zero disables it. |
| `wallCoyote` | `number` | `0` | — | — | read only | Written: wall coyote time remaining. |
| `lastWall` | `number` | `0` | — | — | read only | Written: last contacted wall side, for wall coyote time. |
| `groundBody` | `Entity` | `0` | — | — | read only | Written: supporting collider parent body. |
| `groundPoint` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only, worldspace `world` | Written: supporting contact point in world space. |
| `groundPosition` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only, worldspace `world` | Written: supporting frame position at the last controller move. |
| `groundQuaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | read only | Written: supporting frame rotation at the last controller move. |
| `droppingThrough` | `Entity` | `0` | — | — | read only | Written: only this one-way entity is ignored until the character bounds clear it; replaces dropTime. |
| `run` | `number` | `0` | -1 … 1 | — | — | The run input, -1 (left) to 1 (right). Set it every tick. |
| `jump` | `boolean` | `false` | — | — | — | Held to jump: a press is buffered for jumpBuffer; releasing while rising cuts the jump. |
| `down` | `boolean` | `false` | — | — | — | Held to drop through a one-way platform. |
| `addVelocity` | `Vector2` | `{ x: 0, y: 0 }` | — | `mps` | — | A velocity change to take on the next step (a knock-back, a spring, a recoil): added to `velocity`, then set back to zero. One with an upward y leaves the ground; the run's acceleration and gravity act on the result from then on. |
| `maxSpeed` | `number` | `8` | ≥ 0 | `mps` | tunable | The top running speed. |
| `acceleration` | `number` | `70` | ≥ 0 | `mps2` | tunable | How fast it reaches maxSpeed on the ground. |
| `deceleration` | `number` | `80` | ≥ 0 | `mps2` | tunable | How fast it stops on the ground without input. |
| `airAcceleration` | `number` | `45` | ≥ 0 | `mps2` | tunable | Acceleration in the air. |
| `airDeceleration` | `number` | `25` | ≥ 0 | `mps2` | tunable | Deceleration in the air without input. |
| `jumpHeight` | `number` | `3.2` | ≥ 0 | `m` | tunable | How high a full jump goes. |
| `timeToApex` | `number` | `0.4` | ≥ 0.05 | `s` | tunable | How long a full jump takes to reach its height (sets gravity and the jump speed). |
| `fallGravity` | `number` | `1.8` | ≥ 0 | — | tunable | Gravity multiplier while falling (snappier landings above 1). |
| `jumpCut` | `number` | `2.5` | ≥ 1 | — | tunable | Gravity multiplier while rising with jump released (variable jump height; 1 disables it). |
| `apexGravity` | `number` | `0.6` | 0 … 1 | — | tunable | Gravity multiplier near the apex while jump is held (hang time; 1 disables it). |
| `apexThreshold` | `number` | `1.5` | ≥ 0 | `mps` | tunable | The vertical speed below which the apex multiplier applies. |
| `maxFallSpeed` | `number` | `20` | ≥ 0 | `mps` | tunable | The fastest fall. |
| `coyoteTime` | `number` | `0.1` | ≥ 0 | `s` | tunable | After running off an edge, a jump still starts within this time. |
| `jumpBuffer` | `number` | `0.12` | ≥ 0 | `s` | tunable | A jump pressed this long before landing starts on landing. |
| `airJumps` | `number` | `0` | 0 … 8 | — | — | Extra jumps in the air (1: a double jump). |
| `wallJumps` | `boolean` | `true` | — | — | — | Slide down walls it pushes against (and jump off them). |
| `wallSlideSpeed` | `number` | `3` | ≥ 0 | `mps` | tunable | The fastest slide down a wall. |
| `wallJump` | `Vector2` | `{ x: 8, y: 12 }` | — | `mps` | tunable | A wall jump's velocity: x away from the wall, y up. |
| `wallJumpLock` | `number` | `0.14` | ≥ 0 | `s` | tunable | After a wall jump, the run input is ignored for this long (so it leaves the wall). |
| `oneWayMask` | `number` | `0` | — | — | — | The collision layers that are one-way platforms (solid from above only), as bits. |
| `cornerCorrection` | `number` | `0.15` | ≥ 0 | `m` | tunable | How far a rising jump that clips a ceiling corner is nudged sideways past it (0: never). |
| `maxSlope` | `number` | `50` | 0 … 89 | `deg` | tunable | The steepest slope it runs up. |
| `snapDistance` | `number` | `0.1` | ≥ 0 | `m` | tunable | How far below it the ground still holds it (slopes, small drops). |
| `skin` | `number` | `0.01` | ≥ 0.001 | `m` | — | The gap kept between it and every surface. |
| `pushBodies` | `boolean` | `true` | — | — | — | Push dynamic bodies it runs into, with at most `pushStrength`. |
| `pushStrength` | `number` | `1000` | ≥ 0 | `newton` | tunable | The most force it pushes with: each tick the bodies it runs into share an impulse of at most this times the tick's length (mass times the speed it asks of them, capped). 0 leaves every body where it is, as `pushBodies` false does. |
| `waterSpeed` | `number` | `0.5` | 0 … 1 | `ratio` | tunable | The share of `maxSpeed` it reaches fully under water, with og.Buoyancy beside it: wading and swimming slow it by how much of it is under. |
| `grounded` | `boolean` | `false` | — | — | read only | Written: standing on ground after the step. |
| `onWall` | `number` | `0` | -1 … 1 | — | read only | Written: -1 sliding on a wall to its left, 1 to its right, 0 none. |
| `facing` | `number` | `1` | -1 … 1 | — | read only | Written: -1 facing left, 1 right (the last run direction). |
| `velocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | read only | Written: the velocity after the step (the platform's carry excluded). |
| `jumping` | `boolean` | `false` | — | — | read only | Written: rising from a jump (until the apex or a release cut). |
| `airJumpsLeft` | `number` | `0` | — | — | read only | Written: air jumps left before landing. |
| `coyote` | `number` | `0` | — | — | read only | Written: seconds of coyote time left. |
| `buffer` | `number` | `0` | — | — | read only | Written: seconds a buffered jump press stays valid. |
| `wallLock` | `number` | `0` | — | — | read only | Written: seconds the run input stays locked after a wall jump. |
| `jumpWasHeld` | `boolean` | `false` | — | — | read only | Written: `jump` as the last step saw it. |
| `ground` | `Entity` | `0` | — | — | read only | Written: the entity it stands on (0 in the air); a moving one carries it. |

```rust
/// A 2D platformer character (the 2D profile): run, jump and fall with designer units (jump height and time to apex, not gravity), coyote time, jump buffering, variable jump height, apex hang, air jumps, wall slide and wall jump, one-way platforms (`oneWayMask`; hold `down` to drop through), moving platforms and corner correction. What blocks it is every solid collider its og.Collider's `layers` and `mask` interact with, as for bodies. It needs an og.Transform and an og.Collider (a box or capsule); it becomes a kinematic body that pushes dynamic bodies (`pushBodies`, `pushStrength`).
#[og::component]
pub struct PlatformerController {
    /// Virtual mass in kg for contact-point pushing and weight. Zero pushes nothing.
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// Share of supporting platform velocity retained on leaving it; zero inherits none.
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
```

<sub>Module `physics` line 752</sub>
