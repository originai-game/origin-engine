<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainVolumeResult"></a>

### `TerrainVolumeResult` (struct)

The surface the volumes make, and the terrain cells it replaces.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `positions` | `Float32Array` | — | — | — | — | Vertex positions in terrain-local metres, x y z per vertex. |
| `normals` | `Float32Array` | — | — | — | — | Unit normals out of the rock, x y z per vertex. |
| `indices` | `Uint32Array` | — | — | — | — | Counter-clockwise triangle indices seen from outside the rock. |
| `holes` | `Uint8Array` | — | — | — | — | The terrain's hole mask (`(columns - 1) * (rows - 1)` bytes, row-major; 1 where the mesh replaces the ground): og.terrain.create's or a file.terrain heightfield source's `holes`. |
| `cut` | `number` | `0` | — | — | — | Cells cut out of the terrain. |

```rust
/// The surface the volumes make, and the terrain cells it replaces.
pub struct TerrainVolumeResult {
    /// Vertex positions in terrain-local metres, x y z per vertex.
    pub positions: Float32Array,
    /// Unit normals out of the rock, x y z per vertex.
    pub normals: Float32Array,
    /// Counter-clockwise triangle indices seen from outside the rock.
    pub indices: Uint32Array,
    /// The terrain's hole mask (`(columns - 1) * (rows - 1)` bytes, row-major; 1 where the mesh replaces the ground): og.terrain.create's or a file.terrain heightfield source's `holes`.
    pub holes: Uint8Array,
    /// Cells cut out of the terrain.
    pub cut: u32,
}
```

<sub>Module `procgen` line 1579</sub>
