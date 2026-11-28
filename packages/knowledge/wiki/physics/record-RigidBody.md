<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-RigidBody"></a>

### `og.RigidBody` (component)

A body the physics step simulates. It needs an og.Transform and usually has an og.Collider; a dynamic body without an og.Velocity gets one.

Changing a RigidBody, a Collider or Transform.scale rebuilds the body (it loses its contacts' warm starts); a Transform or Velocity that game code changed moves it (a teleport).

Also known as: physics body, Rigidbody, RigidBody3D, dynamic body, kinematic body

Token `og.RigidBody`, registered under the schema name `og.RigidBody`; its value type is `RigidBody`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `RigidBodyType` | `"dynamic"` | — | — | label “Kind” | dynamic is simulated, fixed is not moved by the solver, kinematic follows Velocity and Transform writes. |
| `mass` | `number` | `0` | ≥ 0 | `kg` | tunable | Mass; 0 derives it from the collider's density and volume. |
| `linearDamping` | `number` | `0` | 0 … 100 | `perSecond` | tunable | How fast linear velocity decays (0: none). |
| `angularDamping` | `number` | `0` | 0 … 100 | `perSecond` | tunable | How fast angular velocity decays (0: none). |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies Physics.gravity for this body: 0 floats, 1 is normal. |
| `lock` | `number` | `0` | 0 … 63 | — | — | Locked axes, a sum of the LOCK_* bits: 1, 2, 4 no translation along x, y, z; 8, 16, 32 no rotation about x, y, z (2D uses 1, 2 and 32). |
| `ccd` | `boolean` | `false` | — | — | — | Enable continuous collision detection for fast small bodies that must not tunnel. |
| `centerOfMass` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | tunable | Moves the centre of mass from where the collider puts it (its shape's centre), in the entity's own frame and scaled by og.Transform.scale like Collider.offset; the inertia stays the shape's. Needs an og.Collider. |
| `airDrag` | `number` | `0` | 0 … 100 | `perSecond` | tunable | How fast the air carries the body (0: not at all): its velocity closes on the air's where it is, og.Wind and every og.WindMotor reaching it. In still air it slows the body like linearDamping. |
| `canSleep` | `boolean` | `true` | — | — | — | Whether the body may sleep when Physics.sleepTicks is set. A body sleeps only with every dynamic body it touches, so false keeps it and what touches it awake (a player's ball, a body game code moves every tick). |
| `sleeping` | `boolean` | `false` | — | — | — | Written: true while the body sleeps (Physics.sleepTicks). Write false to wake it; physics then writes it back as the body is. |
| `dominance` | `number` | `0` | -127 … 127 | — | tunable | Dominance group (-127..=127): a body in a higher group treats bodies in lower groups as having zero mass during contact resolution. |
| `enabled` | `boolean` | `true` | — | — | — | Whether this body participates in simulation and collision. |
| `gyroscopic` | `boolean` | `true` | — | — | — | Enable gyroscopic torque (Dzhanibekov effect / spinning-top stability, 3D only). |
| `additionalSolverIterations` | `number` | `0` | 0 … 32 | — | — | Extra solver iterations applied to islands containing this body. |

```rust
/// A body the physics step simulates. It needs an og.Transform and usually has an og.Collider; a dynamic body without an og.Velocity gets one.
/// Changing a RigidBody, a Collider or Transform.scale rebuilds the body (it loses its contacts' warm starts); a Transform or Velocity that game code changed moves it (a teleport).
#[og::aliases("physics body, Rigidbody, RigidBody3D, dynamic body, kinematic body")]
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
    /// Enable continuous collision detection for fast small bodies that must not tunnel.
    pub ccd: bool,
    /// Moves the centre of mass from where the collider puts it (its shape's centre), in the entity's own frame and scaled by og.Transform.scale like Collider.offset; the inertia stays the shape's. Needs an og.Collider.
    #[og::unit(m)]
    #[og::tunable]
    pub centerOfMass: Vector3,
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
```

<sub>Module `physics` line 58</sub>
