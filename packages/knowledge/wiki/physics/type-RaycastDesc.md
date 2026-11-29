<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-RaycastDesc"></a>

### `RaycastDesc` (desc struct)

A ray for og.physics.castRay.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `origin` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the ray starts. |
| `direction` | `Vector3` | `{ x: 0, y: -1, z: 0 }` | — | — | — | Where it points; it need not be normalised and must not be zero (in 2D, not zero in xy). |
| `maxDistance` | `number` | `0` | ≥ 0 | `m` | — | How far it reaches; 0 is unbounded. |
| `solid` | `boolean` | `true` | — | — | — | A ray starting inside a solid collider hits immediately at distance 0; false reports where it exits the surface. |
| `filter` | `QueryFilter` | `{}` | — | — | — | Which colliders count. |

```rust
/// A ray for og.physics.castRay.
#[og::desc]
pub struct RaycastDesc {
    /// Where the ray starts.
    #[og::unit(m)]
    pub origin: Vector3,
    /// Where it points; it need not be normalised and must not be zero (in 2D, not zero in xy).
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How far it reaches; 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// A ray starting inside a solid collider hits immediately at distance 0; false reports where it exits the surface.
    #[og::default(true)]
    pub solid: bool,
    /// Which colliders count.
    pub filter: QueryFilter,
}
```

<sub>Module `physics` line 2384</sub>
