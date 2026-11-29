<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SitesDesc"></a>

### `SitesDesc` (desc struct)

Settlement sites chosen from the terrain: every sample scored by the product of its bands, then the best picked no closer than `spacing` to each other, best first (the flatter ground among equal scores). The roads stage joins them with its points.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `count` | `number` | `4` | — | — | — | The most sites. |
| `spacing` | `number` | `300` | ≥ 0.001 | `m` | — | The least distance between two sites. |
| `least` | `number` | `0.5` | 0 … 1 | `ratio` | — | The least score a site may have (0 to 1). |
| `slope` | `SiteBand` | `{ min: 0, max: 0, fade: 0 }` | — | `deg` | — | Degrees from level of the ground averaged over `flatness`. |
| `flatness` | `number` | `60` | ≥ 0 | `m` | — | Metres the ground is averaged over before its slope is read (a settlement's breadth). |
| `height` | `SiteBand` | `{ min: 0, max: 0, fade: 0 }` | — | — | — | The ground's height in metres. |
| `water` | `SiteBand` | `{ min: 0, max: 0, fade: 0 }` | — | — | — | Metres to the nearest water: a river past the roads stage's `ford` flow, or the sea. With no water every sample is 1e9 m from it. |

```rust
/// Settlement sites chosen from the terrain: every sample scored by the product of its bands, then the best picked no closer than `spacing` to each other, best first (the flatter ground among equal scores). The roads stage joins them with its points.
#[og::desc]
pub struct SitesDesc {
    /// The most sites.
    #[og::default(4)]
    pub count: u32,
    /// The least distance between two sites.
    #[og::default(300)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub spacing: f32,
    /// The least score a site may have (0 to 1).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub least: f32,
    /// Degrees from level of the ground averaged over `flatness`.
    #[og::unit(deg)]
    pub slope: SiteBand,
    /// Metres the ground is averaged over before its slope is read (a settlement's breadth).
    #[og::default(60)]
    #[og::min(0)]
    #[og::unit(m)]
    pub flatness: f32,
    /// The ground's height in metres.
    pub height: SiteBand,
    /// Metres to the nearest water: a river past the roads stage's `ford` flow, or the sea. With no water every sample is 1e9 m from it.
    pub water: SiteBand,
}
```

<sub>Module `procgen` line 1290</sub>
