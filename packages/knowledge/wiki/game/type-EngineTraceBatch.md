<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineTraceBatch"></a>

### `EngineTraceBatch` (struct)

Chrome trace events retain their extensible event arguments.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `now` | `number` | `0` | — | — | — | Engine monotonic clock in milliseconds. |
| `events` | `readonly EngineTraceEvent[]` | `[]` | — | — | — | Chrome trace events since the last take. |

```rust
/// Chrome trace events retain their extensible event arguments.
pub struct EngineTraceBatch {
    /// Engine monotonic clock in milliseconds.
    pub now: f64,
    /// Chrome trace events since the last take.
    pub events: List<EngineTraceEvent>,
}
```

<sub>Module `game` line 259</sub>
