<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-roomSend"></a>

### `og.platform.roomSend`

Send a message to every other peer in the room, or to one: a JSON value, or bytes (a Uint8Array). It arrives as og.RoomMessage, after every earlier message of this peer.

```ts
og.platform.roomSend(world: World, data: Uint8Array | unknown, to?: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `data` | `Uint8Array \| unknown` | no | What to send: a Uint8Array, or any JSON value; at most 64 KiB encoded. |
| `to` | `number` | yes | The one peer to send it to; omitted is every other peer. |

**Returns** `Result<void>`: Refused when in no room, for a message over 64 KiB, or a peer not in the room.

Binding symbol `og_platform_room_send` · publish builds: kept

```rust
/// Send a message to every other peer in the room, or to one: a JSON value, or bytes (a Uint8Array). It arrives as og.RoomMessage, after every earlier message of this peer.
#[og::custom]
#[og::returns("Refused when in no room, for a message over 64 KiB, or a peer not in the room.")]
pub fn roomSend(
    /// The world.
    world: World,
    /// What to send: a Uint8Array, or any JSON value; at most 64 KiB encoded.
    data: OneOf<Bytes, Json>,
    /// The one peer to send it to; omitted is every other peer.
    #[og::optional]
    to: u32,
) -> Result<Void> {
}
```

<sub>Module `platform` line 870</sub>
