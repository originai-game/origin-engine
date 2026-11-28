<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-Animation"></a>

### `Animation` (struct)

What og.load.animation registered from a model's `#anim` blob.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `skeleton` | `SkeletonAsset` | `0` | — | — | — | The rig, what Skeleton.asset takes. |
| `clips` | `readonly ClipInfo[]` | `[]` | — | — | — | Its clips, in glTF order. |
| `nodes` | `readonly string[]` | `[]` | — | — | — | The rig's node names, in topological order. |
| `skins` | `readonly number[]` | `[]` | — | — | — | Each skin's joint count, in glTF order. |
| `skinJoints` | `readonly (readonly number[])[]` | `[]` | — | — | — | Each skin's joints, in glTF skin/joint order, as Animation.nodes indices (not original glTF node indices). skinJoints[skin].indexOf(node) gives the skin joint index for joint-based constraints and Skeleton.rootJoint; -1 means not a joint of that skin. |
| `morphTargets` | `number` | `0` | — | — | — | Morph targets across the model's meshes. |

```rust
/// What og.load.animation registered from a model's `#anim` blob.
pub struct Animation {
    /// The rig, what Skeleton.asset takes.
    pub skeleton: SkeletonAsset,
    /// Its clips, in glTF order.
    pub clips: List<ClipInfo>,
    /// The rig's node names, in topological order.
    pub nodes: List<String>,
    /// Each skin's joint count, in glTF order.
    pub skins: List<u32>,
    /// Each skin's joints, in glTF skin/joint order, as Animation.nodes indices (not original glTF node indices). skinJoints[skin].indexOf(node) gives the skin joint index for joint-based constraints and Skeleton.rootJoint; -1 means not a joint of that skin.
    pub skinJoints: List<List<u32>>,
    /// Morph targets across the model's meshes.
    pub morphTargets: u32,
}
```

<sub>Module `anim` line 718</sub>
