<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="type-StreamBudget"></a>

### `StreamBudget` (struct)

The streaming memory budget and every group.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `budget` | `number` | `0` | — | `bytes` | — | The bytes resident and loading groups may take. |
| `used` | `number` | `0` | — | `bytes` | — | The bytes they take now, with what unloaded groups keep for the frame. |
| `kept` | `number` | `0` | — | `bytes` | — | Of `used`, the bytes of assets kept for the frame after their group unloaded (an array a sprite still draws, the map the frame is lit by, ...). |
| `peak` | `number` | `0` | — | `bytes` | — | The most they ever took (never above the budget at the time). |
| `groups` | `readonly StreamStatus[]` | `[]` | — | — | — | Every group, by name. |

```rust
/// The streaming memory budget and every group.
pub struct StreamBudget {
    /// The bytes resident and loading groups may take.
    #[og::unit(bytes)]
    pub budget: f64,
    /// The bytes they take now, with what unloaded groups keep for the frame.
    #[og::unit(bytes)]
    pub used: f64,
    /// Of `used`, the bytes of assets kept for the frame after their group unloaded (an array a sprite still draws, the map the frame is lit by, ...).
    #[og::unit(bytes)]
    pub kept: f64,
    /// The most they ever took (never above the budget at the time).
    #[og::unit(bytes)]
    pub peak: f64,
    /// Every group, by name.
    pub groups: List<StreamStatus>,
}
```

<sub>Module `stream` line 146</sub>
