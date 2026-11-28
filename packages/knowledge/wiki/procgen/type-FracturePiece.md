<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-FracturePiece"></a>

### `FracturePiece` (struct)

One solid fractured shard mesh in the input mesh's coordinate space.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `cell` | `number` | `0` | — | — | — | Voronoi cell index. |
| `positions` | `Float32Array` | — | — | — | — | Vertex positions, x y z per vertex. |
| `normals` | `Float32Array` | — | — | — | — | Vertex normals, x y z per vertex. |
| `uvs` | `Float32Array` | — | — | — | — | UV coordinates, u v per vertex. |
| `indices` | `Uint32Array` | — | — | — | — | Counter-clockwise triangle indices. |
| `volume` | `number` | `0` | — | — | — | Enclosed volume. |
| `centroid` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Centre of mass in input space. |

```rust
/// One solid fractured shard mesh in the input mesh's coordinate space.
pub struct FracturePiece {
    /// Voronoi cell index.
    pub cell: u32,
    /// Vertex positions, x y z per vertex.
    pub positions: Float32Array,
    /// Vertex normals, x y z per vertex.
    pub normals: Float32Array,
    /// UV coordinates, u v per vertex.
    pub uvs: Float32Array,
    /// Counter-clockwise triangle indices.
    pub indices: Uint32Array,
    /// Enclosed volume.
    pub volume: f32,
    /// Centre of mass in input space.
    #[og::unit(m)]
    pub centroid: Vector3,
}
```

<sub>Module `procgen` line 1037</sub>
