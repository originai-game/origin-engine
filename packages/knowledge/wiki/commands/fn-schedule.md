<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="fn-schedule"></a>

### `og.commands.schedule`

Schedule a script on simulation time, from the current tick.

```ts
og.commands.schedule(world: World, script: string): Result<CommandsReport>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `script` | `string` | no | `t:action[:args];...` with t in simulation seconds. |

**Returns** `Result<CommandsReport>`: The report, or the first malformed step.

Binding symbol `og_commands_schedule` · publish builds: dropped

```rust
/// Schedule a script on simulation time, from the current tick.
#[og::returns("The report, or the first malformed step.")]
pub fn schedule(
    /// The world.
    world: World,
    /// `t:action[:args];...` with t in simulation seconds.
    script: String,
) -> Result<CommandsReport> {
}
```

<sub>Module `commands` line 163</sub>
