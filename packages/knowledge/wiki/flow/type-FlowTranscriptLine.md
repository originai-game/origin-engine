<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowTranscriptLine"></a>

### `FlowTranscriptLine` (struct)

One entry in a flow's transcript backlog (og.flow.history): a caption shown or a choice taken.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seq` | `number` | `0` | — | — | — | Monotonic sequence number within the flow. |
| `node` | `string` | `""` | — | — | — | The flow node where it occurred. |
| `speaker` | `string` | `""` | — | — | — | The speaker name, if any. |
| `text` | `string` | `""` | — | — | — | The caption text or chosen option text. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Inline style spans over `text`. |
| `chosen` | `boolean` | `false` | — | — | — | True for a choice the player took; false for a spoken caption. |

```rust
/// One entry in a flow's transcript backlog (og.flow.history): a caption shown or a choice taken.
pub struct FlowTranscriptLine {
    /// Monotonic sequence number within the flow.
    pub seq: u32,
    /// The flow node where it occurred.
    pub node: String,
    /// The speaker name, if any.
    pub speaker: String,
    /// The caption text or chosen option text.
    pub text: String,
    /// Inline style spans over `text`.
    pub spans: List<TextSpan>,
    /// True for a choice the player took; false for a spoken caption.
    pub chosen: bool,
}
```

<sub>Module `flow` line 229</sub>
