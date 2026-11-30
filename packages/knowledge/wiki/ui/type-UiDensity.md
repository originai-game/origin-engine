<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiDensity"></a>

### `UiDensity` (enum)

Target control and spacing density resolved from the active UI layout and style pack.

A string: one of the variants below. The zero value is `"auto"`.

| Variant | Doc |
|---|---|
| `"auto"` | Follow the viewport and pointer class. |
| `"compact"` | Tighter control heights and margins. |
| `"comfortable"` | Generous spacing for menus and desktop reading. |
| `"touch"` | 44-point touch-friendly hit targets. |
| `"pad"` | Gamepad-oriented generous spacing. |

```rust
/// Target control and spacing density resolved from the active UI layout and style pack.
pub enum UiDensity {
    /// Follow the viewport and pointer class.
    auto,
    /// Tighter control heights and margins.
    compact,
    /// Generous spacing for menus and desktop reading.
    comfortable,
    /// 44-point touch-friendly hit targets.
    touch,
    /// Gamepad-oriented generous spacing.
    pad,
}
```

<sub>Module `ui` line 146</sub>
