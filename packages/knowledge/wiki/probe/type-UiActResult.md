<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiActResult"></a>

### `UiActResult` (struct)

What uiAct did.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | True when the action's input was injected. |
| `node` | `UiNode` | `{ ref: "", parent: "", role: "", name: "", value: "", states: [], actions: [], rect: { x: 0, y: 0, width: 0, height: 0 } }` | — | — | optional | The node it acted on, as it was before. |
| `events` | `number` | `0` | — | — | optional | How many input events it injected (0 when it was so already). |
| `error` | `string` | `""` | — | — | optional | Why it was refused, when ok is false. |
| `candidates` | `readonly UiCandidate[]` | `[]` | — | — | optional | The nodes the selector could have meant, or the options select found. |

```rust
/// What uiAct did.
pub struct UiActResult {
    /// True when the action's input was injected.
    pub ok: bool,
    /// The node it acted on, as it was before.
    #[og::optional]
    pub node: UiNode,
    /// How many input events it injected (0 when it was so already).
    #[og::optional]
    pub events: u32,
    /// Why it was refused, when ok is false.
    #[og::optional]
    pub error: String,
    /// The nodes the selector could have meant, or the options select found.
    #[og::optional]
    pub candidates: List<UiCandidate>,
}
```

<sub>Module `probe` line 352</sub>
