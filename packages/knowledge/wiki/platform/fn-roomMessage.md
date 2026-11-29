<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-roomMessage"></a>

### `og.platform.roomMessage`

A message og.RoomMessage announced: who sent it and what it carries. The engine keeps the last 256.

```ts
og.platform.roomMessage(world: World, message: number): RoomMessageData | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `message` | `number` | no | og.RoomMessage.message. |

**Returns** `RoomMessageData | null`: Null for a number never given, or a message older than the last 256.

Binding symbol `og_platform_room_message` · publish builds: kept

```rust
/// A message og.RoomMessage announced: who sent it and what it carries. The engine keeps the last 256.
#[og::custom]
#[og::returns("Null for a number never given, or a message older than the last 256.")]
pub fn roomMessage(
    /// The world.
    world: World,
    /// og.RoomMessage.message.
    message: u32,
) -> Option<RoomMessageData> {
}
```

<sub>Module `platform` line 973</sub>
