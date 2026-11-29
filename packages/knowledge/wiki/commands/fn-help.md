<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="fn-help"></a>

### `og.commands.help`

Every action the channel knows: core actions in CoreAction order, then registered ones by name.

```ts
og.commands.help(world: World): readonly CommandInfo[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose channel is asked. |

**Returns** `readonly CommandInfo[]`.

Binding symbol `og_commands_help` · publish builds: dropped

```rust
/// Every action the channel knows: core actions in CoreAction order, then registered ones by name.
pub fn help(
    /// The world whose channel is asked.
    world: World,
) -> List<CommandInfo> {
}
```

<sub>Module `commands` line 158</sub>
