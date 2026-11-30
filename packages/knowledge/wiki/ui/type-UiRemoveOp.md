<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiRemoveOp"></a>

### `UiRemoveOp` (struct)

Detach a child.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `parent` | `number` | `0` | — | — | — | Parent node. |
| `child` | `number` | `0` | — | — | — | Child node. |

```rust
/// Detach a child.
pub struct UiRemoveOp {
    /// Parent node.
    pub parent: u32,
    /// Child node.
    pub child: u32,
}
```

<sub>Module `ui` line 1031</sub>
