<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-controlGlyph"></a>

### `og.input.controlGlyph`

A control's glyph (what a capture took, before it is applied). Null for a name that names no control.

```ts
og.input.controlGlyph(control: string, device?: InputDevice): InputGlyph | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `control` | `string` | no | The control. |
| `device` | `InputDevice` | yes | The device it is drawn for (a pad's family); omitted is xbox for a pad control. |

**Returns** `InputGlyph | null`.

Binding symbol `og_input_control_glyph` · publish builds: kept

```rust
/// A control's glyph (what a capture took, before it is applied). Null for a name that names no control.
pub fn controlGlyph(
    /// The control.
    control: String,
    /// The device it is drawn for (a pad's family); omitted is xbox for a pad control.
    #[og::optional]
    device: InputDevice,
) -> Option<InputGlyph> {
}
```

<sub>Module `input` line 673</sub>
