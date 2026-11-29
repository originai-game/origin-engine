<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-roomCreate"></a>

### `og.platform.roomCreate`

Create a room and join it. The answer is og.RoomJoined, with the room's id to share (natively the relay names it `room-N`; on the web the platform does).

```ts
og.platform.roomCreate(world: World, desc?: RoomDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `RoomDesc` | yes | Its name and capacity. |

**Returns** `Result<void>`: Refused with no room host (og.platform.roomInfo's host `none`), while in or joining a room (roomLeave first), or for a malformed name.

Binding symbol `og_platform_room_create` · publish builds: kept

```rust
/// Create a room and join it. The answer is og.RoomJoined, with the room's id to share (natively the relay names it `room-N`; on the web the platform does).
#[og::returns(
    "Refused with no room host (og.platform.roomInfo's host `none`), while in or joining a room (roomLeave first), or for a malformed name."
)]
pub fn roomCreate(
    /// The world.
    world: World,
    /// Its name and capacity.
    #[og::optional]
    desc: RoomDesc,
) -> Result<Void> {
}
```

<sub>Module `platform` line 900</sub>
