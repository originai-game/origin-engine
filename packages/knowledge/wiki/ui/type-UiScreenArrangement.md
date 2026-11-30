<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiScreenArrangement"></a>

### `UiScreenArrangement` (enum)

Spatial arrangement of a ScreenStage.

A string: one of the variants below. The zero value is `"rail-start"`.

| Variant | Doc |
|---|---|
| `"rail-start"` | Leading rail anchored to the start edge with optional trailing aside. |
| `"rail-end"` | Trailing rail anchored to the end edge with optional leading aside. |
| `"center"` | Centred single column bounded by measure. |
| `"split"` | Two-column split (main and aside). |
| `"bottom-stack"` | Bottom-anchored stack (portrait menus, loading footers). |
| `"sheet"` | Full-width bottom sheet anchored to the bottom edge. |

```rust
/// Spatial arrangement of a ScreenStage.
pub enum UiScreenArrangement {
    /// Leading rail anchored to the start edge with optional trailing aside.
    #[og::name("rail-start")]
    railStart,
    /// Trailing rail anchored to the end edge with optional leading aside.
    #[og::name("rail-end")]
    railEnd,
    /// Centred single column bounded by measure.
    center,
    /// Two-column split (main and aside).
    split,
    /// Bottom-anchored stack (portrait menus, loading footers).
    #[og::name("bottom-stack")]
    bottomStack,
    /// Full-width bottom sheet anchored to the bottom edge.
    sheet,
}
```

<sub>Module `ui` line 222</sub>
