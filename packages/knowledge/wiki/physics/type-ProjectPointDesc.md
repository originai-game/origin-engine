<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-ProjectPointDesc"></a>

### `ProjectPointDesc` (desc struct)

A point for og.physics.projectPoint.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The point to project (its z is ignored in 2D). |
| `maxDistance` | `number` | `0` | ≥ 0 | `m` | — | How far a collider may be; 0 is unbounded. |
| `solid` | `boolean` | `true` | — | — | — | A point inside a collider is its own projection (distance 0); false projects it onto the collider's surface. |
| `filter` | `QueryFilter` | `{}` | — | — | — | Which colliders count. |

```rust
/// A point for og.physics.projectPoint.
#[og::desc]
pub struct ProjectPointDesc {
    /// The point to project (its z is ignored in 2D).
    #[og::unit(m)]
    pub point: Vector3,
    /// How far a collider may be; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// A point inside a collider is its own projection (distance 0); false projects it onto the collider's surface.
    #[og::default(true)]
    pub solid: bool,
    /// Which colliders count.
    pub filter: QueryFilter,
}
```

<sub>Module `physics` line 2438</sub>
