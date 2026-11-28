<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-InputBinding"></a>

### `InputBinding` (desc struct)

One binding of an action: a control, or a composite of parts. A binding with neither a control nor parts is an unbound slot.

Controls are strings: a key code (`KeyW`, `Space`); `mouse.left`, `mouse.middle`, `mouse.right`, `mouse.x`, `mouse.y`, `mouse.xy`; `wheel.x`, `wheel.y`; `pad.a` to `pad.home` (GamepadButton's names); `pad.leftX`, `pad.leftY`, `pad.rightX`, `pad.rightY`, `pad.leftTrigger`, `pad.rightTrigger`, `pad.leftXY`, `pad.rightXY`, `pad.dpad`; `touch`. A one-axis control takes `+` or `-` for its half (`pad.leftX+`). Every y is up-positive.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `control` | `string` | `""` | — | — | — | The control; empty for a composite or an unbound slot. |
| `negative` | `string` | `""` | — | — | — | An axis composite's control for -1 (`KeyA`). |
| `positive` | `string` | `""` | — | — | — | An axis composite's control for +1 (`KeyD`). |
| `up` | `string` | `""` | — | — | — | A two-axis composite's control for y = 1 (`KeyW`). |
| `down` | `string` | `""` | — | — | — | A two-axis composite's control for y = -1. |
| `left` | `string` | `""` | — | — | — | A two-axis composite's control for x = -1. |
| `right` | `string` | `""` | — | — | — | A two-axis composite's control for x = 1. |
| `scale` | `number` | `1` | — | — | — | Multiplies the value: the binding's sensitivity (a mouse look's 0.1, a stick's 2); negative inverts it. |
| `invertY` | `boolean` | `false` | — | — | — | A two-axis value's y is turned over (inverted look). |
| `deadzone` | `number` | `0` | 0 … 0.95 | — | — | A pad axis's dead zone for this binding, over the pad's (og.input.setDeadzones) when above 0: values inside it read 0 and the rest is rescaled to reach 1. |

```rust
/// One binding of an action: a control, or a composite of parts. A binding with neither a control nor parts is an unbound slot.
/// Controls are strings: a key code (`KeyW`, `Space`); `mouse.left`, `mouse.middle`, `mouse.right`, `mouse.x`, `mouse.y`, `mouse.xy`; `wheel.x`, `wheel.y`; `pad.a` to `pad.home` (GamepadButton's names); `pad.leftX`, `pad.leftY`, `pad.rightX`, `pad.rightY`, `pad.leftTrigger`, `pad.rightTrigger`, `pad.leftXY`, `pad.rightXY`, `pad.dpad`; `touch`. A one-axis control takes `+` or `-` for its half (`pad.leftX+`). Every y is up-positive.
#[og::desc]
pub struct InputBinding {
    /// The control; empty for a composite or an unbound slot.
    pub control: String,
    /// An axis composite's control for -1 (`KeyA`).
    pub negative: String,
    /// An axis composite's control for +1 (`KeyD`).
    pub positive: String,
    /// A two-axis composite's control for y = 1 (`KeyW`).
    pub up: String,
    /// A two-axis composite's control for y = -1.
    pub down: String,
    /// A two-axis composite's control for x = -1.
    pub left: String,
    /// A two-axis composite's control for x = 1.
    pub right: String,
    /// Multiplies the value: the binding's sensitivity (a mouse look's 0.1, a stick's 2); negative inverts it.
    #[og::default(1)]
    pub scale: f32,
    /// A two-axis value's y is turned over (inverted look).
    pub invertY: bool,
    /// A pad axis's dead zone for this binding, over the pad's (og.input.setDeadzones) when above 0: values inside it read 0 and the rest is rescaled to reach 1.
    #[og::min(0)]
    #[og::max(0.95)]
    pub deadzone: f32,
}
```

<sub>Module `input` line 86</sub>
