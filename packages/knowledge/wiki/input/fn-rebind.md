<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-rebind"></a>

### `og.input.rebind`

Rebind one slot of an action (or one part of a composite) for the player. With policy refuse (the default) a binding that shares a control with another action of its action map changes nothing and answers the conflicts; swap, replace and allow resolve them. The player's bindings stay until reset and are what og.input.saveBindings writes.

Also known as: remap, key remapping, rebinding, control settings, Unity PerformInteractiveRebinding, Godot InputMap.action_add_event

```ts
og.input.rebind(world: World, desc?: RebindDesc): Result<RebindAnswer>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `RebindDesc` | yes | The action, slot, part, binding and policy. |

**Returns** `Result<RebindAnswer>`: Refused for an unknown or locked action, a slot past one after the last, a part the kind has not, or a binding that does not fit.

Binding symbol `og_input_rebind` · publish builds: kept

```rust
/// Rebind one slot of an action (or one part of a composite) for the player. With policy refuse (the default) a binding that shares a control with another action of its action map changes nothing and answers the conflicts; swap, replace and allow resolve them. The player's bindings stay until reset and are what og.input.saveBindings writes.
#[og::aliases(
    "remap, key remapping, rebinding, control settings, Unity PerformInteractiveRebinding, Godot InputMap.action_add_event"
)]
#[og::returns(
    "Refused for an unknown or locked action, a slot past one after the last, a part the kind has not, or a binding that does not fit."
)]
pub fn rebind(
    /// The world.
    world: World,
    /// The action, slot, part, binding and policy.
    desc: RebindDesc,
) -> Result<RebindAnswer> {
}
```

<sub>Module `input` line 523</sub>
