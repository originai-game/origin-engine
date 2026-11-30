<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiTouchClearance"></a>

### `UiTouchClearance` (enum)

How bottom HUD slots clear on-screen touch controls on coarse-pointer surfaces.

A string: one of the variants below. The zero value is `"stack"`.

| Variant | Doc |
|---|---|
| `"stack"` | Bottom corner slots sit in a dedicated row above the touch band. |
| `"inset"` | Bottom slots gain extra bottom padding above the touch band. |
| `"overlay"` | Touch controls overlay without shifting bottom HUD slots. |

```rust
/// How bottom HUD slots clear on-screen touch controls on coarse-pointer surfaces.
pub enum UiTouchClearance {
    /// Bottom corner slots sit in a dedicated row above the touch band.
    stack,
    /// Bottom slots gain extra bottom padding above the touch band.
    inset,
    /// Touch controls overlay without shifting bottom HUD slots.
    overlay,
}
```

<sub>Module `ui` line 192</sub>
