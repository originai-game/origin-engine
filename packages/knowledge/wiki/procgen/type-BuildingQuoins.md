<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingQuoins"></a>

### `BuildingQuoins` (struct)

Blocks (`quoin`) stacked up every storey's convex corners, alternately long and short along each side.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `long` | `number` | `0.6` | ≥ 0.001 | `m` | — | A long block's length along a wall. |
| `short` | `number` | `0.35` | ≥ 0.001 | `m` | — | A short block's. |
| `height` | `number` | `0.3` | ≥ 0.001 | `m` | — | A block's height. |
| `gap` | `number` | `0` | ≥ 0 | `m` | — | Metres between two blocks, up the corner. |
| `projection` | `number` | `0.03` | ≥ 0.001 | `m` | — | Metres they stand out of the walls. |

```rust
/// Blocks (`quoin`) stacked up every storey's convex corners, alternately long and short along each side.
pub struct BuildingQuoins {
    /// A long block's length along a wall.
    #[og::default(0.6)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub long: f64,
    /// A short block's.
    #[og::default(0.35)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub short: f64,
    /// A block's height.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres between two blocks, up the corner.
    #[og::min(0)]
    #[og::unit(m)]
    pub gap: f64,
    /// Metres they stand out of the walls.
    #[og::default(0.03)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub projection: f64,
}
```

<sub>Module `procgen` line 2149</sub>
