<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="fn-register"></a>

### `og.commands.register`

Register an action into the command channel. GameDesc.commands does this for a game's own actions.

Also known as: console command, cheat, debug command, dev console, cvar

```ts
og.commands.register(name: string, handler: CommandHandler, desc?: CommandDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The action name, snake_case, such as `spawn_wave`. |
| `handler` | `CommandHandler` | no | What it does. |
| `desc` | `CommandDesc` | yes | Its usage line and doc. |

**Returns** `Result<void>`: Refused for a name a core action or another registration already uses.

Binding symbol `og_commands_register` · publish builds: dropped

```rust
/// Register an action into the command channel. GameDesc.commands does this for a game's own actions.
#[og::aliases("console command, cheat, debug command, dev console, cvar")]
#[og::custom]
#[og::returns("Refused for a name a core action or another registration already uses.")]
pub fn register(
    /// The action name, snake_case, such as `spawn_wave`.
    name: String,
    /// What it does.
    handler: CommandHandler,
    /// Its usage line and doc.
    desc: CommandDesc,
) -> Result<Void> {
}
```

<sub>Module `commands` line 134</sub>
