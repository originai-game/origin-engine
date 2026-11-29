<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineSection"></a>

### `SplineSection` (desc struct)

A cross-section stamped into the ground along a spline: a bed, a level shoulder, then banks that cut down into ground above the line and fill up from ground below it.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `6` | ≥ 0.001 | `m` | — | The bed's full width. |
| `shoulder` | `number` | `1` | ≥ 0 | `m` | — | Metres either side of the bed kept level with the line; the level ground reaches one sample diagonal further, so the ground drawn between samples never rises into it. |
| `depth` | `number` | `0` | ≥ 0 | `m` | — | Metres the bed lies below the line (a river's bed, a road's box). |
| `bowl` | `boolean` | `false` | — | — | — | The bed is a bowl: depth at its centre, 0 at its edges (a river); otherwise flat (a road). |
| `cutSlope` | `number` | `1` | ≥ 0.001 | `ratio` | — | The cut bank's rise per metre where the ground stands above the line (1 is 45°, 0.5 is 2:1). |
| `fillSlope` | `number` | `0.5` | ≥ 0.001 | `ratio` | — | The fill bank's fall per metre where the ground lies below the line. |
| `reach` | `number` | `24` | ≥ 0 | `m` | — | The widest a bank reaches past the shoulder; past it the ground is left, a bank that has not met the ground fading out over `round`. |
| `round` | `number` | `2` | ≥ 0 | `m` | — | Metres the bank's top and toe are rounded over. |
| `lower` | `boolean` | `true` | — | — | — | It may lower the ground (cuts, a bed below the ground). |
| `raise` | `boolean` | `true` | — | — | — | It may raise the ground (fills, embankments). |

```rust
/// A cross-section stamped into the ground along a spline: a bed, a level shoulder, then banks that cut down into ground above the line and fill up from ground below it.
#[og::desc]
pub struct SplineSection {
    /// The bed's full width.
    #[og::default(6)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f32,
    /// Metres either side of the bed kept level with the line; the level ground reaches one sample diagonal further, so the ground drawn between samples never rises into it.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub shoulder: f32,
    /// Metres the bed lies below the line (a river's bed, a road's box).
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f32,
    /// The bed is a bowl: depth at its centre, 0 at its edges (a river); otherwise flat (a road).
    pub bowl: bool,
    /// The cut bank's rise per metre where the ground stands above the line (1 is 45°, 0.5 is 2:1).
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(ratio)]
    pub cutSlope: f32,
    /// The fill bank's fall per metre where the ground lies below the line.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(ratio)]
    pub fillSlope: f32,
    /// The widest a bank reaches past the shoulder; past it the ground is left, a bank that has not met the ground fading out over `round`.
    #[og::default(24)]
    #[og::min(0)]
    #[og::unit(m)]
    pub reach: f32,
    /// Metres the bank's top and toe are rounded over.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub round: f32,
    /// It may lower the ground (cuts, a bed below the ground).
    #[og::default(true)]
    pub lower: bool,
    /// It may raise the ground (fills, embankments).
    #[og::default(true)]
    pub raise: bool,
}
```

<sub>Module `procgen` line 1763</sub>
