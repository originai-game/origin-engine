<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-A11yRequest"></a>

### `A11yRequest` (struct)

A screen reader's request on a UI control: the web shell's accessibility mirror sends it when a reader focuses, activates or adjusts a mirrored node, a native window sends it for the platform's reader, and the probe's uiAct sends it for an agent. Raises an A11yAction event; the UI acts on it at the start of the next frame.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `A11yActionKind` | `"focus"` | — | — | — | What is asked. |
| `path` | `string` | `""` | — | — | — | The node's id in the UI's accessibility tree, as text. |
| `name` | `string` | `""` | — | — | optional | An `agent` request's action (`set`, `select`), at most 255 bytes; required for `agent` and refused for the others. |
| `value` | `string` | `""` | — | — | optional | An `agent` request's argument as text (`40`, `High`, `true`), at most 255 bytes. |

```rust
/// A screen reader's request on a UI control: the web shell's accessibility mirror sends it when a reader focuses, activates or adjusts a mirrored node, a native window sends it for the platform's reader, and the probe's uiAct sends it for an agent. Raises an A11yAction event; the UI acts on it at the start of the next frame.
pub struct A11yRequest {
    /// What is asked.
    pub action: A11yActionKind,
    /// The node's id in the UI's accessibility tree, as text.
    pub path: String,
    /// An `agent` request's action (`set`, `select`), at most 255 bytes; required for `agent` and refused for the others.
    #[og::optional]
    pub name: String,
    /// An `agent` request's argument as text (`40`, `High`, `true`), at most 255 bytes.
    #[og::optional]
    pub value: String,
}
```

<sub>Module `input` line 1008</sub>
