<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-PointOverlapDesc"></a>

### `PointOverlapDesc` (desc struct)

A point placed in the world for og.physics.overlapPoint.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The point to test (z is ignored in 2D). |
| `filter` | `QueryFilter` | `{}` | — | — | — | Which colliders count. |

```rust
/// A point placed in the world for og.physics.overlapPoint.
#[og::desc]
pub struct PointOverlapDesc {
    /// The point to test (z is ignored in 2D).
    #[og::unit(m)]
    pub point: Vector3,
    /// Which colliders count.
    pub filter: QueryFilter,
}
```

<sub>Module `physics` line 2569</sub>
