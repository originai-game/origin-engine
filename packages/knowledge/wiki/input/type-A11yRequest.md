<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-A11yRequest"></a>

### `A11yRequest` (struct)

A screen reader's request on a UI control: the web shell's accessibility mirror sends it when a reader focuses, activates or adjusts a mirrored node, and a native window sends it for the platform's reader. Raises an A11yAction event; the UI acts on it at the start of the next frame.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `A11yActionKind` | `"focus"` | — | — | — | What is asked. |
| `path` | `string` | `""` | — | — | — | The node's id in the UI's accessibility tree, as text. |

```rust
/// A screen reader's request on a UI control: the web shell's accessibility mirror sends it when a reader focuses, activates or adjusts a mirrored node, and a native window sends it for the platform's reader. Raises an A11yAction event; the UI acts on it at the start of the next frame.
pub struct A11yRequest {
    /// What is asked.
    pub action: A11yActionKind,
    /// The node's id in the UI's accessibility tree, as text.
    pub path: String,
}
```

<sub>Module `input` line 979</sub>
