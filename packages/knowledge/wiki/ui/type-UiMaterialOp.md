<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiMaterialOp"></a>

### `UiMaterialOp` (struct)

Set or clear a node's custom material.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID. |
| `material` | `UiMaterialBinding \| null` | `null` | — | — | — | The material, or null to clear it. |

```rust
/// Set or clear a node's custom material.
pub struct UiMaterialOp {
    /// Renderer node ID.
    pub id: u32,
    /// The material, or null to clear it.
    pub material: Option<UiMaterialBinding>,
}
```

<sub>Module `ui` line 1006</sub>
