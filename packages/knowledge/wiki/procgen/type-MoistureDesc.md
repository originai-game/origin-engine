<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MoistureDesc"></a>

### `MoistureDesc` (desc struct)

Moisture for the materials: the drainage gathered through each sample mixed with fbm, 0 to 1.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `number` | `1` | 0 … 1000000 | — | — | Weight of drainage flow accumulation. |
| `scale` | `number` | `64` | 0.001 … 1000000000 | — | — | Flow count at which moisture reaches saturation. |
| `noise` | `number` | `0.5` | 0 … 1000000 | — | — | Weight of procedural moisture noise. |
| `frequency` | `number` | `6` | 0.001 … 10000 | — | — | Moisture noise features across the terrain's longer extent. |
| `lacunarity` | `number` | `2` | 1 … 8 | — | — | The moisture noise's frequency multiplier per octave. |
| `gain` | `number` | `0.5` | 0 … 1 | — | — | The moisture noise's amplitude multiplier per octave. |

```rust
/// Moisture for the materials: the drainage gathered through each sample mixed with fbm, 0 to 1.
#[og::desc]
pub struct MoistureDesc {
    /// Weight of drainage flow accumulation.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000000)]
    pub flow: f32,
    /// Flow count at which moisture reaches saturation.
    #[og::default(64)]
    #[og::min(0.001)]
    #[og::max(1000000000)]
    pub scale: f32,
    /// Weight of procedural moisture noise.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1000000)]
    pub noise: f32,
    /// Moisture noise features across the terrain's longer extent.
    #[og::default(6)]
    #[og::min(0.001)]
    #[og::max(10000)]
    pub frequency: f32,
    /// The moisture noise's frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// The moisture noise's amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
}
```

<sub>Module `procgen` line 1089</sub>
