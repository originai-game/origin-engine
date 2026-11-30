<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiPatchReply"></a>

### `UiPatchReply` (struct)

The OGWire reply, including an operation refusal or a restored presentation checkpoint.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `events` | `readonly UiFiredEvent[]` | `[]` | — | — | — | Pending retained-tree events. |
| `refusal` | `string` | `""` | — | — | — | Empty on success; otherwise the refused operation's reason. |
| `checkpoint` | `Uint8Array \| null` | `null` | — | — | — | A restored checkpoint for TS to apply atomically. |

```rust
/// The OGWire reply, including an operation refusal or a restored presentation checkpoint.
pub struct UiPatchReply {
    /// Pending retained-tree events.
    pub events: List<UiFiredEvent>,
    /// Empty on success; otherwise the refused operation's reason.
    pub refusal: String,
    /// A restored checkpoint for TS to apply atomically.
    pub checkpoint: Option<Uint8Array>,
}
```

<sub>Module `ui` line 1119</sub>
