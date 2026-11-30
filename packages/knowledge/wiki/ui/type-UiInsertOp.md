<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiInsertOp"></a>

### `UiInsertOp` (struct)

Attach a child; before 4294967295 appends it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `parent` | `number` | `0` | — | — | — | Parent node; zero is the surface. |
| `child` | `number` | `0` | — | — | — | Child node. |
| `before` | `number` | `0` | — | — | — | Sibling to precede, or 4294967295 to append. |

```rust
/// Attach a child; before 4294967295 appends it.
pub struct UiInsertOp {
    /// Parent node; zero is the surface.
    pub parent: u32,
    /// Child node.
    pub child: u32,
    /// Sibling to precede, or 4294967295 to append.
    pub before: u32,
}
```

<sub>Module `ui` line 1022</sub>
