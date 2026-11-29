<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostJoined"></a>

### `RoomHostJoined` (struct)

A successful room join.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `room` | `string` | `""` | — | — | — | Room id. |
| `peer` | `number` | `0` | — | — | — | This client's peer number. |
| `peers` | `readonly RoomHostPeer[]` | `[]` | — | — | — | Peers already present, including this client. |

```rust
/// A successful room join.
pub struct RoomHostJoined {
    /// Room id.
    pub room: String,
    /// This client's peer number.
    pub peer: u32,
    /// Peers already present, including this client.
    pub peers: List<RoomHostPeer>,
}
```

<sub>Module `hosttransport` line 80</sub>
