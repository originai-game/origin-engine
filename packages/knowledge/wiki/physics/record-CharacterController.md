<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-CharacterController"></a>

### `og.CharacterController` (component)

A kinematic character (3D, or top-down 2D): the entity's capsule (or any og.Collider) moved by `move` each tick, sliding along walls, climbing slopes up to `maxSlope` and steps up to `stepHeight`, snapped to the ground, carried by the moving platform it stands on and falling by gravity. It keeps `skin` off every surface. What blocks it is every solid collider its og.Collider's `layers` and `mask` interact with, as for bodies. It needs an og.Transform and an og.Collider; the step makes it a kinematic body that pushes dynamic bodies (`pushBodies`, `pushStrength`).

Also known as: player controller, kinematic character, Unity CharacterController, Godot CharacterBody3D

Token `og.CharacterController`, registered under the schema name `og.CharacterController`; its value type is `CharacterController`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mass` | `number` | `0` | ≥ 0 | `kg` | — | Virtual mass in kg for contact-point pushing and weight. Zero pushes nothing. |
| `addVelocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | — | Velocity added once next step, then cleared: knockback or a spring. |
| `rootDelta` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Animation displacement consumed once by the character sweep, including vertical travel; cleared after the move. |
| `up` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Walking and jumping up axis; normalized when nonzero. Zero derives up opposite Physics.gravity each step; zero world gravity supplies no inferred up. |
| `jumpBuffer` | `number` | `0` | ≥ 0 | `s` | — | Seconds a jump press remains buffered. Zero disables buffering, not rising-edge jumps. |
| `platformInherit` | `number` | `0` | 0 … 1 | — | — | Share of supporting platform velocity retained on leaving it; zero inherits none. |
| `buffer` | `number` | `0` | — | — | read only | Written: unconsumed jump buffer time. |
| `inheritedVelocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | read only | Written: retained inertia from airborne vertical motion, knockback and platforms. |
| `groundBody` | `Entity` | `0` | — | — | read only | Written: supporting collider parent body, including compound platforms. |
| `groundPoint` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only, worldspace `world` | Written: supporting contact point in world space. |
| `groundPosition` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only, worldspace `world` | Written: supporting frame position at the last controller move. |
| `groundQuaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | read only | Written: supporting frame rotation at the last controller move. |
| `move` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | — | Wanted world-space velocity across the ground. The up-axis component is ignored while walking, or used as a swimming stroke with og.Buoyancy. With gravityScale zero or no explicit or gravity-derived up, all components move freely. Set it every tick. |
| `jump` | `boolean` | `false` | — | — | — | Held to jump: a jump starts on the tick it becomes true while grounded (or in coyote time). |
| `jumpSpeed` | `number` | `6` | ≥ 0 | `mps` | tunable | The upward speed of a jump. |
| `gravityScale` | `number` | `1` | 0 … 10 | — | tunable | Multiplies og.Physics.gravity; 0 for top-down movement in any direction. |
| `maxSlope` | `number` | `45` | 0 … 89 | `deg` | tunable | The steepest slope it walks up. |
| `stepHeight` | `number` | `0.3` | ≥ 0 | `m` | tunable | The highest step it climbs without jumping: the ground beyond the step at most this over the ground it stands on (0: none). |
| `snapDistance` | `number` | `0.2` | ≥ 0 | `m` | tunable | How far below it the ground still holds it (stairs down, slopes): 0 lets it leave every edge. |
| `skin` | `number` | `0.02` | ≥ 0.001 | `m` | — | The gap kept between it and every surface. |
| `coyoteTime` | `number` | `0.1` | ≥ 0 | `s` | tunable | After leaving an edge, a jump still starts within this time. |
| `maxFallSpeed` | `number` | `40` | ≥ 0 | `mps` | tunable | The fastest fall. |
| `pushBodies` | `boolean` | `true` | — | — | — | Push dynamic bodies it walks into, with at most `pushStrength`. |
| `pushStrength` | `number` | `1000` | ≥ 0 | `newton` | tunable | Maximum side-push force: contacts share an impulse budget of this times dt, using virtual mass and dynamic contact-point effective mass. Standing weight is applied separately. Zero disables all pushing, as mass zero or pushBodies false does. |
| `waterSpeed` | `number` | `0.5` | 0 … 1 | `ratio` | tunable | The share of `move` it makes fully under water, with og.Buoyancy beside it: wading and swimming slow it by how much of it is under. |
| `grounded` | `boolean` | `false` | — | — | read only | Written: standing on walkable ground after the step. |
| `sliding` | `boolean` | `false` | — | — | read only | Written: sliding down a slope steeper than maxSlope. |
| `velocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | read only | Written: the velocity it moved at this tick (the platform's carry included). |
| `groundNormal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only | Written: the ground's normal (zero in the air). |
| `coyote` | `number` | `0` | — | — | read only | Written: seconds left in which a jump may still start (coyote time). |
| `jumpWasHeld` | `boolean` | `false` | — | — | read only | Written: `jump` as the last step saw it (a jump starts on its rising edge). |
| `ground` | `Entity` | `0` | — | — | read only | Written: the entity it stands on (0 in the air); a moving one carries it. |

```rust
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
    /// Animation displacement consumed once by the character sweep, including vertical travel; cleared after the move.
    #[og::unit(m)]
    pub rootDelta: Vector3,
    /// Walking and jumping up axis; normalized when nonzero. Zero derives up opposite Physics.gravity each step; zero world gravity supplies no inferred up.
    pub up: Vector3,
    /// Seconds a jump press remains buffered. Zero disables buffering, not rising-edge jumps.
    #[og::min(0)]
    #[og::unit(s)]
    pub jumpBuffer: f32,
    /// Share of supporting platform velocity retained on leaving it; zero inherits none.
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
```

<sub>Module `physics` line 612</sub>
