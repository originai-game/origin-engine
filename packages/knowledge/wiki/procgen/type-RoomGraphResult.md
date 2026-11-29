<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomGraphResult"></a>

### `RoomGraphResult` (struct)

What og.procgen.roomGraph made.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rooms` | `readonly PlacedRoom[]` | `[]` | — | — | — | One per node, in node order. |
| `cells` | `Uint8Array` | — | — | — | — | width × height, row-major from the top: 0 wall, 1 room floor, 2 corridor, 3 a locked door. |
| `doors` | `readonly RoomDoor[]` | `[]` | — | — | — | One per locked edge. |
| `order` | `Uint32Array` | — | — | — | — | The rooms a player reaches from the start, collecting every key on the way, in the order reached. |
| `solvable` | `boolean` | `false` | — | — | — | Every room is reachable (the order holds them all). |
| `attempt` | `number` | `0` | — | — | — | The try that succeeded, from 1. |

```rust
/// What og.procgen.roomGraph made.
pub struct RoomGraphResult {
    /// One per node, in node order.
    pub rooms: List<PlacedRoom>,
    /// width × height, row-major from the top: 0 wall, 1 room floor, 2 corridor, 3 a locked door.
    pub cells: Uint8Array,
    /// One per locked edge.
    pub doors: List<RoomDoor>,
    /// The rooms a player reaches from the start, collecting every key on the way, in the order reached.
    pub order: Uint32Array,
    /// Every room is reachable (the order holds them all).
    pub solvable: bool,
    /// The try that succeeded, from 1.
    pub attempt: u32,
}
```

<sub>Module `procgen` line 781</sub>
