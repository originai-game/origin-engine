<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiTreeResult"></a>

### `UiTreeResult` (struct)

The UI's accessibility tree as a screen reader walks it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | False when `within` named no node. |
| `tick` | `number` | `0` | — | — | optional | The tick it was read at. |
| `focus` | `string` | `""` | — | — | optional | The focused node's ref; empty for none. |
| `nodes` | `readonly UiNode[]` | `[]` | — | — | optional | Every node, a parent before its children, siblings in reading order; behind an open modal only the topmost one and what holds it. |
| `error` | `string` | `""` | — | — | optional | Why `within` named no node, when ok is false. |
| `candidates` | `readonly UiCandidate[]` | `[]` | — | — | optional | What it could have meant. |

```rust
/// The UI's accessibility tree as a screen reader walks it.
pub struct UiTreeResult {
    /// False when `within` named no node.
    pub ok: bool,
    /// The tick it was read at.
    #[og::optional]
    pub tick: u32,
    /// The focused node's ref; empty for none.
    #[og::optional]
    pub focus: String,
    /// Every node, a parent before its children, siblings in reading order; behind an open modal only the topmost one and what holds it.
    #[og::optional]
    pub nodes: List<UiNode>,
    /// Why `within` named no node, when ok is false.
    #[og::optional]
    pub error: String,
    /// What it could have meant.
    #[og::optional]
    pub candidates: List<UiCandidate>,
}
```

<sub>Module `probe` line 312</sub>
