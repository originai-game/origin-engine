<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-PointProjection"></a>

### `PointProjection` (struct)

Where a point projects onto the nearest collider.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The collider's entity. |
| `body` | `Entity` | `0` | — | — | — | The body it belongs to (RaycastHit.body). |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The nearest point on the collider, in world space. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Unit direction out of the collider at the point, towards a point outside it (from a point inside, still outward); zero when the distance is 0. |
| `distance` | `number` | `0` | — | `m` | — | From the queried point to `point`. |
| `inside` | `boolean` | `false` | — | — | — | Whether the queried point is inside the collider. |

```rust
/// Where a point projects onto the nearest collider.
pub struct PointProjection {
    /// The collider's entity.
    pub entity: Entity,
    /// The body it belongs to (RaycastHit.body).
    pub body: Entity,
    /// The nearest point on the collider, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// Unit direction out of the collider at the point, towards a point outside it (from a point inside, still outward); zero when the distance is 0.
    pub normal: Vector3,
    /// From the queried point to `point`.
    #[og::unit(m)]
    pub distance: f32,
    /// Whether the queried point is inside the collider.
    pub inside: bool,
}
```

<sub>Module `physics` line 2455</sub>
