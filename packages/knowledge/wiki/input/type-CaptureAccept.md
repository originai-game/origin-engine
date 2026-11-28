<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-CaptureAccept"></a>

### `CaptureAccept` (enum)

Which devices a capture takes.

A string: one of the variants below. The zero value is `"any"`.

| Variant | Doc |
|---|---|
| `"any"` | Keyboard, mouse and pads. |
| `"keyboardMouse"` | Keyboard and mouse. |
| `"gamepad"` | Pads. |

```rust
/// Which devices a capture takes.
pub enum CaptureAccept {
    /// Keyboard, mouse and pads.
    any,
    /// Keyboard and mouse.
    keyboardMouse,
    /// Pads.
    gamepad,
}
```

<sub>Module `input` line 244</sub>
