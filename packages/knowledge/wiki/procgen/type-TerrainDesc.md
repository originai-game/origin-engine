<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainDesc"></a>

### `TerrainDesc` (desc struct)

A terrain's heightfield: its samples, its source and its stages, the one shape `file.terrain` cooks and og.procgen.heightmap runs (bit for bit the same on both). Each stage is cached by its parameters and its inputs, so editing a late stage re-runs only the stages from it on.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector2` | `{ x: 256, y: 256 }` | — | `m` | — | World extent along x and z; the samples span it edge to edge. |
| `columns` | `number` | `257` | 2 … 4097 | — | — | Samples along x. |
| `rows` | `number` | `257` | 2 … 4097 | — | — | Samples along z. |
| `seed` | `number` | `1` | — | — | — | Seeds the noise, the erosion's drops and the moisture noise. |
| `sea` | `number \| null` | `null` | — | `m` | — | The sea level: shore flattens around it, flow drains into it, rivers run into it. |
| `noise` | `TerrainNoiseDesc \| null` | `null` | — | — | — | The noise source; absent, the heights given beside the desc are the source. |
| `stages` | `readonly TerrainStage[]` | `[]` | — | — | — | The steps, in order, in phases: relief (erosion, thermal, terraces, shore, clamp, channels, preserve), then water, then roads and plots, then materials; edit layers stand anywhere before the materials (after them, only paint). |
| `detail` | `TerrainDetailDesc \| null` | `null` | — | — | — | A tiled world: the source and stages above are its macro level over the whole size, and these its detail tiles. Absent, the terrain is one field of columns × rows. |

```rust
/// A terrain's heightfield: its samples, its source and its stages, the one shape `file.terrain` cooks and og.procgen.heightmap runs (bit for bit the same on both). Each stage is cached by its parameters and its inputs, so editing a late stage re-runs only the stages from it on.
#[og::desc]
pub struct TerrainDesc {
    /// World extent along x and z; the samples span it edge to edge.
    #[og::default(256, 256)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Samples along x.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// Seeds the noise, the erosion's drops and the moisture noise.
    #[og::default(1)]
    pub seed: u32,
    /// The sea level: shore flattens around it, flow drains into it, rivers run into it.
    #[og::unit(m)]
    pub sea: Option<f32>,
    /// The noise source; absent, the heights given beside the desc are the source.
    pub noise: Option<TerrainNoiseDesc>,
    /// The steps, in order, in phases: relief (erosion, thermal, terraces, shore, clamp, channels, preserve), then water, then roads and plots, then materials; edit layers stand anywhere before the materials (after them, only paint).
    pub stages: List<TerrainStage>,
    /// A tiled world: the source and stages above are its macro level over the whole size, and these its detail tiles. Absent, the terrain is one field of columns × rows.
    pub detail: Option<TerrainDetailDesc>,
}
```

<sub>Module `procgen` line 1960</sub>
