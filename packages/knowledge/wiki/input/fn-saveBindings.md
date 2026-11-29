<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-saveBindings"></a>

### `og.input.saveBindings`

The player's settings to keep (og.platform.saveSettings, a save): every rebound action's bindings, the toggles and the dead zones that differ from the defaults.

```ts
og.input.saveBindings(world: World): Result<SavedInputBindings>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `Result<SavedInputBindings>`.

Binding symbol `og_input_save_bindings` · publish builds: kept

```rust
/// The player's settings to keep (og.platform.saveSettings, a save): every rebound action's bindings, the toggles and the dead zones that differ from the defaults.
pub fn saveBindings(
    /// The world.
    world: World,
) -> Result<SavedInputBindings> {
}
```

<sub>Module `input` line 593</sub>
