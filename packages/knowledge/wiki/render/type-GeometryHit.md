<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-GeometryHit"></a>

### `GeometryHit` (struct)

Where a ray meets a drawn triangle, as three.js Raycaster's intersection.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The og.Mesh's or og.Model's entity. |
| `geometry` | `Geometry` | `0` | — | — | — | The geometry hit. |
| `distance` | `number` | `0` | — | `m` | — | From the ray's origin along its normalised direction. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where, in world space. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The triangle's face normal in world space (its front side, counter-clockwise), unit length. |
| `uv` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | The texture coordinates there, interpolated. |
| `faceIndex` | `number` | `0` | — | — | — | The triangle's index in the geometry, as three.js faceIndex. |

```rust
/// Where a ray meets a drawn triangle, as three.js Raycaster's intersection.
pub struct GeometryHit {
    /// The og.Mesh's or og.Model's entity.
    pub entity: Entity,
    /// The geometry hit.
    pub geometry: Geometry,
    /// From the ray's origin along its normalised direction.
    #[og::unit(m)]
    pub distance: f32,
    /// Where, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// The triangle's face normal in world space (its front side, counter-clockwise), unit length.
    pub normal: Vector3,
    /// The texture coordinates there, interpolated.
    pub uv: Vector2,
    /// The triangle's index in the geometry, as three.js faceIndex.
    pub faceIndex: u32,
}
```

<sub>Module `render` line 4733</sub>
