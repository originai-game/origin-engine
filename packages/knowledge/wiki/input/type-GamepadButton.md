<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-GamepadButton"></a>

### `GamepadButton` (enum)

A gamepad button in the W3C standard mapping, in its index order (a is button 0).

A string: one of the variants below. The zero value is `"a"`.

| Variant | Doc |
|---|---|
| `"a"` | The bottom face button (A, Cross). |
| `"b"` | The right face button (B, Circle). |
| `"x"` | The left face button (X, Square). |
| `"y"` | The top face button (Y, Triangle). |
| `"leftBumper"` | The left shoulder button. |
| `"rightBumper"` | The right shoulder button. |
| `"leftTrigger"` | The left trigger, as a button (its analog value is the leftTrigger axis). |
| `"rightTrigger"` | The right trigger, as a button. |
| `"back"` | Back, Select or View. |
| `"start"` | Start, Options or Menu. |
| `"leftStick"` | The left stick clicked in. |
| `"rightStick"` | The right stick clicked in. |
| `"up"` | The d-pad's up. |
| `"down"` | The d-pad's down. |
| `"left"` | The d-pad's left. |
| `"right"` | The d-pad's right. |
| `"home"` | The home or guide button. |

```rust
/// A gamepad button in the W3C standard mapping, in its index order (a is button 0).
pub enum GamepadButton {
    /// The bottom face button (A, Cross).
    a,
    /// The right face button (B, Circle).
    b,
    /// The left face button (X, Square).
    x,
    /// The top face button (Y, Triangle).
    y,
    /// The left shoulder button.
    leftBumper,
    /// The right shoulder button.
    rightBumper,
    /// The left trigger, as a button (its analog value is the leftTrigger axis).
    leftTrigger,
    /// The right trigger, as a button.
    rightTrigger,
    /// Back, Select or View.
    back,
    /// Start, Options or Menu.
    start,
    /// The left stick clicked in.
    leftStick,
    /// The right stick clicked in.
    rightStick,
    /// The d-pad's up.
    up,
    /// The d-pad's down.
    down,
    /// The d-pad's left.
    left,
    /// The d-pad's right.
    right,
    /// The home or guide button.
    home,
}
```

<sub>Module `input` line 746</sub>
