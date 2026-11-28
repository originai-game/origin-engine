<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="record-RoomPeerJoined"></a>

### `og.RoomPeerJoined` (event)

Another peer joined this engine's room.

Token `og.RoomPeerJoined`, registered under the schema name `og.RoomPeerJoined`; its value type is `RoomPeerJoined`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `peer` | `number` | `0` | — | — | — | Its peer number. |
| `peers` | `number` | `0` | — | — | — | How many peers are in the room now. |

```rust
/// Another peer joined this engine's room.
#[og::event]
pub struct RoomPeerJoined {
    /// Its peer number.
    pub peer: u32,
    /// How many peers are in the room now.
    pub peers: u32,
}
```

<sub>Module `platform` line 796</sub>
