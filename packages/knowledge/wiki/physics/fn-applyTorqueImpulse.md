<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-applyTorqueImpulse"></a>

### `og.physics.applyTorqueImpulse`

Give a dynamic body an angular impulse (N·m·s about each world axis; 2D uses z): its spin changes at once, as applyImpulse.

```ts
og.physics.applyTorqueImpulse(world: World, entity: Entity, torque: Vector3): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The body's entity (an og.RigidBody). |
| `torque` | `Vector3` | no | The angular impulse in newton-metre-seconds. |

**Returns** `Result<void>`: Refused for an entity without an og.RigidBody, or a value that is not finite.

Binding symbol `og_physics_apply_torque_impulse` · publish builds: kept

```rust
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
```

<sub>Module `physics` line 2774</sub>
