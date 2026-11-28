<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-glyph"></a>

### `og.input.glyph`

An action's prompt glyph: its first binding on the device (the device used last when omitted); a composite's in one (`W A S D`, `key.wasd`). Null for an unknown action or one with no binding on that device.

```ts
og.input.glyph(world: World, action: string, device?: InputDevice): InputGlyph | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `action` | `string` | no | The action. |
| `device` | `InputDevice` | yes | The device; omitted is the one used last. |

**Returns** `InputGlyph | null`.

Binding symbol `og_input_glyph` · publish builds: kept

```rust
/// An action's prompt glyph: its first binding on the device (the device used last when omitted); a composite's in one (`W A S D`, `key.wasd`). Null for an unknown action or one with no binding on that device.
pub fn glyph(
    /// The world.
    world: World,
    /// The action.
    action: String,
    /// The device; omitted is the one used last.
    #[og::optional]
    device: InputDevice,
) -> Option<InputGlyph> {
}
```

<sub>Module `input` line 624</sub>
