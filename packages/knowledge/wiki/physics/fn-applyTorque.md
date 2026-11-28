<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-applyTorque"></a>

### `og.physics.applyTorque`

Turn a dynamic body with a torque (N·m about each world axis; 2D uses z) over the next physics step, as applyForce: call it every tick for a steady twist.

```ts
og.physics.applyTorque(world: World, entity: Entity, torque: Vector3): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The body's entity (an og.RigidBody). |
| `torque` | `Vector3` | no | The torque in newton-metres. |

**Returns** `Result<void>`: Refused for an entity without an og.RigidBody, or a torque that is not finite.

Binding symbol `og_physics_apply_torque` · publish builds: kept

```rust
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
```

<sub>Module `physics` line 2749</sub>
