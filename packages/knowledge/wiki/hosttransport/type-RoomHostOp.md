<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostOp"></a>

### `RoomHostOp` (union)

An ordered room operation from the engine to its provider.

Tagged by `op`.

| Case | Payload | Doc |
|---|---|---|
| `op: "create"` | [`RoomHostCreate`](../hosttransport/type-RoomHostCreate.md#type-RoomHostCreate) | Create a room. |
| `op: "join"` | [`RoomHostJoin`](../hosttransport/type-RoomHostJoin.md#type-RoomHostJoin) | Join a room. |
| `op: "quick"` | [`RoomHostQuick`](../hosttransport/type-RoomHostQuick.md#type-RoomHostQuick) | Find peers in a matchmaking pool. |
| `op: "leave"` | — | Leave the room. |
| `op: "send"` | [`RoomHostSend`](../hosttransport/type-RoomHostSend.md#type-RoomHostSend) | Send a message. |

```rust
/// An ordered room operation from the engine to its provider.
#[og::union(tag = "op")]
pub enum RoomHostOp {
    /// Create a room.
    create(RoomHostCreate),
    /// Join a room.
    join(RoomHostJoin),
    /// Find peers in a matchmaking pool.
    quick(RoomHostQuick),
    /// Leave the room.
    leave,
    /// Send a message.
    send(RoomHostSend),
}
```

<sub>Module `hosttransport` line 57</sub>
