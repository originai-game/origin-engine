<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BiomeRuleDesc"></a>

### `BiomeRuleDesc` (desc struct)

One biome painting rule mapping altitude, slope and moisture bands onto a terrain layer index.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `layer` | `number` | `0` | ≤ 15 | — | — | Target terrain layer index (0 to 15). |
| `weight` | `number` | `1` | 0 … 1 | — | — | Relative rule weight. |
| `altitudeMin` | `number` | `-1000000` | — | `m` | — | Minimum altitude. |
| `altitudeMax` | `number` | `1000000` | — | `m` | — | Maximum altitude. |
| `altitudeFade` | `number` | `2` | 0 … 1000000 | `m` | — | Fade band outside altitude range. |
| `slopeMin` | `number` | `0` | 0 … 90 | `deg` | — | Minimum slope. |
| `slopeMax` | `number` | `90` | 0 … 90 | `deg` | — | Maximum slope. |
| `slopeFade` | `number` | `4` | 0 … 90 | `deg` | — | Fade band outside slope range. |
| `moistureMin` | `number` | `0` | 0 … 1 | — | — | Minimum moisture (0 to 1). |
| `moistureMax` | `number` | `1` | 0 … 1 | — | — | Maximum moisture (0 to 1). |
| `moistureFade` | `number` | `0.1` | 0 … 1 | — | — | Fade band outside moisture range. |
| `waterMin` | `number` | `0` | ≥ 0 | `m` | — | The nearest distance to water (a river, a lake or the sea of the water stage before the biomes; with none, everywhere is 1000000 m away): 0 to 2 paints a wet bank. |
| `waterMax` | `number` | `1000000` | ≥ 0 | `m` | — | The farthest distance to water. |
| `waterFade` | `number` | `1` | 0 … 1000000 | `m` | — | Fade band outside the water distance range. |

```rust
/// One biome painting rule mapping altitude, slope and moisture bands onto a terrain layer index.
#[og::desc]
pub struct BiomeRuleDesc {
    /// Target terrain layer index (0 to 15).
    #[og::max(15)]
    pub layer: u32,
    /// Relative rule weight.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub weight: f32,
    /// Minimum altitude.
    #[og::default(-1000000)]
    #[og::unit(m)]
    pub altitudeMin: f32,
    /// Maximum altitude.
    #[og::default(1000000)]
    #[og::unit(m)]
    pub altitudeMax: f32,
    /// Fade band outside altitude range.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub altitudeFade: f32,
    /// Minimum slope.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMin: f32,
    /// Maximum slope.
    #[og::default(90)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMax: f32,
    /// Fade band outside slope range.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeFade: f32,
    /// Minimum moisture (0 to 1).
    #[og::min(0)]
    #[og::max(1)]
    pub moistureMin: f32,
    /// Maximum moisture (0 to 1).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub moistureMax: f32,
    /// Fade band outside moisture range.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    pub moistureFade: f32,
    /// The nearest distance to water (a river, a lake or the sea of the water stage before the biomes; with none, everywhere is 1000000 m away): 0 to 2 paints a wet bank.
    #[og::min(0)]
    #[og::unit(m)]
    pub waterMin: f32,
    /// The farthest distance to water.
    #[og::default(1000000)]
    #[og::min(0)]
    #[og::unit(m)]
    pub waterMax: f32,
    /// Fade band outside the water distance range.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub waterFade: f32,
}
```

<sub>Module `procgen` line 1025</sub>
