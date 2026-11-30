<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-ColorVision"></a>

### `ColorVision` (enum)

A colour vision deficiency filter (UiDesc.colorVision).

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | Typical colour vision: no filter. |
| `"protanopia"` | No red-sensitive cones: reds dark, red and green confused. |
| `"deuteranopia"` | No green-sensitive cones: red and green confused. |
| `"tritanopia"` | No blue-sensitive cones: blue and green, yellow and violet confused. |

```rust
/// A colour vision deficiency filter (UiDesc.colorVision).
pub enum ColorVision {
    /// Typical colour vision: no filter.
    none,
    /// No red-sensitive cones: reds dark, red and green confused.
    protanopia,
    /// No green-sensitive cones: red and green confused.
    deuteranopia,
    /// No blue-sensitive cones: blue and green, yellow and violet confused.
    tritanopia,
}
```

<sub>Module `ui` line 460</sub>
