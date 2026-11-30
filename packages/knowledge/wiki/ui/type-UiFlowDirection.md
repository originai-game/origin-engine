<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiFlowDirection"></a>

### `UiFlowDirection` (enum)

Stacking direction inside a HUD slot or zone.

A string: one of the variants below. The zero value is `"row"`.

| Variant | Doc |
|---|---|
| `"row"` | Lay children out horizontally. |
| `"column"` | Stack children vertically. |

```rust
/// Stacking direction inside a HUD slot or zone.
pub enum UiFlowDirection {
    /// Lay children out horizontally.
    row,
    /// Stack children vertically.
    column,
}
```

<sub>Module `ui` line 214</sub>
