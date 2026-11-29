<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineGround"></a>

### `SplineGround` (struct)

The ground a spline lies on: heights over a rectangle of the world's sample lattice, as og.procgen.place's (sample [i, j] at (i · spacingX, j · spacingZ) metres; rows from -z, each from -x).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `spacingX` | `number` | `1` | ≥ 0 | `m` | — | Metres between samples along x. |
| `spacingZ` | `number` | `1` | ≥ 0 | `m` | — | Metres between samples along z. |
| `startX` | `number` | `0` | — | — | — | The lattice column of the first sample. |
| `startZ` | `number` | `0` | — | — | — | The lattice row of the first sample. |
| `columns` | `number` | `2` | 2 … 8193 | — | — | Samples along x. |
| `rows` | `number` | `2` | 2 … 8193 | — | — | Samples along z. |
| `heights` | `Float32Array` | — | — | — | — | columns × rows metres. |

```rust
/// The ground a spline lies on: heights over a rectangle of the world's sample lattice, as og.procgen.place's (sample [i, j] at (i · spacingX, j · spacingZ) metres; rows from -z, each from -x).
pub struct SplineGround {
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
    /// The lattice column of the first sample.
    pub startX: f64,
    /// The lattice row of the first sample.
    pub startZ: f64,
    /// Samples along x.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub rows: u32,
    /// columns × rows metres.
    pub heights: Float32Array,
}
```

<sub>Module `procgen` line 2221</sub>
