<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiLayoutAlign"></a>

### `UiLayoutAlign` (enum)

Cross-axis alignment inside a HUD zone or screen region.

A string: one of the variants below. The zero value is `"start"`.

| Variant | Doc |
|---|---|
| `"start"` | Align to the leading edge. |
| `"center"` | Centre along the cross axis. |
| `"end"` | Align to the trailing edge. |
| `"stretch"` | Stretch to fill the cross axis. |

```rust
/// Cross-axis alignment inside a HUD zone or screen region.
pub enum UiLayoutAlign {
    /// Align to the leading edge.
    start,
    /// Centre along the cross axis.
    center,
    /// Align to the trailing edge.
    end,
    /// Stretch to fill the cross axis.
    stretch,
}
```

<sub>Module `ui` line 202</sub>
