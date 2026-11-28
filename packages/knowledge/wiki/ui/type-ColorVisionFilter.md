<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-ColorVisionFilter"></a>

### `ColorVisionFilter` (enum)

What UiDesc.colorVision does to the frame.

A string: one of the variants below. The zero value is `"correct"`.

| Variant | Doc |
|---|---|
| `"correct"` | Recolours the frame so what the deficiency confuses is told apart (daltonisation). |
| `"simulate"` | Shows the frame as a viewer with the deficiency sees it. |

```rust
/// What UiDesc.colorVision does to the frame.
pub enum ColorVisionFilter {
    /// Recolours the frame so what the deficiency confuses is told apart (daltonisation).
    correct,
    /// Shows the frame as a viewer with the deficiency sees it.
    simulate,
}
```

<sub>Module `ui` line 283</sub>
