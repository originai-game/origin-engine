<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-setSensitivity"></a>

### `og.input.setSensitivity`

Set the player's sensitivity and inversion of an axis action on a device class (SensitivityDesc): applied from the next tick's actions, kept by og.input.saveBindings.

```ts
og.input.setSensitivity(world: World, desc?: SensitivityDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `SensitivityDesc` | yes | The action, the device class, the scale and the inversions. |

**Returns** `Result<void>`: Refused for an unknown action, a button action, or a scale that is not above 0.

Binding symbol `og_input_set_sensitivity` · publish builds: kept

```rust
/// Set the player's sensitivity and inversion of an axis action on a device class (SensitivityDesc): applied from the next tick's actions, kept by og.input.saveBindings.
#[og::returns("Refused for an unknown action, a button action, or a scale that is not above 0.")]
pub fn setSensitivity(
    /// The world.
    world: World,
    /// The action, the device class, the scale and the inversions.
    desc: SensitivityDesc,
) -> Result<Void> {
}
```

<sub>Module `input` line 709</sub>
