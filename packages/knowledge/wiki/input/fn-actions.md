<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-actions"></a>

### `og.input.actions`

Every action, in definition order, with its bindings now and its defaults: what a controls screen lists.

```ts
og.input.actions(world: World): readonly ActionInfo[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `readonly ActionInfo[]`.

Binding symbol `og_input_actions` · publish builds: kept

```rust
/// Every action, in definition order, with its bindings now and its defaults: what a controls screen lists.
pub fn actions(
    /// The world.
    world: World,
) -> List<ActionInfo> {
}
```

<sub>Module `input` line 410</sub>
