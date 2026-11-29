<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-A11yAction"></a>

### `og.A11yAction` (event)

A screen reader's request on a UI control (an engine extension): the web shell's accessibility mirror or a native window sends it; the UI takes it at the start of the next frame. A path longer than 255 bytes is refused.

Token `og.A11yAction`, registered under the schema name `og.A11yAction`; its value type is `A11yAction`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `A11yActionKind` | `"focus"` | — | — | — | What is asked. |
| `path` | `string` | `""` | — | — | — | The node's id in the UI's accessibility tree, as text. |
| `name` | `string` | `""` | — | — | — | An `agent` request's action; empty for the others. |
| `value` | `string` | `""` | — | — | — | An `agent` request's argument as text; empty for none. |

```rust
/// A screen reader's request on a UI control (an engine extension): the web shell's accessibility mirror or a native window sends it; the UI takes it at the start of the next frame. A path longer than 255 bytes is refused.
#[og::event]
pub struct A11yAction {
    /// What is asked.
    pub action: A11yActionKind,
    /// The node's id in the UI's accessibility tree, as text.
    pub path: String,
    /// An `agent` request's action; empty for the others.
    pub name: String,
    /// An `agent` request's argument as text; empty for none.
    pub value: String,
}
```

<sub>Module `input` line 1586</sub>
