<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-defineAction"></a>

### `og.input.defineAction`

Define (or redefine) a gameplay action. A redefinition keeps the player's bindings while they fit it, and its state while its kind stays. Callable anywhere (GameDesc.start, a system); the map is world state, so snapshots carry it. The UI's actions (confirm, back, tabNext, tabPrev, details, rotate) are defined already, in the `ui` action map, which stays live behind the maps setActionMaps names; redefine one to change its defaults.

Also known as: input action, InputAction, Godot InputMap action, key binding

```ts
og.input.defineAction(world: World, desc?: ActionDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `ActionDesc` | yes | The action. |

**Returns** `Result<void>`: Refused, naming the fix, for a binding whose control names none or that does not fit the kind (a stick on a button, a key alone on a two-axis action).

Binding symbol `og_input_define_action` · publish builds: kept

```rust
/// Define (or redefine) a gameplay action. A redefinition keeps the player's bindings while they fit it, and its state while its kind stays. Callable anywhere (GameDesc.start, a system); the map is world state, so snapshots carry it. The UI's actions (confirm, back, tabNext, tabPrev, details, rotate) are defined already, in the `ui` action map, which stays live behind the maps setActionMaps names; redefine one to change its defaults.
#[og::aliases("input action, InputAction, Godot InputMap action, key binding")]
#[og::returns(
    "Refused, naming the fix, for a binding whose control names none or that does not fit the kind (a stick on a button, a key alone on a two-axis action)."
)]
pub fn defineAction(
    /// The world.
    world: World,
    /// The action.
    desc: ActionDesc,
) -> Result<Void> {
}
```

<sub>Module `input` line 397</sub>
