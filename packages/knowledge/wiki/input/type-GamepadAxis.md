<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-GamepadAxis"></a>

### `GamepadAxis` (enum)

An analog input of a gamepad.

A string: one of the variants below. The zero value is `"leftX"`.

| Variant | Doc |
|---|---|
| `"leftX"` | The left stick's x, -1 (left) to 1 (right). |
| `"leftY"` | The left stick's y, -1 (up) to 1 (down), as the Gamepad API reports it. |
| `"rightX"` | The right stick's x. |
| `"rightY"` | The right stick's y, down positive. |
| `"leftTrigger"` | The left trigger, 0 to 1. |
| `"rightTrigger"` | The right trigger, 0 to 1. |

```rust
/// An analog input of a gamepad.
pub enum GamepadAxis {
    /// The left stick's x, -1 (left) to 1 (right).
    leftX,
    /// The left stick's y, -1 (up) to 1 (down), as the Gamepad API reports it.
    leftY,
    /// The right stick's x.
    rightX,
    /// The right stick's y, down positive.
    rightY,
    /// The left trigger, 0 to 1.
    leftTrigger,
    /// The right trigger, 0 to 1.
    rightTrigger,
}
```

<sub>Module `input` line 784</sub>
