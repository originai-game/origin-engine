<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-InputDevice"></a>

### `InputDevice` (enum)

A kind of input device: the set a glyph is drawn from, the device used last, and what a pad is.

A string: one of the variants below. The zero value is `"keyboardMouse"`.

| Variant | Doc |
|---|---|
| `"keyboardMouse"` | Keyboard and mouse. |
| `"xbox"` | An Xbox pad (and the family a pad whose kind the host could not tell is drawn as). |
| `"playstation"` | A PlayStation pad. |
| `"switch"` | A Nintendo Switch pad (its south button is B). |
| `"gamepad"` | A generic pad: glyphs name positions (South, East). |
| `"touch"` | A touch screen. |

```rust
/// A kind of input device: the set a glyph is drawn from, the device used last, and what a pad is.
pub enum InputDevice {
    /// Keyboard and mouse.
    keyboardMouse,
    /// An Xbox pad (and the family a pad whose kind the host could not tell is drawn as).
    xbox,
    /// A PlayStation pad.
    playstation,
    /// A Nintendo Switch pad (its south button is B).
    switch,
    /// A generic pad: glyphs name positions (South, East).
    gamepad,
    /// A touch screen.
    touch,
}
```

<sub>Module `input` line 60</sub>
