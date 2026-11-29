<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-setDeadzones"></a>

### `og.input.setDeadzones`

A pad's dead zones (or every pad's): the player's setting, kept by og.input.saveBindings.

Also known as: controller dead zone, stick deadzone, gamepad drift, trigger dead zone

```ts
og.input.setDeadzones(world: World, desc?: DeadzoneDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `DeadzoneDesc` | yes | The pad and its dead zones. |

**Returns** `Result<void>`.

Binding symbol `og_input_set_deadzones` · publish builds: kept

```rust
/// A pad's dead zones (or every pad's): the player's setting, kept by og.input.saveBindings.
#[og::aliases("controller dead zone, stick deadzone, gamepad drift, trigger dead zone")]
pub fn setDeadzones(
    /// The world.
    world: World,
    /// The pad and its dead zones.
    desc: DeadzoneDesc,
) -> Result<Void> {
}
```

<sub>Module `input` line 699</sub>
