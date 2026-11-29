<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainBreakupDesc"></a>

### `TerrainBreakupDesc` (desc struct)

Walking-scale relief over a tiled terrain's detail: short-wavelength noise added after the detail stages that change the ground, before the materials, at full amplitude where the ground is steep or the stages scoured it (rock breaking through), `soil` of it where it is level and undisturbed, and less where the stages laid sediment down. Graded ground (water, road beds, pads) keeps its shape.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `NoiseKind` | `"ridged"` | — | — | — | Noise basis or fractal shaping (ridged: sharp rock; billow: rounded soil). |
| `octaves` | `number` | `3` | 1 … 8 | — | — | Layers summed. |
| `wavelength` | `number` | `12` | 0.5 … 30 | `m` | — | Metres between the first octave's features. |
| `lacunarity` | `number` | `2` | 1 … 8 | — | — | Frequency multiplier per octave. |
| `gain` | `number` | `0.5` | 0 … 1 | — | — | Amplitude multiplier per octave. |
| `amplitude` | `number` | `0.8` | 0 … 20 | `m` | — | Metres the noise moves rock up and down at most. |
| `soil` | `number` | `0.3` | 0 … 1 | `ratio` | — | The share of the amplitude level, undisturbed ground keeps. |
| `slopeMin` | `number` | `15` | 0 … 90 | `deg` | — | The slope at which the ground starts to turn to rock. |
| `slopeMax` | `number` | `40` | 0 … 90 | `deg` | — | The slope from which it is all rock. |
| `scour` | `number` | `0.5` | ≥ 0.001 | `m` | — | Metres the detail stages lowered (scoured: rock) or raised (sediment: smooth) the ground by for the whole effect. |

```rust
/// Walking-scale relief over a tiled terrain's detail: short-wavelength noise added after the detail stages that change the ground, before the materials, at full amplitude where the ground is steep or the stages scoured it (rock breaking through), `soil` of it where it is level and undisturbed, and less where the stages laid sediment down. Graded ground (water, road beds, pads) keeps its shape.
#[og::desc]
pub struct TerrainBreakupDesc {
    /// Noise basis or fractal shaping (ridged: sharp rock; billow: rounded soil).
    #[og::default(ridged)]
    pub kind: NoiseKind,
    /// Layers summed.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(8)]
    pub octaves: u32,
    /// Metres between the first octave's features.
    #[og::default(12)]
    #[og::min(0.5)]
    #[og::max(30)]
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
    /// Metres the noise moves rock up and down at most.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    pub amplitude: f32,
    /// The share of the amplitude level, undisturbed ground keeps.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub soil: f32,
    /// The slope at which the ground starts to turn to rock.
    #[og::default(15)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMin: f32,
    /// The slope from which it is all rock.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMax: f32,
    /// Metres the detail stages lowered (scoured: rock) or raised (sediment: smooth) the ground by for the whole effect.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub scour: f32,
}
```

<sub>Module `procgen` line 1864</sub>
