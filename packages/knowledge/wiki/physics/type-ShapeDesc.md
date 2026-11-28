<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-ShapeDesc"></a>

### `ShapeDesc` (desc struct)

The shape of a shape cast or an overlap test: the shape fields of a Collider. The zero value is a 1 m box.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shape` | `ColliderShape` | `"box"` | — | — | — | The shape, as Collider.shape; a cast or an overlap is made for box, sphere, capsule, cylinder, cone, convex, trimesh and polyline. |
| `size` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | `m` | — | Full extents of a box. |
| `radius` | `number` | `0.5` | — | `m` | — | Radius of a sphere, circle, capsule, cylinder or cone. |
| `height` | `number` | `1` | — | `m` | — | Capsule, cylinder or cone height. |
| `mesh` | `Geometry` | `0` | — | — | — | The geometry of a convex, triangle-mesh or polyline shape. |

```rust
/// The shape of a shape cast or an overlap test: the shape fields of a Collider. The zero value is a 1 m box.
#[og::desc]
pub struct ShapeDesc {
    /// The shape, as Collider.shape; a cast or an overlap is made for box, sphere, capsule, cylinder, cone, convex, trimesh and polyline.
    pub shape: ColliderShape,
    /// Full extents of a box.
    #[og::default(1, 1, 1)]
    #[og::unit(m)]
    pub size: Vector3,
    /// Radius of a sphere, circle, capsule, cylinder or cone.
    #[og::default(0.5)]
    #[og::unit(m)]
    pub radius: f32,
    /// Capsule, cylinder or cone height.
    #[og::default(1)]
    #[og::unit(m)]
    pub height: f32,
    /// The geometry of a convex, triangle-mesh or polyline shape.
    pub mesh: Geometry,
}
```

<sub>Module `physics` line 2473</sub>
