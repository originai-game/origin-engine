<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomPrefab"></a>

### `RoomPrefab` (struct)

A room the room graph may place: `width` × `height` cells, row-major from the top: 0 outside the room (wall), 1 floor, 2 a door (floor where a corridor may start; any floor cell when it has none).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | ≥ 1 | — | — | Columns. |
| `height` | `number` | `0` | ≥ 1 | — | — | Rows. |
| `cells` | `Uint8Array` | — | — | — | — | The cells. |
| `weight` | `number` | `1` | ≥ 0 | — | — | How often it is drawn among a node's prefabs. |

```rust
/// A room the room graph may place: `width` × `height` cells, row-major from the top: 0 outside the room (wall), 1 floor, 2 a door (floor where a corridor may start; any floor cell when it has none).
pub struct RoomPrefab {
    /// Columns.
    #[og::min(1)]
    pub width: u32,
    /// Rows.
    #[og::min(1)]
    pub height: u32,
    /// The cells.
    pub cells: Uint8Array,
    /// How often it is drawn among a node's prefabs.
    #[og::default(1)]
    #[og::min(0)]
    pub weight: f32,
}
```

<sub>Module `procgen` line 608</sub>
