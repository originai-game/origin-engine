<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-roomLeave"></a>

### `og.platform.roomLeave`

Leave the room: og.RoomPeerLeft with this engine's own peer number answers, and the other peers hear it leave after its last message. While joining (quick play waiting for its match) it stops waiting: og.RoomJoined answers with ok false and `cancelled`.

```ts
og.platform.roomLeave(world: World): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `Result<void>`: Refused when in no room and not joining one.

Binding symbol `og_platform_room_leave` · publish builds: kept

```rust
/// Leave the room: og.RoomPeerLeft with this engine's own peer number answers, and the other peers hear it leave after its last message. While joining (quick play waiting for its match) it stops waiting: og.RoomJoined answers with ok false and `cancelled`.
#[og::returns("Refused when in no room and not joining one.")]
pub fn roomLeave(
    /// The world.
    world: World,
) -> Result<Void> {
}
```

<sub>Module `platform` line 862</sub>
