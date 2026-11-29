<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-setMouse"></a>

### `og.input.setMouse`

Set how the host reads the mouse (MouseDesc: raw input). Host only, never world state; fields left out keep their values.

```ts
og.input.setMouse(world: World, desc?: MouseDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `MouseDesc` | yes | The settings. |

**Returns** `Result<void>`: Refused for a world that is not alive.

Binding symbol `og_input_set_mouse` · publish builds: kept

```rust
/// Set how the host reads the mouse (MouseDesc: raw input). Host only, never world state; fields left out keep their values.
#[og::returns("Refused for a world that is not alive.")]
pub fn setMouse(
    /// The world.
    world: World,
    /// The settings.
    desc: MouseDesc,
) -> Result<Void> {
}
```

<sub>Module `input` line 741</sub>
