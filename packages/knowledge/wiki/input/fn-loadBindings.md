<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-loadBindings"></a>

### `og.input.loadBindings`

Take what og.input.saveBindings wrote, in place of the player's settings now. Bindings for an action not defined yet are kept until it is (load at start, before or after defining).

```ts
og.input.loadBindings(world: World, bindings: SavedInputBindings): Result<readonly string[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `bindings` | `SavedInputBindings` | no | The saved settings. |

**Returns** `Result<readonly string[]>`: A warning for each entry it could not take (that action keeps its defaults); refused for values that are not saved bindings.

Binding symbol `og_input_load_bindings` · publish builds: kept

```rust
/// Take what og.input.saveBindings wrote, in place of the player's settings now. Bindings for an action not defined yet are kept until it is (load at start, before or after defining).
#[og::returns(
    "A warning for each entry it could not take (that action keeps its defaults); refused for values that are not saved bindings."
)]
pub fn loadBindings(
    /// The world.
    world: World,
    /// The saved settings.
    bindings: SavedInputBindings,
) -> Result<List<String>> {
}
```

<sub>Module `input` line 600</sub>
