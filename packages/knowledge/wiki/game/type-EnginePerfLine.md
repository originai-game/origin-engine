<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfLine"></a>

### `EnginePerfLine` (struct)

Statistics for one performance line.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `line` | `string` | `""` | — | — | — | Line name. |
| `mean` | `number` | `0` | — | — | — | Mean value. |
| `median` | `number` | `0` | — | — | — | Median value. |
| `p95` | `number` | `0` | — | — | — | 95th percentile. |
| `p99` | `number` | `0` | — | — | — | 99th percentile. |
| `max` | `number` | `0` | — | — | — | Maximum value. |
| `frames` | `number` | `0` | — | — | — | Samples counted. |
| `share` | `number` | `0` | — | — | — | Share of median frame interval. |
| `budget` | `number \| null` | `null` | — | — | — | Caller-supplied budget. |
| `over` | `boolean` | `false` | — | — | — | Median exceeds budget. |

```rust
/// Statistics for one performance line.
pub struct EnginePerfLine {
    /// Line name.
    pub line: String,
    /// Mean value.
    pub mean: f64,
    /// Median value.
    pub median: f64,
    /// 95th percentile.
    pub p95: f64,
    /// 99th percentile.
    pub p99: f64,
    /// Maximum value.
    pub max: f64,
    /// Samples counted.
    pub frames: u32,
    /// Share of median frame interval.
    pub share: f64,
    /// Caller-supplied budget.
    pub budget: Option<f64>,
    /// Median exceeds budget.
    pub over: bool,
}
```

<sub>Module `game` line 233</sub>
