<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-PointerButton"></a>

### `PointerButton` (enum)

A physical pointer button; `none` is a hover move.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | No button. |
| `"left"` | The primary button, or a touch. |
| `"middle"` | The middle button. |
| `"right"` | The secondary button. |

```rust
/// A physical pointer button; `none` is a hover move.
pub enum PointerButton {
    /// No button.
    none,
    /// The primary button, or a touch.
    left,
    /// The middle button.
    middle,
    /// The secondary button.
    right,
}
```

<sub>Module `input` line 847</sub>
