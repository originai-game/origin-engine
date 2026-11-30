<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineMesh"></a>

### `SplineMesh` (struct)

A swept mesh, as og.render.bufferGeometry takes it (world metres of the ground's lattice).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `positions` | `Float32Array` | — | — | — | — | x y z per vertex. |
| `normals` | `Float32Array` | — | — | — | — | Unit normals, x y z per vertex. |
| `uvs` | `Float32Array` | — | — | — | — | u v per vertex: u across, v along. |
| `indices` | `Uint32Array` | — | — | — | — | Triangles, counter-clockwise seen from above. |

```rust
/// A swept mesh, as og.render.bufferGeometry takes it (world metres of the ground's lattice).
pub struct SplineMesh {
    /// x y z per vertex.
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex.
    pub normals: Float32Array,
    /// u v per vertex: u across, v along.
    pub uvs: Float32Array,
    /// Triangles, counter-clockwise seen from above.
    pub indices: Uint32Array,
}
```

<sub>Module `procgen` line 2592</sub>
