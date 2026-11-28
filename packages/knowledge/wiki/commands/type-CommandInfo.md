<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="type-CommandInfo"></a>

### `CommandInfo` (struct)

One action as help lists it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | The action name. |
| `usage` | `string` | `""` | — | — | — | Its argument form, such as `screenshot[:path][:full\|:N]`. |
| `doc` | `string` | `""` | — | — | — | One sentence on what it does. |
| `core` | `boolean` | `false` | — | — | — | Shipped with the engine (true) or registered by a module or a game. |

```rust
/// One action as help lists it.
pub struct CommandInfo {
    /// The action name.
    pub name: String,
    /// Its argument form, such as `screenshot[:path][:full|:N]`.
    pub usage: String,
    /// One sentence on what it does.
    pub doc: String,
    /// Shipped with the engine (true) or registered by a module or a game.
    pub core: bool,
}
```

<sub>Module `commands` line 112</sub>
