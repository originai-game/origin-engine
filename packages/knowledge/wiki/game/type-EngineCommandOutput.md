<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineCommandOutput"></a>

### `EngineCommandOutput` (struct)

A command-channel file. Binary media is base64; JSON output is a document, not a host protocol.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | Tick that produced the output. |
| `action` | `string` | `""` | — | — | — | Command action. |
| `file` | `string` | `""` | — | — | — | Destination filename. |
| `kind` | `string` | `""` | — | — | — | png, wav, json or text. |
| `data` | `string` | `""` | — | — | — | Base64 media or document text. |

```rust
/// A command-channel file. Binary media is base64; JSON output is a document, not a host protocol.
pub struct EngineCommandOutput {
    /// Tick that produced the output.
    pub tick: f64,
    /// Command action.
    pub action: String,
    /// Destination filename.
    pub file: String,
    /// png, wav, json or text.
    pub kind: String,
    /// Base64 media or document text.
    pub data: String,
}
```

<sub>Module `game` line 127</sub>
