<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingStairs"></a>

### `BuildingStairs` (struct)

A straight flight of stairs from each storey up to the next.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `room` | `number` | `0` | — | — | — | The room they climb in, its index in BuildingInterior.rooms. |
| `width` | `number` | `1` | ≥ 0.001 | `m` | — | Its width. |
| `riser` | `number` | `0.18` | ≥ 0.001 | `m` | — | The most one step rises. |
| `tread` | `number` | `0.28` | ≥ 0.001 | `m` | — | Its tread. |

```rust
/// A straight flight of stairs from each storey up to the next.
pub struct BuildingStairs {
    /// The room they climb in, its index in BuildingInterior.rooms.
    pub room: u32,
    /// Its width.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// The most one step rises.
    #[og::default(0.18)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub riser: f64,
    /// Its tread.
    #[og::default(0.28)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub tread: f64,
}
```

<sub>Module `procgen` line 2163</sub>
