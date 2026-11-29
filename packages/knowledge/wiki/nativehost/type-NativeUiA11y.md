<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiA11y"></a>

### `NativeUiA11y` (struct)

The complete accessibility reading for a UI-check frame.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `focused` | `string` | `""` | — | — | — | Focused element path; empty without focus. |
| `focusOrder` | `readonly string[]` | `[]` | — | — | — | Focusable element paths in navigation order. |
| `nodes` | `readonly NativeUiA11yNode[]` | `[]` | — | — | — | Elements with accessibility roles. |

```rust
/// The complete accessibility reading for a UI-check frame.
pub struct NativeUiA11y {
    /// Focused element path; empty without focus.
    pub focused: String,
    /// Focusable element paths in navigation order.
    pub focusOrder: List<String>,
    /// Elements with accessibility roles.
    pub nodes: List<NativeUiA11yNode>,
}
```

<sub>Module `nativehost` line 162</sub>
