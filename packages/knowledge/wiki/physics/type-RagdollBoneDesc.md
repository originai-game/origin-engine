<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-RagdollBoneDesc"></a>

### `RagdollBoneDesc` (desc struct)

A rest-pose bone: a shaped collider along axis for length, with explicit mass and joint constraints.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `parent` | `number` | `-1` | — | — | — | The parent bone's index (it must come earlier); -1 for the root. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The bone's rest position relative to the entity. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | The bone's rest rotation relative to the entity; a zero quaternion is no rotation. |
| `length` | `number` | `0.25` | — | `m` | — | How long the bone is (to its child). |
| `axis` | `Vector3` | `{ x: 0, y: 1, z: 0 }` | — | — | — | The direction the bone points in its own frame (towards its child). |
| `joint` | `number` | `-1` | — | — | — | The skeleton joint (its index in the skin) the bone stands for, so the model is drawn with it; -1 for none. |
| `mass` | `number` | `0` | ≥ 0 | `kg` | — | Per-bone mass in kg; zero disables the override and uses Ragdoll.mass distributed by length. |
| `shape` | `RagdollBoneShape` | `"capsule"` | — | — | — | Collider shape along the bone. |
| `jointKind` | `RagdollJointKind` | `"coneTwist"` | — | — | — | Cone/twist about axis, or hinge about hingeAxis. |
| `hingeAxis` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Hinge axis in the bone's rest-local frame; required for a hinge. |
| `swing` | `number` | `0` | ≥ 0 | `rad` | — | Per-bone swing half-angle; zero disables the override and uses Ragdoll.jointLimit. |
| `twistMin` | `number` | `0` | — | `rad` | — | Least twist or hinge angle; both bounds zero disables the override. |
| `twistMax` | `number` | `0` | — | `rad` | — | Greatest twist or hinge angle; both bounds zero disables the override. |

```rust
/// A rest-pose bone: a shaped collider along axis for length, with explicit mass and joint constraints.
#[og::desc]
pub struct RagdollBoneDesc {
    /// The parent bone's index (it must come earlier); -1 for the root.
    #[og::default(-1)]
    pub parent: i32,
    /// The bone's rest position relative to the entity.
    #[og::unit(m)]
    pub position: Vector3,
    /// The bone's rest rotation relative to the entity; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// How long the bone is (to its child).
    #[og::default(0.25)]
    #[og::unit(m)]
    pub length: f32,
    /// The direction the bone points in its own frame (towards its child).
    #[og::default(0, 1, 0)]
    pub axis: Vector3,
    /// The skeleton joint (its index in the skin) the bone stands for, so the model is drawn with it; -1 for none.
    #[og::default(-1)]
    pub joint: i32,
    /// Per-bone mass in kg; zero disables the override and uses Ragdoll.mass distributed by length.
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// Collider shape along the bone.
    pub shape: RagdollBoneShape,
    /// Cone/twist about axis, or hinge about hingeAxis.
    pub jointKind: RagdollJointKind,
    /// Hinge axis in the bone's rest-local frame; required for a hinge.
    pub hingeAxis: Vector3,
    /// Per-bone swing half-angle; zero disables the override and uses Ragdoll.jointLimit.
    #[og::min(0)]
    #[og::unit(rad)]
    pub swing: f32,
    /// Least twist or hinge angle; both bounds zero disables the override.
    #[og::unit(rad)]
    pub twistMin: f32,
    /// Greatest twist or hinge angle; both bounds zero disables the override.
    #[og::unit(rad)]
    pub twistMax: f32,
}
```

<sub>Module `physics` line 2849</sub>
