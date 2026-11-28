<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="type-NetShapeDesc"></a>

### `NetShapeDesc` (desc struct)

A game's own input shape (og.net.shape): the record each seat's input fills in place of og.PlayerInput, and the commands a seat gives on single ticks (an RTS's orders).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `input` | `AnyComponent \| null` | `null` | — | — | — | The component every seat's input fills, one entity per player, in place of og.PlayerInput: a game's own with a u32 `player` field (the seat, set by the game); a u32 `tick`, when it has one, is written as og.PlayerInput's is. og.net.submitInput gives this peer's. Null keeps og.PlayerInput. |
| `command` | `AnyComponent \| null` | `null` | — | — | — | The component whose values are the commands (og.net.command, read with og.net.commands): a game's own with a u32 `player` field, which the engine sets to the seat that gave the command. Used as a record shape only: no entity needs to carry it. Null: no commands. |
| `maxCommands` | `number` | `32` | 1 … 256 | — | — | The most commands one seat gives for one tick; og.net.command refuses one more. |

```rust
/// A game's own input shape (og.net.shape): the record each seat's input fills in place of og.PlayerInput, and the commands a seat gives on single ticks (an RTS's orders).
#[og::desc]
pub struct NetShapeDesc {
    /// The component every seat's input fills, one entity per player, in place of og.PlayerInput: a game's own with a u32 `player` field (the seat, set by the game); a u32 `tick`, when it has one, is written as og.PlayerInput's is. og.net.submitInput gives this peer's. Null keeps og.PlayerInput.
    pub input: Option<AnyComponent>,
    /// The component whose values are the commands (og.net.command, read with og.net.commands): a game's own with a u32 `player` field, which the engine sets to the seat that gave the command. Used as a record shape only: no entity needs to carry it. Null: no commands.
    pub command: Option<AnyComponent>,
    /// The most commands one seat gives for one tick; og.net.command refuses one more.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(256)]
    pub maxCommands: u32,
}
```

<sub>Module `net` line 158</sub>
