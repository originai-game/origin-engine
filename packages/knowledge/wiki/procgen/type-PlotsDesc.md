<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlotsDesc"></a>

### `PlotsDesc` (desc struct)

Plots laid along the latest roads stage's roads within `radius` of its sites: rectangles against the road, a drawn frontage set back from its centre line and a drawn depth away from it. A plot is kept when its ground is dry, off every road and earlier plot, and no steeper than `slope`; `level` levels it to its mean height, blending back to the ground over `bank`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | Seeds the drawn widths and depths. |
| `radius` | `number` | `120` | ≥ 0 | `m` | — | Metres from a site within which its roads take plots. |
| `minWidth` | `number` | `9` | ≥ 0.001 | `m` | — | The narrowest frontage along the road. |
| `maxWidth` | `number` | `16` | ≥ 0.001 | `m` | — | The widest frontage. |
| `minDepth` | `number` | `14` | ≥ 0.001 | `m` | — | The shallowest depth away from the road. |
| `maxDepth` | `number` | `24` | ≥ 0.001 | `m` | — | The deepest. |
| `setback` | `number` | `6` | ≥ 0 | `m` | — | Metres from the road's centre line to the frontage (more than its half width and shoulder). |
| `gap` | `number` | `2` | ≥ 0 | `m` | — | Metres between two plots along a road. |
| `slope` | `number` | `18` | 0 … 90 | `deg` | — | The steepest a plot's ground may be. |
| `level` | `boolean` | `true` | — | — | — | Level each plot to its mean height. |
| `bank` | `number` | `6` | ≥ 0 | `m` | — | Metres a levelled plot blends back to the ground over. |
| `layer` | `number \| null` | `null` | — | — | — | The layer the plots paint into the terrain's paint overlay, laid over the materials, over earlier stages' paint and under later ones' (0 to 15); absent paints none. |

```rust
/// Plots laid along the latest roads stage's roads within `radius` of its sites: rectangles against the road, a drawn frontage set back from its centre line and a drawn depth away from it. A plot is kept when its ground is dry, off every road and earlier plot, and no steeper than `slope`; `level` levels it to its mean height, blending back to the ground over `bank`.
#[og::desc]
pub struct PlotsDesc {
    /// Seeds the drawn widths and depths.
    pub seed: u32,
    /// Metres from a site within which its roads take plots.
    #[og::default(120)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The narrowest frontage along the road.
    #[og::default(9)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub minWidth: f32,
    /// The widest frontage.
    #[og::default(16)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub maxWidth: f32,
    /// The shallowest depth away from the road.
    #[og::default(14)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub minDepth: f32,
    /// The deepest.
    #[og::default(24)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub maxDepth: f32,
    /// Metres from the road's centre line to the frontage (more than its half width and shoulder).
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub setback: f32,
    /// Metres between two plots along a road.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub gap: f32,
    /// The steepest a plot's ground may be.
    #[og::default(18)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slope: f32,
    /// Level each plot to its mean height.
    #[og::default(true)]
    pub level: bool,
    /// Metres a levelled plot blends back to the ground over.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub bank: f32,
    /// The layer the plots paint into the terrain's paint overlay, laid over the materials, over earlier stages' paint and under later ones' (0 to 15); absent paints none.
    pub layer: Option<u32>,
}
```

<sub>Module `procgen` line 1423</sub>
