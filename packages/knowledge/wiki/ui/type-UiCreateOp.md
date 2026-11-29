<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiCreateOp"></a>

### `UiCreateOp` (struct)

A node creation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID. |
| `tag` | `UiHostTag` | `"view"` | — | — | — | Host element kind. |

```rust
/// A node creation.
pub struct UiCreateOp {
    /// Renderer node ID.
    pub id: u32,
    /// Host element kind.
    pub tag: UiHostTag,
}
```

<sub>Module `ui` line 771</sub>
