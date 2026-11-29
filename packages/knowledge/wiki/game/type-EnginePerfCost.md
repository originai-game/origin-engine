<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfCost"></a>

### `EnginePerfCost` (struct)

Isolated GPU pass cost.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pass` | `string` | `""` | — | — | — | Pass name. |
| `median` | `number` | `0` | — | — | — | Median milliseconds. |
| `max` | `number` | `0` | — | — | — | Maximum milliseconds. |

```rust
/// Isolated GPU pass cost.
pub struct EnginePerfCost {
    /// Pass name.
    pub pass: String,
    /// Median milliseconds.
    pub median: f64,
    /// Maximum milliseconds.
    pub max: f64,
}
```

<sub>Module `game` line 345</sub>
