<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostEvent"></a>

### `RoomHostEvent` (union)

An ordered room event from its provider to the engine.

Tagged by `type`.

| Case | Payload | Doc |
|---|---|---|
| `type: "joined"` | [`RoomHostJoined`](../hosttransport/type-RoomHostJoined.md#type-RoomHostJoined) | This client joined. |
| `type: "peer_joined"` | [`RoomHostPeerJoined`](../hosttransport/type-RoomHostPeerJoined.md#type-RoomHostPeerJoined) | Another peer joined. |
| `type: "peer_left"` | [`RoomHostPeerLeft`](../hosttransport/type-RoomHostPeerLeft.md#type-RoomHostPeerLeft) | A peer departed. |
| `type: "message"` | [`RoomHostMessage`](../hosttransport/type-RoomHostMessage.md#type-RoomHostMessage) | A peer sent a message. |
| `type: "left"` | [`RoomHostLeft`](../hosttransport/type-RoomHostLeft.md#type-RoomHostLeft) | This client left. |
| `type: "error"` | [`RoomHostError`](../hosttransport/type-RoomHostError.md#type-RoomHostError) | An operation was refused. |

```rust
/// An ordered room event from its provider to the engine.
#[og::union(tag = "type")]
pub enum RoomHostEvent {
    /// This client joined.
    joined(RoomHostJoined),
    /// Another peer joined.
    peer_joined(RoomHostPeerJoined),
    /// A peer departed.
    peer_left(RoomHostPeerLeft),
    /// A peer sent a message.
    message(RoomHostMessage),
    /// This client left.
    left(RoomHostLeft),
    /// An operation was refused.
    error(RoomHostError),
}
```

<sub>Module `hosttransport` line 137</sub>
