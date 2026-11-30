<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineTraceEvent"></a>

### `EngineTraceEvent` (struct)

A Chrome trace event with extensible arguments.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Event name. |
| `cat` | `string` | `""` | — | — | optional | Event category. |
| `ph` | `string` | `""` | — | — | — | Chrome trace phase. |
| `s` | `string` | `""` | — | — | optional | Instant event scope. |
| `pid` | `number` | `0` | — | — | — | Process ID. |
| `tid` | `number` | `0` | — | — | — | Thread ID. |
| `ts` | `number` | `0` | — | — | optional | Timestamp in microseconds. |
| `dur` | `number` | `0` | — | — | optional | Duration in microseconds. |
| `args` | `WireValue` | `null` | — | — | — | Event-specific facts. |

```rust
/// A Chrome trace event with extensible arguments.
pub struct EngineTraceEvent {
    /// Event name.
    pub name: String,
    /// Event category.
    #[og::optional]
    pub cat: String,
    /// Chrome trace phase.
    pub ph: String,
    /// Instant event scope.
    #[og::optional]
    pub s: String,
    /// Process ID.
    pub pid: u32,
    /// Thread ID.
    pub tid: u32,
    /// Timestamp in microseconds.
    #[og::optional]
    pub ts: f64,
    /// Duration in microseconds.
    #[og::optional]
    pub dur: f64,
    /// Event-specific facts.
    pub args: WireValue,
}
```

<sub>Module `game` line 269</sub>
