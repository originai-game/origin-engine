<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-InputGlyph"></a>

### `InputGlyph` (struct)

A control's glyph, for prompts and a controls screen.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `icon` | `string` | `""` | — | — | — | The icon a style's set draws: `key.space`, `mouse.left`, `xbox.a`, `ps.cross`, `switch.b`, `pad.south`, `xbox.stickL`, `key.wasd`, `touch.tap`. |
| `text` | `string` | `""` | — | — | — | The text that names it: `Space`, `LMB`, `A`, `×`, `L Stick`, `W A S D`. |
| `device` | `InputDevice` | `"keyboardMouse"` | — | — | — | The device it is drawn for. |
| `control` | `string` | `""` | — | — | — | The control it names (a composite's: its parts', space-separated). |

```rust
/// A control's glyph, for prompts and a controls screen.
pub struct InputGlyph {
    /// The icon a style's set draws: `key.space`, `mouse.left`, `xbox.a`, `ps.cross`, `switch.b`, `pad.south`, `xbox.stickL`, `key.wasd`, `touch.tap`.
    pub icon: String,
    /// The text that names it: `Space`, `LMB`, `A`, `×`, `L Stick`, `W A S D`.
    pub text: String,
    /// The device it is drawn for.
    pub device: InputDevice,
    /// The control it names (a composite's: its parts', space-separated).
    pub control: String,
}
```

<sub>Module `input` line 295</sub>
