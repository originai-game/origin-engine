<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-HumanoidDesc"></a>

### `HumanoidDesc` (desc struct)

A skeleton and, optionally, the rig that says how its bones are named.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `skeleton` | `SkeletonAsset` | `0` | — | — | — | The skeleton (og.load.animation's `skeleton`). |
| `rig` | `Rig` | `0` | — | — | — | A humanoid map from og.load.rig; 0 detects the bones from the node names (Mixamo, VRM, Unity, Rigify, Unreal, Blender or SOMA names). |

```rust
/// A skeleton and, optionally, the rig that says how its bones are named.
#[og::desc]
pub struct HumanoidDesc {
    /// The skeleton (og.load.animation's `skeleton`).
    pub skeleton: SkeletonAsset,
    /// A humanoid map from og.load.rig; 0 detects the bones from the node names (Mixamo, VRM, Unity, Rigify, Unreal, Blender or SOMA names).
    pub rig: Rig,
}
```

<sub>Module `anim` line 963</sub>
