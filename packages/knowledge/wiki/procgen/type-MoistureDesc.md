<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MoistureDesc"></a>

### `MoistureDesc` (desc struct)

Moisture field weights for biome painting.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `number` | `1` | 0 … 1000000 | — | — | Weight of drainage flow accumulation. |
| `scale` | `number` | `64` | 0.001 … 1000000000 | — | — | Flow count at which moisture reaches saturation. |
| `noise` | `number` | `0.5` | 0 … 1000000 | — | — | Weight of procedural moisture noise. |
| `frequency` | `number` | `6` | 0.001 … 10000 | — | — | Moisture noise frequency across the terrain. |

```rust
/// Moisture field weights for biome painting.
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
    /// Moisture noise frequency across the terrain.
    #[og::default(6)]
    #[og::min(0.001)]
    #[og::max(10000)]
    pub frequency: f32,
}
```

<sub>Module `procgen` line 751</sub>
