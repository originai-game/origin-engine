<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineAdvanceAnswer"></a>

### `EngineAdvanceAnswer` (struct)

A fixed-step answer, including startup readiness. Errors remain values.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | Whether the advance succeeded. |
| `value` | `number` | `0` | — | — | optional | Tick reached. |
| `ready` | `boolean` | `false` | — | — | — | Startup has finished. |
| `reason` | `string` | `""` | — | — | optional | Refusal or failing system. |

```rust
/// A fixed-step answer, including startup readiness. Errors remain values.
pub struct EngineAdvanceAnswer {
    /// Whether the advance succeeded.
    pub ok: bool,
    /// Tick reached.
    #[og::optional]
    pub value: f64,
    /// Startup has finished.
    pub ready: bool,
    /// Refusal or failing system.
    #[og::optional]
    pub reason: String,
}
```

<sub>Module `game` line 35</sub>
