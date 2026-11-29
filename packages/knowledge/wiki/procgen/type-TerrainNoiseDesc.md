<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainNoiseDesc"></a>

### `TerrainNoiseDesc` (desc struct)

The noise source: fbm with its domain warp over the terrain's own extent and the mask, normalised so its lowest and highest samples stand at minHeight and maxHeight. Terrain-relative: two terrains do not join at a shared edge.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `minHeight` | `number` | `0` | — | `m` | — | Height of the lowest sample. |
| `maxHeight` | `number` | `48` | — | `m` | — | Height of the highest sample. |
| `octaves` | `number` | `6` | 1 … 12 | — | — | Fractal noise octaves. |
| `frequency` | `number` | `3` | 0.001 … 10000 | — | — | Noise features across the terrain's longer extent. |
| `lacunarity` | `number` | `2` | 1 … 8 | — | — | Frequency multiplier per octave. |
| `gain` | `number` | `0.5` | 0 … 1 | — | — | Amplitude multiplier per octave. |
| `warp` | `number` | `0` | 0 … 100 | — | — | Domain warp strength (0: none). |
| `mask` | `TerrainMask \| null` | `null` | — | — | — | The macro shape; absent is the fbm alone. |

```rust
/// The noise source: fbm with its domain warp over the terrain's own extent and the mask, normalised so its lowest and highest samples stand at minHeight and maxHeight. Terrain-relative: two terrains do not join at a shared edge.
#[og::desc]
pub struct TerrainNoiseDesc {
    /// Height of the lowest sample.
    #[og::unit(m)]
    pub minHeight: f32,
    /// Height of the highest sample.
    #[og::default(48)]
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Fractal noise octaves.
    #[og::default(6)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// Noise features across the terrain's longer extent.
    #[og::default(3)]
    #[og::min(0.001)]
    #[og::max(10000)]
    pub frequency: f32,
    /// Frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// Amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Domain warp strength (0: none).
    #[og::min(0)]
    #[og::max(100)]
    pub warp: f32,
    /// The macro shape; absent is the fbm alone.
    pub mask: Option<TerrainMask>,
}
```

<sub>Module `procgen` line 1194</sub>
