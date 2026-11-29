<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="fn-parse"></a>

### `og.commands.parse`

Parse a script without scheduling it.

```ts
og.commands.parse(script: string): Result<readonly CommandStep[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `script` | `string` | no | `t:action[:args];...` with t in simulation seconds. |

**Returns** `Result<readonly CommandStep[]>`: The steps, or the first malformed step.

Binding symbol `og_commands_parse` · publish builds: dropped

```rust
/// Parse a script without scheduling it.
#[og::returns("The steps, or the first malformed step.")]
pub fn parse(
    /// `t:action[:args];...` with t in simulation seconds.
    script: String,
) -> Result<List<CommandStep>> {
}
```

<sub>Module `commands` line 150</sub>
