<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-OverlapDesc"></a>

### `OverlapDesc` (desc struct)

A shape placed in the world for og.physics.overlap.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shape` | `ShapeDesc` | `{}` | — | — | — | The shape. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it is. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | Its rotation; a zero quaternion is no rotation. |
| `filter` | `QueryFilter` | `{}` | — | — | — | Which colliders count. |

```rust
/// A shape placed in the world for og.physics.overlap.
#[og::desc]
pub struct OverlapDesc {
    /// The shape.
    pub shape: ShapeDesc,
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Which colliders count.
    pub filter: QueryFilter,
}
```

<sub>Module `physics` line 2560</sub>
