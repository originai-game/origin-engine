<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-ragdollRigFromSkeleton"></a>

### `og.physics.ragdollRigFromSkeleton`

Build a rest-pose rig from explicitly selected joints of the first skin, parents first. No name-based humanoid inference. Edit per-bone mass, shape and joint limits before setRagdollRig.

```ts
og.physics.ragdollRigFromSkeleton(world: World, skeleton: SkeletonAsset, bones: readonly number[]): Result<RagdollRigDesc>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `skeleton` | `SkeletonAsset` | no | The skeleton. |
| `bones` | `readonly number[]` | no | Explicit nonempty whitelist of skin joint indices. |

**Returns** `Result<RagdollRigDesc>`: Refused for a skeleton that is not loaded or has no skin.

Binding symbol `og_physics_ragdoll_rig_from_skeleton` · publish builds: kept

```rust
/// Build a rest-pose rig from explicitly selected joints of the first skin, parents first. No name-based humanoid inference. Edit per-bone mass, shape and joint limits before setRagdollRig.
#[og::returns("Refused for a skeleton that is not loaded or has no skin.")]
pub fn ragdollRigFromSkeleton(
    /// The world.
    world: World,
    /// The skeleton.
    skeleton: SkeletonAsset,
    /// Explicit nonempty whitelist of skin joint indices.
    bones: List<u32>,
) -> Result<RagdollRigDesc> {
}
```

<sub>Module `physics` line 2977</sub>
