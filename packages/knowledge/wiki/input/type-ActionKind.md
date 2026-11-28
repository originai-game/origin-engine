<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-ActionKind"></a>

### `ActionKind` (enum)

What an action gives.

A string: one of the variants below. The zero value is `"button"`.

| Variant | Doc |
|---|---|
| `"button"` | On or off: down, justPressed, justReleased, held. An analog control (a trigger, a half axis) presses it at ActionDesc.threshold and lets go under three quarters of it. |
| `"axis"` | One value, -1 to 1: A and D, a stick's x, a trigger (0 to 1), the wheel, the mouse's x movement (CSS px). |
| `"axis2"` | Two values, x right and y up: WASD, a stick, the d-pad, a touch stick, the mouse's movement. |

```rust
/// What an action gives.
pub enum ActionKind {
    /// On or off: down, justPressed, justReleased, held. An analog control (a trigger, a half axis) presses it at ActionDesc.threshold and lets go under three quarters of it.
    button,
    /// One value, -1 to 1: A and D, a stick's x, a trigger (0 to 1), the wheel, the mouse's x movement (CSS px).
    axis,
    /// Two values, x right and y up: WASD, a stick, the d-pad, a touch stick, the mouse's movement.
    axis2,
}
```

<sub>Module `input` line 76</sub>
