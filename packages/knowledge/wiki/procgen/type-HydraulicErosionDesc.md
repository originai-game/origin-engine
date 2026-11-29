<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-HydraulicErosionDesc"></a>

### `HydraulicErosionDesc` (desc struct)

Droplet-based hydraulic erosion pass (deterministic seeded drops).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `drops` | `number` | `40000` | 0 … 10000000 | — | — | Number of simulated rain drops. |
| `lifetime` | `number` | `30` | 1 … 1000 | — | — | Maximum simulation steps per drop. |
| `radius` | `number` | `3` | 1 … 16 | — | — | Erosion brush radius in height samples. |
| `inertia` | `number` | `0.05` | 0 … 1 | — | — | Directional momentum retained per step. |
| `capacity` | `number` | `4` | 0 … 1000 | — | — | Sediment carrying capacity factor. |
| `deposition` | `number` | `0.3` | 0 … 1 | — | — | Excess sediment deposition speed. |
| `erosion` | `number` | `0.3` | 0 … 1 | — | — | Terrain erosion speed. |
| `evaporation` | `number` | `0.01` | 0 … 1 | — | — | Water evaporation fraction per step. |
| `gravity` | `number` | `4` | 0 … 1000 | — | — | Downslope acceleration factor. |

```rust
/// Droplet-based hydraulic erosion pass (deterministic seeded drops).
#[og::desc]
pub struct HydraulicErosionDesc {
    /// Number of simulated rain drops.
    #[og::default(40000)]
    #[og::min(0)]
    #[og::max(10000000)]
    pub drops: u32,
    /// Maximum simulation steps per drop.
    #[og::default(30)]
    #[og::min(1)]
    #[og::max(1000)]
    pub lifetime: u32,
    /// Erosion brush radius in height samples.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(16)]
    pub radius: u32,
    /// Directional momentum retained per step.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(1)]
    pub inertia: f32,
    /// Sediment carrying capacity factor.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(1000)]
    pub capacity: f32,
    /// Excess sediment deposition speed.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    pub deposition: f32,
    /// Terrain erosion speed.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    pub erosion: f32,
    /// Water evaporation fraction per step.
    #[og::default(0.01)]
    #[og::min(0)]
    #[og::max(1)]
    pub evaporation: f32,
    /// Downslope acceleration factor.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(1000)]
    pub gravity: f32,
}
```

<sub>Module `procgen` line 399</sub>
