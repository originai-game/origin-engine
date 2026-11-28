<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-QuickPlayDesc"></a>

### `QuickPlayDesc` (desc struct)

Quick play: what this engine waits to be matched for (og.platform.quickPlay).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mode` | `string` | `""` | — | — | — | The mode to play (at most 32 of letters, digits, `.`, `_` and `-`): only engines asking for the same mode and players are matched. Empty is `default`. |
| `players` | `number` | `2` | 1 … 16 | — | — | How many play together: the room is made once this many wait (set og.Lockstep.players to the same). |
| `timeoutMs` | `number` | `30000` | 0 … 600000 | `ms` | — | How long to wait for the others, in milliseconds; then og.RoomJoined says `timeout`. 0 waits until roomLeave. |
| `name` | `string` | `""` | — | — | — | This player's name, as the other peers see it (og.platform.roomPeers); empty for none. |

```rust
/// Quick play: what this engine waits to be matched for (og.platform.quickPlay).
#[og::desc]
pub struct QuickPlayDesc {
    /// The mode to play (at most 32 of letters, digits, `.`, `_` and `-`): only engines asking for the same mode and players are matched. Empty is `default`.
    pub mode: String,
    /// How many play together: the room is made once this many wait (set og.Lockstep.players to the same).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub players: u32,
    /// How long to wait for the others, in milliseconds; then og.RoomJoined says `timeout`. 0 waits until roomLeave.
    #[og::default(30000)]
    #[og::min(0)]
    #[og::max(600000)]
    #[og::unit(ms)]
    pub timeoutMs: u32,
    /// This player's name, as the other peers see it (og.platform.roomPeers); empty for none.
    pub name: String,
}
```

<sub>Module `platform` line 721</sub>
