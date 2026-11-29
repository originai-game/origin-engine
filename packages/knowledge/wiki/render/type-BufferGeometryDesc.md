<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-BufferGeometryDesc"></a>

### `BufferGeometryDesc` (desc struct)

Geometry from attribute arrays, as three.js BufferGeometry with its attributes set: one item per vertex in each array, triangles three indices each (or, with no indices, every three vertices).

Missing normals are computed, as three.js computeVertexNormals (area-weighted: shared vertices shade smooth, an unindexed geometry flat), split at creases sharper than `crease`; missing tangents are generated when a normal map needs them. An unindexed geometry whose vertex count is not a multiple of three has no triangles: it draws nothing as an og.Mesh and is a vertex set for og.Lines and og.Points.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `positions` | `Float32Array` | — | — | — | — | The vertex positions, x y z per vertex (three.js `position`); at least one vertex. |
| `normals` | `Float32Array \| null` | `null` | — | — | — | Unit normals, x y z per vertex; null computes them. |
| `crease` | `number` | `0` | 0 … 3.1416 | `rad` | — | With normals null, the angle past which faces sharing a vertex shade apart (three.js toCreasedNormals): the vertex is copied once per side, so facets and cut edges read sharp. 0 smooths every shared vertex (computeVertexNormals). Creasing changes the vertex count and order. |
| `uvs` | `Float32Array \| null` | `null` | — | — | — | Texture coordinates, u v per vertex, v down the image (glTF's, as og-render's); null is 0 0. |
| `colors` | `Float32Array \| null` | `null` | — | — | — | Linear vertex colours, r g b or r g b a per vertex, multiplied into the material's colour (three.js `color` with vertexColors); null is white. |
| `tangents` | `Float32Array \| null` | `null` | — | — | — | Tangents, x y z w per vertex (glTF's: w the bitangent's sign); null generates them. |
| `indices` | `Uint32Array \| null` | `null` | — | — | — | Triangles, three vertex indices each, counter-clockwise seen from the front; null takes every three vertices as one. |
| `dynamic` | `boolean` | `false` | — | — | — | Whether og.render.updateGeometry may rewrite it (a mesh made each tick: water, a deforming terrain, a trail of geometry). A static geometry is refused there. |
| `physics` | `boolean` | `true` | — | — | — | Register it as a physics mesh too, so an og.Collider with it as `mesh` (shape trimesh or convex) collides with what is drawn; equivalent to og.physics.setMesh with its positions and indices. An update re-registers it. |

```rust
/// Geometry from attribute arrays, as three.js BufferGeometry with its attributes set: one item per vertex in each array, triangles three indices each (or, with no indices, every three vertices).
/// Missing normals are computed, as three.js computeVertexNormals (area-weighted: shared vertices shade smooth, an unindexed geometry flat), split at creases sharper than `crease`; missing tangents are generated when a normal map needs them. An unindexed geometry whose vertex count is not a multiple of three has no triangles: it draws nothing as an og.Mesh and is a vertex set for og.Lines and og.Points.
#[og::desc]
pub struct BufferGeometryDesc {
    /// The vertex positions, x y z per vertex (three.js `position`); at least one vertex.
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex; null computes them.
    pub normals: Option<Float32Array>,
    /// With normals null, the angle past which faces sharing a vertex shade apart (three.js toCreasedNormals): the vertex is copied once per side, so facets and cut edges read sharp. 0 smooths every shared vertex (computeVertexNormals). Creasing changes the vertex count and order.
    #[og::unit(rad)]
    #[og::min(0)]
    #[og::max(3.1416)]
    pub crease: f32,
    /// Texture coordinates, u v per vertex, v down the image (glTF's, as og-render's); null is 0 0.
    pub uvs: Option<Float32Array>,
    /// Linear vertex colours, r g b or r g b a per vertex, multiplied into the material's colour (three.js `color` with vertexColors); null is white.
    pub colors: Option<Float32Array>,
    /// Tangents, x y z w per vertex (glTF's: w the bitangent's sign); null generates them.
    pub tangents: Option<Float32Array>,
    /// Triangles, three vertex indices each, counter-clockwise seen from the front; null takes every three vertices as one.
    pub indices: Option<Uint32Array>,
    /// Whether og.render.updateGeometry may rewrite it (a mesh made each tick: water, a deforming terrain, a trail of geometry). A static geometry is refused there.
    pub dynamic: bool,
    /// Register it as a physics mesh too, so an og.Collider with it as `mesh` (shape trimesh or convex) collides with what is drawn; equivalent to og.physics.setMesh with its positions and indices. An update re-registers it.
    #[og::default(true)]
    pub physics: bool,
}
```

<sub>Module `render` line 3716</sub>
