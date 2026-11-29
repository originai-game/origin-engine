<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainDetailNoiseDesc"></a>

### `TerrainDetailNoiseDesc` (desc struct)

The detail level's noise: fractal noise in the world frame added to the macro heights, its domain warped, faded in by the macro height from `floor` of it on low ground to all of it from fadeTop, so mountains are more rugged than plains and plains keep relief at walking scale.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `NoiseKind` | `"perlin"` | — | — | — | Noise basis or fractal shaping (ridged: sharp crests). |
| `octaves` | `number` | `5` | 1 … 12 | — | — | Layers summed. |
| `wavelength` | `number` | `200` | ≥ 0.001 | `m` | — | Metres between the first octave's features. |
| `lacunarity` | `number` | `2` | 1 … 8 | — | — | Frequency multiplier per octave. |
| `gain` | `number` | `0.5` | 0 … 1 | — | — | Amplitude multiplier per octave. |
| `amplitude` | `number` | `8` | 0 … 100000 | `m` | — | Metres the noise moves the ground up and down at most. |
| `warp` | `number` | `0` | 0 … 1000000 | `m` | — | Metres two smooth noises of the first wavelength push its domain along x and z (0: none). Past about a tenth of the wavelength the domain folds and draws parallel ridges along the slopes. |
| `fadeBottom` | `number` | `0` | — | `m` | — | The macro height below which only `floor` of the noise shows; it fades in to all of it at fadeTop. Equal to fadeTop or above it: all of it everywhere. |
| `fadeTop` | `number` | `0` | — | `m` | — | The macro height from which the whole noise shows. |
| `floor` | `number` | `0.25` | 0 … 1 | `ratio` | — | The share of the noise kept below fadeBottom: lowlands' relief at walking scale (0: smooth plains). |

```rust
/// The detail level's noise: fractal noise in the world frame added to the macro heights, its domain warped, faded in by the macro height from `floor` of it on low ground to all of it from fadeTop, so mountains are more rugged than plains and plains keep relief at walking scale.
#[og::desc]
pub struct TerrainDetailNoiseDesc {
    /// Noise basis or fractal shaping (ridged: sharp crests).
    pub kind: NoiseKind,
    /// Layers summed.
    #[og::default(5)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// Metres between the first octave's features.
    #[og::default(200)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wavelength: f32,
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
    /// Metres the noise moves the ground up and down at most.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub amplitude: f32,
    /// Metres two smooth noises of the first wavelength push its domain along x and z (0: none). Past about a tenth of the wavelength the domain folds and draws parallel ridges along the slopes.
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub warp: f32,
    /// The macro height below which only `floor` of the noise shows; it fades in to all of it at fadeTop. Equal to fadeTop or above it: all of it everywhere.
    #[og::unit(m)]
    pub fadeBottom: f32,
    /// The macro height from which the whole noise shows.
    #[og::unit(m)]
    pub fadeTop: f32,
    /// The share of the noise kept below fadeBottom: lowlands' relief at walking scale (0: smooth plains).
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub floor: f32,
}
```

<sub>Module `procgen` line 1796</sub>
