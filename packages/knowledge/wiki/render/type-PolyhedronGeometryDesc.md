<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-PolyhedronGeometryDesc"></a>

### `PolyhedronGeometryDesc` (desc struct)

A polyhedron from vertices and faces, every face subdivided `detail` times and every vertex pushed onto the sphere of `radius`, as three.js PolyhedronGeometry(vertices, indices, radius, detail): unindexed, flat normals at detail 0 and the sphere's above, three.js's spherical uvs.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `vertices` | `readonly number[]` | `[]` | — | — | — | The corners, x y z each (three.js's flat array). |
| `indices` | `readonly number[]` | `[]` | — | — | — | The faces, three corner indices each, counter-clockwise seen from outside. |
| `radius` | `number` | `1` | ≥ 0 | `m` | — | The sphere the vertices are pushed onto. |
| `detail` | `number` | `0` | ≤ 64 | — | — | Subdivisions of each face: (detail + 1)² triangles a face. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |
| `physics` | `boolean` | `true` | — | — | — | Register it as a physics mesh too. |
| `dynamic` | `boolean` | `false` | — | — | — | Whether og.render.updateGeometry may rewrite it later. |

```rust
/// A polyhedron from vertices and faces, every face subdivided `detail` times and every vertex pushed onto the sphere of `radius`, as three.js PolyhedronGeometry(vertices, indices, radius, detail): unindexed, flat normals at detail 0 and the sphere's above, three.js's spherical uvs.
#[og::desc]
pub struct PolyhedronGeometryDesc {
    /// The corners, x y z each (three.js's flat array).
    pub vertices: List<f32>,
    /// The faces, three corner indices each, counter-clockwise seen from outside.
    pub indices: List<u32>,
    /// The sphere the vertices are pushed onto.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Subdivisions of each face: (detail + 1)² triangles a face.
    #[og::max(64)]
    pub detail: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}
```

<sub>Module `render` line 4178</sub>
