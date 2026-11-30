<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfReport"></a>

### `EnginePerfReport` (struct)

A performance report: the extensible report document and its readable rendering.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `json` | `EnginePerfData \| null` | `null` | — | — | — | Performance report document, or null while not recording. |
| `text` | `string` | `""` | — | — | — | Human-readable report. |

```rust
/// A performance report: the extensible report document and its readable rendering.
pub struct EnginePerfReport {
    /// Performance report document, or null while not recording.
    pub json: Option<EnginePerfData>,
    /// Human-readable report.
    pub text: String,
}
```

<sub>Module `game` line 295</sub>
