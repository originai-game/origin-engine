<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-Skeleton"></a>

### `og.Skeleton` (component)

A posed skeleton: the entity is drawn skinned by the joint palette og.anim writes each tick. The pose itself (every node's local transform) is world state kept by the `og.anim` state block.

Token `og.Skeleton`, registered under the schema name `og.Skeleton`; its value type is `Skeleton`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `asset` | `SkeletonAsset` | `0` | — | — | — | The skeleton asset (og.load.animation's `skeleton`); 0 is none. |
| `skin` | `number` | `0` | ≥ 0 | — | — | Which of the asset's skins the joint palette is for (glTF skin index). |
| `rootMotion` | `RootMotion` | `"off"` | — | — | — | Root motion extraction: off (the root's xz travel is held in place and the entity stays), planar (xz travel and yaw move og.Transform) or full. |
| `rootMotionMode` | `RootMotionMode` | `"transform"` | — | — | — | Apply extracted motion to Transform or to the CharacterController sweep. Controller mode requires that component. |
| `rootDelta` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only | Written: extracted world-space displacement this tick. |
| `rootYawDelta` | `number` | `0` | — | `rad` | read only | Written: extracted yaw this tick. |
| `rootJoint` | `number` | `0` | ≥ 0 | — | — | The joint whose motion is extracted (an index into the skin's joints; 0 is its first joint, usually the hips). |
| `jointCount` | `number` | `0` | — | — | read only | Written: the number of joints in the palette (0 until the first tick). |

```rust
/// A posed skeleton: the entity is drawn skinned by the joint palette og.anim writes each tick. The pose itself (every node's local transform) is world state kept by the `og.anim` state block.
#[og::component]
pub struct Skeleton {
    /// The skeleton asset (og.load.animation's `skeleton`); 0 is none.
    pub asset: SkeletonAsset,
    /// Which of the asset's skins the joint palette is for (glTF skin index).
    #[og::min(0)]
    pub skin: u32,
    /// Root motion extraction: off (the root's xz travel is held in place and the entity stays), planar (xz travel and yaw move og.Transform) or full.
    pub rootMotion: RootMotion,
    /// Apply extracted motion to Transform or to the CharacterController sweep. Controller mode requires that component.
    pub rootMotionMode: RootMotionMode,
    /// Written: extracted world-space displacement this tick.
    #[og::unit(m)]
    #[og::readonly]
    pub rootDelta: Vector3,
    /// Written: extracted yaw this tick.
    #[og::unit(rad)]
    #[og::readonly]
    pub rootYawDelta: f32,
    /// The joint whose motion is extracted (an index into the skin's joints; 0 is its first joint, usually the hips).
    #[og::min(0)]
    pub rootJoint: u32,
    /// Written: the number of joints in the palette (0 until the first tick).
    #[og::readonly]
    pub jointCount: u32,
}
```

<sub>Module `anim` line 107</sub>
