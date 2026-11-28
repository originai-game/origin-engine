<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-setActionMaps"></a>

### `og.input.setActionMaps`

The action maps whose actions are live, first the one whose bindings win a control another action map also binds (`["vehicle", "gameplay"]`: E exits the car, not interacts). Empty (the default) is every action map, none winning. Takes effect from the next tick's actions.

```ts
og.input.setActionMaps(world: World, actionMaps: readonly string[]): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `actionMaps` | `readonly string[]` | no | The live action maps, by priority. |

**Returns** `void`.

Binding symbol `og_input_set_action_maps` · publish builds: kept

```rust
/// The action maps whose actions are live, first the one whose bindings win a control another action map also binds (`["vehicle", "gameplay"]`: E exits the car, not interacts). Empty (the default) is every action map, none winning. Takes effect from the next tick's actions.
pub fn setActionMaps(
    /// The world.
    world: World,
    /// The live action maps, by priority.
    actionMaps: List<String>,
) {
}
```

<sub>Module `input` line 507</sub>
