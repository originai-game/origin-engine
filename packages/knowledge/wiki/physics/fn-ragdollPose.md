<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-ragdollPose"></a>

### `og.physics.ragdollPose`

An og.Ragdoll's bones after the last step, in rig order (empty before its first step).

```ts
og.physics.ragdollPose(world: World, entity: Entity): Result<readonly BonePose[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The ragdoll's entity. |

**Returns** `Result<readonly BonePose[]>`: Refused for an entity without a ragdoll.

Binding symbol `og_physics_ragdoll_pose` · publish builds: kept

```rust
/// An og.Ragdoll's bones after the last step, in rig order (empty before its first step).
#[og::returns("Refused for an entity without a ragdoll.")]
pub fn ragdollPose(
    /// The world.
    world: World,
    /// The ragdoll's entity.
    entity: Entity,
) -> Result<List<BonePose>> {
}
```

<sub>Module `physics` line 3006</sub>
