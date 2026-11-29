<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-InviteDesc"></a>

### `InviteDesc` (desc struct)

An invite to this game.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `to` | `string` | `""` | — | — | — | The friend's player id (og.platform.friends); empty: the host offers an invite link through the share sheet. |
| `message` | `string` | `""` | — | — | — | What the invite says, at most 120 characters; empty: the host's own words. |
| `payload` | `WireValue` | `null` | — | — | — | What the game hands the invited player (a room id, a level): any JSON, at most 1 KiB encoded; their og.platform.invites carries it back. |

```rust
/// An invite to this game.
#[og::desc]
pub struct InviteDesc {
    /// The friend's player id (og.platform.friends); empty: the host offers an invite link through the share sheet.
    pub to: String,
    /// What the invite says, at most 120 characters; empty: the host's own words.
    pub message: String,
    /// What the game hands the invited player (a room id, a level): any JSON, at most 1 KiB encoded; their og.platform.invites carries it back.
    pub payload: WireValue,
}
```

<sub>Module `platform` line 505</sub>
