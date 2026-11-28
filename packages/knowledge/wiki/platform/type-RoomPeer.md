<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-RoomPeer"></a>

### `RoomPeer` (struct)

One peer in the room.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `peer` | `number` | `0` | — | — | — | Its number: the room numbers peers in join order from 0 and never gives one twice. |
| `name` | `string` | `""` | — | — | — | Its name, as its host gave it; empty for none. |
| `local` | `boolean` | `false` | — | — | — | Whether it is this engine. |

```rust
/// One peer in the room.
pub struct RoomPeer {
    /// Its number: the room numbers peers in join order from 0 and never gives one twice.
    pub peer: u32,
    /// Its name, as its host gave it; empty for none.
    pub name: String,
    /// Whether it is this engine.
    pub local: bool,
}
```

<sub>Module `platform` line 741</sub>
