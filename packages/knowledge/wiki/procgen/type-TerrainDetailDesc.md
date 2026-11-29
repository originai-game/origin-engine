<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainDetailDesc"></a>

### `TerrainDetailDesc` (desc struct)

A terrain larger than one field, as two levels. The TerrainDesc's columns × rows are then the macro map over the whole size: its source and stages run once over the world, so erosion, drainage and rivers organise the continent. The world is cut into tilesX × tilesZ tiles of samples × samples fine samples, neighbours sharing their edge samples; each tile reads the macro map under it (bicubic), adds the detail noise and runs the detail stages. The terrain then has tilesX × (samples - 1) + 1 columns (at most 16385), and neighbouring tiles agree at their edges bit for bit.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tilesX` | `number` | `1` | 1 … 64 | — | — | Tiles along x. |
| `tilesZ` | `number` | `1` | 1 … 64 | — | — | Tiles along z. |
| `samples` | `number` | `513` | 17 … 4097 | — | — | Fine samples along each side of a tile, its edges shared with its neighbours. |
| `noise` | `TerrainDetailNoiseDesc \| null` | `null` | — | — | — | Noise added to the macro heights; absent, none. |
| `stages` | `readonly TerrainDetailStage[]` | `[]` | — | — | — | The detail steps, in order. |
| `breakup` | `TerrainBreakupDesc \| null` | `null` | — | — | — | Walking-scale relief after the stages; absent, none. |

```rust
/// A terrain larger than one field, as two levels. The TerrainDesc's columns × rows are then the macro map over the whole size: its source and stages run once over the world, so erosion, drainage and rivers organise the continent. The world is cut into tilesX × tilesZ tiles of samples × samples fine samples, neighbours sharing their edge samples; each tile reads the macro map under it (bicubic), adds the detail noise and runs the detail stages. The terrain then has tilesX × (samples - 1) + 1 columns (at most 16385), and neighbouring tiles agree at their edges bit for bit.
#[og::desc]
pub struct TerrainDetailDesc {
    /// Tiles along x.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(64)]
    pub tilesX: u32,
    /// Tiles along z.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(64)]
    pub tilesZ: u32,
    /// Fine samples along each side of a tile, its edges shared with its neighbours.
    #[og::default(513)]
    #[og::min(17)]
    #[og::max(4097)]
    pub samples: u32,
    /// Noise added to the macro heights; absent, none.
    pub noise: Option<TerrainDetailNoiseDesc>,
    /// The detail steps, in order.
    pub stages: List<TerrainDetailStage>,
    /// Walking-scale relief after the stages; absent, none.
    pub breakup: Option<TerrainBreakupDesc>,
}
```

<sub>Module `procgen` line 1875</sub>
