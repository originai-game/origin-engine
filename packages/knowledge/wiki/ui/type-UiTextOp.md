<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiTextOp"></a>

### `UiTextOp` (struct)

Text, class or inline style on a node.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID. |
| `text` | `string` | `""` | — | — | — | Text or style declaration. |

```rust
/// Text, class or inline style on a node.
pub struct UiTextOp {
    /// Renderer node ID.
    pub id: u32,
    /// Text or style declaration.
    pub text: String,
}
```

<sub>Module `ui` line 778</sub>
