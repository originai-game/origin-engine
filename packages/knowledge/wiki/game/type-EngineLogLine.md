<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineLogLine"></a>

### `EngineLogLine` (struct)

A drained engine log line.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | Tick that produced the line. |
| `warning` | `boolean` | `false` | — | — | — | Whether this is a warning. |
| `text` | `string` | `""` | — | — | — | Human-readable message. |

```rust
/// A drained engine log line.
pub struct EngineLogLine {
    /// Tick that produced the line.
    pub tick: f64,
    /// Whether this is a warning.
    pub warning: bool,
    /// Human-readable message.
    pub text: String,
}
```

<sub>Module `game` line 141</sub>
