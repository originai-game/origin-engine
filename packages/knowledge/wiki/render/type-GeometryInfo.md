<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-GeometryInfo"></a>

### `GeometryInfo` (struct)

What a geometry holds (og.render.geometryInfo).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `vertices` | `number` | `0` | — | — | — | Vertices. |
| `triangles` | `number` | `0` | — | — | — | Triangles. |
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The bounds' least corner in the geometry's own space, as three.js boundingBox.min. |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The bounds' greatest corner. |
| `dynamic` | `boolean` | `false` | — | — | — | Whether og.render.updateGeometry may rewrite it. |

```rust
/// What a geometry holds (og.render.geometryInfo).
pub struct GeometryInfo {
    /// Vertices.
    pub vertices: u32,
    /// Triangles.
    pub triangles: u32,
    /// The bounds' least corner in the geometry's own space, as three.js boundingBox.min.
    #[og::unit(m)]
    pub min: Vector3,
    /// The bounds' greatest corner.
    #[og::unit(m)]
    pub max: Vector3,
    /// Whether og.render.updateGeometry may rewrite it.
    pub dynamic: bool,
}
```

<sub>Module `render` line 3730</sub>
