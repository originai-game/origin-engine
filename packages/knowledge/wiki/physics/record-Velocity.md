<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Velocity"></a>

### `og.Velocity` (component)

Linear and angular velocity. Written for dynamic bodies every tick (added to them by the step when missing); a kinematic body moves by it each tick (never added, never written). Set it to launch or stop a body; push one with og.physics.applyForce, applyImpulse, applyTorque or applyTorqueImpulse.

Token `og.Velocity`, registered under the schema name `og.Velocity`; its value type is `Velocity`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `linear` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | tunable | The linear velocity (2D uses x and y). |
| `angular` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `radps` | tunable | The angular velocity about each axis (2D uses z). |

```rust
/// Linear and angular velocity. Written for dynamic bodies every tick (added to them by the step when missing); a kinematic body moves by it each tick (never added, never written). Set it to launch or stop a body; push one with og.physics.applyForce, applyImpulse, applyTorque or applyTorqueImpulse.
#[og::component]
pub struct Velocity {
    /// The linear velocity (2D uses x and y).
    #[og::unit(mps)]
    #[og::tunable]
    pub linear: Vector3,
    /// The angular velocity about each axis (2D uses z).
    #[og::unit(radps)]
    #[og::tunable]
    pub angular: Vector3,
}
```

<sub>Module `physics` line 286</sub>
