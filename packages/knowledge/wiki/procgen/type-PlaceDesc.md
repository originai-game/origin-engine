<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceDesc"></a>

### `PlaceDesc` (desc struct)

Instances placed by rules over a rectangle of the world's sample lattice: trees on gentle grass, rocks off the road. Sample [i, j] stands at (i · spacingX, j · spacingZ) metres; fields hold one value per sample of the rectangle and its halo. Candidates come from a grid fixed to the world, so a tile whose halo · spacing reaches at least the sum over its layers of 2 · rounds · (the larger radius + footprint) (PlaceResult.reach) places what its neighbours and any larger rectangle place, exactly. The same kernel places `file.scatter` layers in the cook.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `spacingX` | `number` | `1` | ≥ 0 | `m` | — | Metres between samples along x. |
| `spacingZ` | `number` | `1` | ≥ 0 | `m` | — | Metres between samples along z. |
| `startX` | `number` | `0` | — | — | — | The lattice column of the rectangle's first sample. |
| `startZ` | `number` | `0` | — | — | — | The lattice row of the rectangle's first sample. |
| `columns` | `number` | `2` | 2 … 8193 | — | — | Samples along x, its halo not included. |
| `rows` | `number` | `2` | 2 … 8193 | — | — | Samples along z, its halo not included. |
| `halo` | `number` | `0` | ≤ 4096 | — | — | Samples beyond the rectangle on every side, which a neighbour owns. |
| `heights` | `Float32Array` | — | — | — | — | The ground's height at each sample, (columns + 2 · halo) × (rows + 2 · halo), rows from -z, each from -x; instances stand on it and lean with its normal. Empty: y = 0, upright. |
| `fields` | `Float32Array` | — | — | — | — | The fields bands, radiusField and masks read, each as many samples as heights, one after another. |
| `layers` | `readonly PlaceLayer[]` | `[]` | — | — | — | The species, placed by priority. |
| `edits` | `readonly PlaceEdit[]` | `[]` | — | — | — | Hand edits over what the layers placed, in order. |

```rust
/// Instances placed by rules over a rectangle of the world's sample lattice: trees on gentle grass, rocks off the road. Sample [i, j] stands at (i · spacingX, j · spacingZ) metres; fields hold one value per sample of the rectangle and its halo. Candidates come from a grid fixed to the world, so a tile whose halo · spacing reaches at least the sum over its layers of 2 · rounds · (the larger radius + footprint) (PlaceResult.reach) places what its neighbours and any larger rectangle place, exactly. The same kernel places `file.scatter` layers in the cook.
#[og::desc]
pub struct PlaceDesc {
    /// Metres between samples along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingX: f64,
    /// Metres between samples along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingZ: f64,
    /// The lattice column of the rectangle's first sample.
    pub startX: f64,
    /// The lattice row of the rectangle's first sample.
    pub startZ: f64,
    /// Samples along x, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub columns: u32,
    /// Samples along z, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub rows: u32,
    /// Samples beyond the rectangle on every side, which a neighbour owns.
    #[og::max(4096)]
    pub halo: u32,
    /// The ground's height at each sample, (columns + 2 · halo) × (rows + 2 · halo), rows from -z, each from -x; instances stand on it and lean with its normal. Empty: y = 0, upright.
    pub heights: Float32Array,
    /// The fields bands, radiusField and masks read, each as many samples as heights, one after another.
    pub fields: Float32Array,
    /// The species, placed by priority.
    pub layers: List<PlaceLayer>,
    /// Hand edits over what the layers placed, in order.
    pub edits: List<PlaceEdit>,
}
```

<sub>Module `procgen` line 407</sub>
