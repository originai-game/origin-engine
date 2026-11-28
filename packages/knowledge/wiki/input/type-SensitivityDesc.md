<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-SensitivityDesc"></a>

### `SensitivityDesc` (desc struct)

The player's sensitivity and inversion of an axis action on one device class: a look action's mouse and its stick each have their own. Kept by og.input.saveBindings, forgotten by og.input.resetBindings.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `string` | `""` | — | — | — | The action (axis or axis2). |
| `device` | `InputDevice` | `"keyboardMouse"` | — | — | — | The device class it is for: keyboardMouse (the mouse's movement and the wheel; inversion turns the keys over too), any pad family (every pad), or touch (a touch stick). |
| `scale` | `number` | `1` | 0.01 … 100 | — | — | Multiplies the value of the action's analog bindings on that class (the mouse's movement, the wheel, a stick, a trigger, a touch stick), after each binding's own scale: 2 turns twice as far for the same mouse movement. Keys, buttons, the d-pad and composites read whole. |
| `invertX` | `boolean` | `false` | — | — | — | The value's x (an axis action's only value) is turned over. |
| `invertY` | `boolean` | `false` | — | — | — | A two-axis value's y is turned over: inverted look (an action's y is up-positive, so the mouse moved up then reads down). |

```rust
/// The player's sensitivity and inversion of an axis action on one device class: a look action's mouse and its stick each have their own. Kept by og.input.saveBindings, forgotten by og.input.resetBindings.
#[og::desc]
pub struct SensitivityDesc {
    /// The action (axis or axis2).
    pub action: String,
    /// The device class it is for: keyboardMouse (the mouse's movement and the wheel; inversion turns the keys over too), any pad family (every pad), or touch (a touch stick).
    pub device: InputDevice,
    /// Multiplies the value of the action's analog bindings on that class (the mouse's movement, the wheel, a stick, a trigger, a touch stick), after each binding's own scale: 2 turns twice as far for the same mouse movement. Keys, buttons, the d-pad and composites read whole.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    pub scale: f32,
    /// The value's x (an axis action's only value) is turned over.
    pub invertX: bool,
    /// A two-axis value's y is turned over: inverted look (an action's y is up-positive, so the mouse moved up then reads down).
    pub invertY: bool,
}
```

<sub>Module `input` line 307</sub>
