<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-HeightmapResult"></a>

### `HeightmapResult` (struct)

Generated procedural heightfield and optional material control map, ready for og.terrain.create.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `columns` | `number` | `0` | — | — | — | Samples along x. |
| `rows` | `number` | `0` | — | — | — | Samples along z. |
| `minHeight` | `number` | `0` | — | `m` | — | Lowest generated height. |
| `maxHeight` | `number` | `0` | — | `m` | — | Highest generated height. |
| `riverLength` | `number` | `0` | — | `m` | — | Total length of carved river channels. |
| `heights` | `Float32Array` | — | — | — | — | Row-major heights in metres (`columns * rows`). |
| `control` | `Uint8Array \| null` | `null` | — | — | — | RGBA8 material control-map pages (`columns * rows * 4 * pages`) from the materials stage with the roads', plots' and edits' paint over it, or null when no stage wrote one. |
| `settlement` | `TerrainSettlement` | `{ size: { x: 0, y: 0 }, sea: null, sites: [], plots: [], roads: [] }` | — | — | — | What its roads and plots stages laid; empty lists without them. |
| `holes` | `Uint8Array \| null` | `null` | — | — | — | One byte per cell (`(columns - 1) * (rows - 1)`, 1 cut out) from hole and fill edits, or null when no edit cut one: og.terrain.create's holes. |

```rust
/// Generated procedural heightfield and optional material control map, ready for og.terrain.create.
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
    /// RGBA8 material control-map pages (`columns * rows * 4 * pages`) from the materials stage with the roads', plots' and edits' paint over it, or null when no stage wrote one.
    pub control: Option<Uint8Array>,
    /// What its roads and plots stages laid; empty lists without them.
    pub settlement: TerrainSettlement,
    /// One byte per cell (`(columns - 1) * (rows - 1)`, 1 cut out) from hole and fill edits, or null when no edit cut one: og.terrain.create's holes.
    pub holes: Option<Uint8Array>,
}
```

<sub>Module `procgen` line 2006</sub>
