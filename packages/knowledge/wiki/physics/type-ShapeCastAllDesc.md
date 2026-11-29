<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-ShapeCastAllDesc"></a>

### `ShapeCastAllDesc` (desc struct)

A shape swept along a direction for og.physics.castShapeAll: castShape's fields and a cap on the hits.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shape` | `ShapeDesc` | `{}` | — | — | — | The swept shape. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the sweep starts. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | The shape's rotation; a zero quaternion is no rotation. |
| `direction` | `Vector3` | `{ x: 0, y: -1, z: 0 }` | — | — | — | Where it sweeps; it need not be normalised and must not be zero. |
| `maxDistance` | `number` | `0` | ≥ 0 | `m` | — | How far it sweeps; 0 is unbounded. |
| `filter` | `QueryFilter` | `{}` | — | — | — | Which colliders count. |
| `maxHits` | `number` | `0` | 0 … 256 | — | — | The most hits returned, nearest first; 0 is MAX_RAYCAST_HITS (256), and more is held to it. |

```rust
/// A shape swept along a direction for og.physics.castShapeAll: castShape's fields and a cap on the hits.
#[og::desc]
pub struct ShapeCastAllDesc {
    /// The swept shape.
    pub shape: ShapeDesc,
    /// Where the sweep starts.
    #[og::unit(m)]
    pub position: Vector3,
    /// The shape's rotation; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Where it sweeps; it need not be normalised and must not be zero.
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How far it sweeps; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// Which colliders count.
    pub filter: QueryFilter,
    /// The most hits returned, nearest first; 0 is MAX_RAYCAST_HITS (256), and more is held to it.
    #[og::min(0)]
    #[og::max(256)]
    pub maxHits: u32,
}
```

<sub>Module `physics` line 2520</sub>
