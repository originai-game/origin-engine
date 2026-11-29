<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-FractureDesc"></a>

### `FractureDesc` (desc struct)

Deterministic 3D Voronoi fracture of a closed triangle mesh into solid pieces and Blast-style contact bonds.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `positions` | `Float32Array` | — | — | — | — | Closed mesh vertex positions, x y z per vertex. |
| `indices` | `Uint32Array` | — | — | — | — | Counter-clockwise triangle indices (multiple of 3). |
| `sites` | `readonly Vector3[]` | `[]` | — | — | — | Optional 2..128 distinct finite Voronoi cell centres in mesh metres; replaces chunks, seed and impact sampling. Site order determines cell ids, including empty cells outside the mesh. |
| `chunks` | `number` | `8` | 2 … 128 | — | — | Target number of Voronoi seed cells. |
| `seed` | `number` | `1` | — | — | — | Deterministic RNG seed for cell centres. |
| `metric` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | Anisotropic Voronoi distance metric (smaller component stretches shards along that axis, e.g. wood splinters). |
| `impact` | `Vector3 \| null` | `null` | — | `m` | — | Optional impact point in mesh space to cluster smaller shards nearby. |
| `impactRadius` | `number` | `0` | ≥ 0 | `m` | — | Cluster radius around `impact` (0 uses half the mesh size). |
| `uvScale` | `number` | `1` | ≥ 0.001 | — | — | Box-projection UV repeats per metre on interior cut faces. |

```rust
/// Deterministic 3D Voronoi fracture of a closed triangle mesh into solid pieces and Blast-style contact bonds.
#[og::desc]
pub struct FractureDesc {
    /// Closed mesh vertex positions, x y z per vertex.
    pub positions: Float32Array,
    /// Counter-clockwise triangle indices (multiple of 3).
    pub indices: Uint32Array,
    /// Optional 2..128 distinct finite Voronoi cell centres in mesh metres; replaces chunks, seed and impact sampling. Site order determines cell ids, including empty cells outside the mesh.
    pub sites: List<Vector3>,
    /// Target number of Voronoi seed cells.
    #[og::default(8)]
    #[og::min(2)]
    #[og::max(128)]
    pub chunks: u32,
    /// Deterministic RNG seed for cell centres.
    #[og::default(1)]
    pub seed: u32,
    /// Anisotropic Voronoi distance metric (smaller component stretches shards along that axis, e.g. wood splinters).
    #[og::default(1, 1, 1)]
    pub metric: Vector3,
    /// Optional impact point in mesh space to cluster smaller shards nearby.
    #[og::unit(m)]
    pub impact: Option<Vector3>,
    /// Cluster radius around `impact` (0 uses half the mesh size).
    #[og::min(0)]
    #[og::unit(m)]
    pub impactRadius: f32,
    /// Box-projection UV repeats per metre on interior cut faces.
    #[og::default(1)]
    #[og::min(0.001)]
    pub uvScale: f32,
}
```

<sub>Module `procgen` line 1940</sub>
