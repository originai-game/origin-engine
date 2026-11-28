<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="type-CommandsReport"></a>

### `CommandsReport` (struct)

What scheduling a script did.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scheduled` | `number` | `0` | — | — | — | Steps scheduled. |
| `untilTick` | `number` | `0` | — | — | — | The tick of the last step. |
| `warnings` | `readonly string[]` | `[]` | — | — | — | Unknown actions and other skipped steps, each naming the fix. |

```rust
/// What scheduling a script did.
pub struct CommandsReport {
    /// Steps scheduled.
    pub scheduled: u32,
    /// The tick of the last step.
    pub untilTick: u32,
    /// Unknown actions and other skipped steps, each naming the fix.
    pub warnings: List<String>,
}
```

<sub>Module `commands` line 124</sub>
