<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-NoiseGridDesc"></a>

### `NoiseGridDesc` (desc struct)

A grid of noise samples, row-major from (x, y), `step` apart: a height field, a biome map, a cave mask.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `noise` | `FbmDesc` | `{}` | — | — | — | The noise. |
| `width` | `number` | `64` | 1 … 4096 | — | — | Samples across. |
| `height` | `number` | `64` | 1 … 4096 | — | — | Samples down. |
| `x` | `number` | `0` | — | — | — | The first sample's x. |
| `y` | `number` | `0` | — | — | — | The first sample's y. |
| `z` | `number` | `0` | — | — | — | The slice (3D noise only). |
| `step` | `number` | `1` | ≥ 0 | — | — | The distance between samples. |

```rust
/// A grid of noise samples, row-major from (x, y), `step` apart: a height field, a biome map, a cave mask.
#[og::desc]
pub struct NoiseGridDesc {
    /// The noise.
    pub noise: FbmDesc,
    /// Samples across.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Samples down.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The first sample's x.
    pub x: f32,
    /// The first sample's y.
    pub y: f32,
    /// The slice (3D noise only).
    pub z: f32,
    /// The distance between samples.
    #[og::default(1)]
    #[og::min(0)]
    pub step: f32,
}
```

<sub>Module `procgen` line 62</sub>
