<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`memoryview`](../memoryview.md) · [index](../index.md)

<a id="type-SystemTimeScale"></a>

### `SystemTimeScale` (struct)

Time-scale facts delivered to a system callback.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scale` | `number` | `0` | — | — | — | Authored simulation time multiplier, read as the game's number. |
| `hitStopTicks` | `number` | `0` | — | — | — | Remaining hit-stop ticks. |
| `scaledDt` | `number` | `0` | — | — | — | This tick's scaled seconds. |
| `scaledElapsed` | `number` | `0` | — | — | — | Accumulated scaled seconds. |

```rust
/// Time-scale facts delivered to a system callback.
pub struct SystemTimeScale {
    /// Authored simulation time multiplier, read as the game's number.
    pub scale: f64,
    /// Remaining hit-stop ticks.
    pub hitStopTicks: f64,
    /// This tick's scaled seconds.
    pub scaledDt: f64,
    /// Accumulated scaled seconds.
    pub scaledElapsed: f64,
}
```

<sub>Module `memoryview` line 5</sub>
