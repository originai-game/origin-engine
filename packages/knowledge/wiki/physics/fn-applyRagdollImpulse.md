<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-applyRagdollImpulse"></a>

### `og.physics.applyRagdollImpulse`

Apply a world-space impulse at a world-space point to one dynamic ragdoll bone.

```ts
og.physics.applyRagdollImpulse(world: World, entity: Entity, boneIndex: number, impulse: Vector3, point: Vector3): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The ragdoll owner. |
| `boneIndex` | `number` | no | The bone in rig order. |
| `impulse` | `Vector3` | no | Impulse in N*s. |
| `point` | `Vector3` | no | World-space application point. |

**Returns** `Result<void>`: Refused for an absent or non-dynamic bone or nonfinite input.

Binding symbol `og_physics_apply_ragdoll_impulse` · publish builds: kept

```rust
/// Apply a world-space impulse at a world-space point to one dynamic ragdoll bone.
#[og::returns("Refused for an absent or non-dynamic bone or nonfinite input.")]
pub fn applyRagdollImpulse(
    /// The world.
    world: World,
    /// The ragdoll owner.
    entity: Entity,
    /// The bone in rig order.
    boneIndex: u32,
    /// Impulse in N*s.
    impulse: Vector3,
    /// World-space application point.
    point: Vector3,
) -> Result<Void> {
}
```

<sub>Module `physics` line 3011</sub>
