<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-HeightmapResult"></a>

### `HeightmapResult` (struct)

Generated procedural heightfield and optional biome control map, ready for og.terrain.create.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `columns` | `number` | `0` | — | — | — | Samples along x. |
| `rows` | `number` | `0` | — | — | — | Samples along z. |
| `minHeight` | `number` | `0` | — | `m` | — | Lowest generated height. |
| `maxHeight` | `number` | `0` | — | `m` | — | Highest generated height. |
| `riverLength` | `number` | `0` | — | `m` | — | Total length of carved river channels. |
| `heights` | `Float32Array` | — | — | — | — | Row-major heights in metres (`columns * rows`). |
| `control` | `Uint8Array \| null` | `null` | — | — | — | RGBA8 biome control-map pages (`columns * rows * 4 * pages`), or null when no biomes were given. |
| `roads` | `readonly TerrainRoad[]` | `[]` | — | — | — | The roads its roads stages laid, in stage order. |
| `sites` | `readonly TerrainSite[]` | `[]` | — | — | — | The sites its roads stages chose, in stage order. |
| `plots` | `readonly TerrainPlot[]` | `[]` | — | — | — | The plots its plots stages laid. |

```rust
/// Generated procedural heightfield and optional biome control map, ready for og.terrain.create.
pub struct HeightmapResult {
    /// Samples along x.
    pub columns: u32,
    /// Samples along z.
    pub rows: u32,
    /// Lowest generated height.
    #[og::unit(m)]
    pub minHeight: f32,
    /// Highest generated height.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Total length of carved river channels.
    #[og::unit(m)]
    pub riverLength: f32,
    /// Row-major heights in metres (`columns * rows`).
    pub heights: Float32Array,
    /// RGBA8 biome control-map pages (`columns * rows * 4 * pages`), or null when no biomes were given.
    pub control: Option<Uint8Array>,
    /// The roads its roads stages laid, in stage order.
    pub roads: List<TerrainRoad>,
    /// The sites its roads stages chose, in stage order.
    pub sites: List<TerrainSite>,
    /// The plots its plots stages laid.
    pub plots: List<TerrainPlot>,
}
```

<sub>Module `procgen` line 1405</sub>
