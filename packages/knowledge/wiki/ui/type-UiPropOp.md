<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiPropOp"></a>

### `UiPropOp` (struct)

A node property.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID. |
| `name` | `string` | `""` | — | — | — | Property name. |
| `value` | `string` | `""` | — | — | — | Property text, not JSON. String properties retain their exact spelling; boolean and numeric properties parse according to their name. Empty clears. |

```rust
/// A node property.
pub struct UiPropOp {
    /// Renderer node ID.
    pub id: u32,
    /// Property name.
    pub name: String,
    /// Property text, not JSON. String properties retain their exact spelling;
    /// boolean and numeric properties parse according to their name. Empty clears.
    pub value: String,
}
```

<sub>Module `ui` line 796</sub>
