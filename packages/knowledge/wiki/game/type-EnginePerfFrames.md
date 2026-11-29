<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfFrames"></a>

### `EnginePerfFrames` (struct)

Frame-time histogram drained by field telemetry.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `count` | `number` | `0` | — | — | — | Recorded frame count. |
| `ms` | `number` | `0` | — | — | — | Total rounded milliseconds. |
| `bins` | `readonly number[]` | `[]` | — | — | — | Histogram upper edges in milliseconds. |
| `interval` | `readonly number[]` | `[]` | — | — | — | Frame interval counts by bin. |
| `work` | `readonly number[]` | `[]` | — | — | — | Frame work counts by bin. |
| `hitches` | `number` | `0` | — | — | — | Frames over twice the preceding median interval. |
| `longHitches` | `number` | `0` | — | — | — | Hitches of at least 250 ms. |
| `max` | `number` | `0` | — | — | — | Longest frame interval in milliseconds. |

```rust
/// Frame-time histogram drained by field telemetry.
pub struct EnginePerfFrames {
    /// Recorded frame count.
    pub count: u32,
    /// Total rounded milliseconds.
    pub ms: f64,
    /// Histogram upper edges in milliseconds.
    pub bins: List<f64>,
    /// Frame interval counts by bin.
    pub interval: List<u32>,
    /// Frame work counts by bin.
    pub work: List<u32>,
    /// Frames over twice the preceding median interval.
    pub hitches: u32,
    /// Hitches of at least 250 ms.
    pub longHitches: u32,
    /// Longest frame interval in milliseconds.
    pub max: f64,
}
```

<sub>Module `game` line 387</sub>
