<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-padDevice"></a>

### `og.input.padDevice`

A pad's family (Xbox, PlayStation, Switch or a generic pad), from its vendor id, else the name its mapping gives. Null for a pad that is not connected.

```ts
og.input.padDevice(world: World, pad: number): InputDevice | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `pad` | `number` | no | The pad, 0 to 7. |

**Returns** `InputDevice | null`.

Binding symbol `og_input_pad_device` · publish builds: kept

```rust
/// A pad's family (Xbox, PlayStation, Switch or a generic pad), from its vendor id, else the name its mapping gives. Null for a pad that is not connected.
pub fn padDevice(
    /// The world.
    world: World,
    /// The pad, 0 to 7.
    pad: u32,
) -> Option<InputDevice> {
}
```

<sub>Module `input` line 690</sub>
