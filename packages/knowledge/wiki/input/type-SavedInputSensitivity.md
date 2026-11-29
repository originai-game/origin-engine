<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-SavedInputSensitivity"></a>

### `SavedInputSensitivity` (struct)

One saved sensitivity, under its action's name.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `device` | `InputDevice` | `"keyboardMouse"` | — | — | — | Device class. |
| `scale` | `number` | `1` | — | — | — | Analog multiplier. |
| `invertX` | `boolean` | `false` | — | — | — | Inverted x axis. |
| `invertY` | `boolean` | `false` | — | — | — | Inverted y axis. |

```rust
/// One saved sensitivity, under its action's name.
pub struct SavedInputSensitivity {
    /// Device class.
    pub device: InputDevice,
    /// Analog multiplier.
    #[og::default(1)]
    pub scale: f32,
    /// Inverted x axis.
    pub invertX: bool,
    /// Inverted y axis.
    pub invertY: bool,
}
```

<sub>Module `input` line 568</sub>
