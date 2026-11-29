<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-FluvialErosionDesc"></a>

### `FluvialErosionDesc` (desc struct)

Fluvial erosion by stream power (implicit, Braun & Willett 2013) with lakes routed through their lowest pass and sediment deposited downstream (Davy & Lague 2009). The terrain's edge and the sea are outlets; heights never fall below the outlet a sample drains to.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `steps` | `number` | `60` | 0 … 10000 | — | — | Time steps. |
| `erosion` | `number` | `0.001` | 0 … 1 | — | — | Erodibility K·Δt of one step, per √m: a sample with drainage area A (m²) a distance L (m) above its receiver closes F / (1 + F) of the height between them, F = erosion·√A / L. |
| `deposition` | `number` | `1` | 0 … 1 | — | — | Deposition coefficient G: a sample keeps G·Qs / A metres of the sediment Qs (m³) arriving from upstream (0: none). |
| `uplift` | `number` | `0` | 0 … 1000 | `m` | — | Uplift per step on every sample that is not an outlet. |
| `diffusion` | `number` | `0.02` | 0 … 1000 | — | — | Hillslope diffusion Kd·Δt per step (linear creep, as FastScape): smooths slope breaks a sample or two wide, such as where eroded land meets the sea. 0: none. |
| `tile` | `number` | `256` | 16 … 4096 | — | — | Samples between the blocks the drainage is solved on (in parallel); drainage organises within about a block. |
| `overlap` | `number` | `64` | 1 … 2048 | — | — | Samples each block reaches past its tile on every side, blending with its neighbour (at most half the tile). |

```rust
/// Fluvial erosion by stream power (implicit, Braun & Willett 2013) with lakes routed through their lowest pass and sediment deposited downstream (Davy & Lague 2009). The terrain's edge and the sea are outlets; heights never fall below the outlet a sample drains to.
#[og::desc]
pub struct FluvialErosionDesc {
    /// Time steps.
    #[og::default(60)]
    #[og::min(0)]
    #[og::max(10000)]
    pub steps: u32,
    /// Erodibility K·Δt of one step, per √m: a sample with drainage area A (m²) a distance L (m) above its receiver closes F / (1 + F) of the height between them, F = erosion·√A / L.
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::max(1)]
    pub erosion: f32,
    /// Deposition coefficient G: a sample keeps G·Qs / A metres of the sediment Qs (m³) arriving from upstream (0: none).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub deposition: f32,
    /// Uplift per step on every sample that is not an outlet.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub uplift: f32,
    /// Hillslope diffusion Kd·Δt per step (linear creep, as FastScape): smooths slope breaks a sample or two wide, such as where eroded land meets the sea. 0: none.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(1000)]
    pub diffusion: f32,
    /// Samples between the blocks the drainage is solved on (in parallel); drainage organises within about a block.
    #[og::default(256)]
    #[og::min(16)]
    #[og::max(4096)]
    pub tile: u32,
    /// Samples each block reaches past its tile on every side, blending with its neighbour (at most half the tile).
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(2048)]
    pub overlap: u32,
}
```

<sub>Module `procgen` line 919</sub>
