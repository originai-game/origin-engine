<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="record-RoomJoined"></a>

### `og.RoomJoined` (event)

roomCreate, roomJoin or quickPlay finished, or the host put this engine in a room (`og run --room`, a Play link to a room): sent at the start of the tick after the host answered. It arrives again, ok true with a new peer number, when the host took the room back after a lost connection. With ok false the engine is in no room and `reason` says why.

Token `og.RoomJoined`, registered under the schema name `og.RoomJoined`; its value type is `RoomJoined`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | Whether this engine is in the room now. |
| `room` | `string` | `""` | — | — | — | The room's id (at most 63 bytes); empty when not ok. |
| `peer` | `number` | `0` | — | — | — | This engine's peer number. |
| `peers` | `number` | `0` | — | — | — | How many peers are in the room, this one included. |
| `reason` | `string` | `""` | — | — | — | Why it failed: `unavailable` (no rooms here), `not_found`, `full`, `invalid`, `offline`, `timeout` (quick play matched nobody in time) or `cancelled` (roomLeave while joining), then a colon and the host's words; empty when ok. |

```rust
/// roomCreate, roomJoin or quickPlay finished, or the host put this engine in a room (`og run --room`, a Play link to a room): sent at the start of the tick after the host answered. It arrives again, ok true with a new peer number, when the host took the room back after a lost connection. With ok false the engine is in no room and `reason` says why.
#[og::event]
pub struct RoomJoined {
    /// Whether this engine is in the room now.
    pub ok: bool,
    /// The room's id (at most 63 bytes); empty when not ok.
    pub room: String,
    /// This engine's peer number.
    pub peer: u32,
    /// How many peers are in the room, this one included.
    pub peers: u32,
    /// Why it failed: `unavailable` (no rooms here), `not_found`, `full`, `invalid`, `offline`, `timeout` (quick play matched nobody in time) or `cancelled` (roomLeave while joining), then a colon and the host's words; empty when ok.
    pub reason: String,
}
```

<sub>Module `platform` line 856</sub>
