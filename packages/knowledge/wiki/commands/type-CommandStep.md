<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="type-CommandStep"></a>

### `CommandStep` (struct)

One parsed step of a command script.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `at` | `number` | `0` | — | `s` | — | When it runs, in simulation seconds from the start of the script. |
| `action` | `string` | `""` | — | — | — | The action name. |
| `args` | `readonly string[]` | `[]` | — | — | — | The arguments. |

```rust
/// One parsed step of a command script.
pub struct CommandStep {
    /// When it runs, in simulation seconds from the start of the script.
    #[og::unit(s)]
    pub at: f32,
    /// The action name.
    pub action: String,
    /// The arguments.
    pub args: List<String>,
}
```

<sub>Module `commands` line 101</sub>
