<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomGraphDesc"></a>

### `RoomGraphDesc` (desc struct)

A level from a room graph the game writes: prefab rooms for nodes, a corridor for each edge, doors on locked edges.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("level").seed`. |
| `width` | `number` | `64` | 1 … 4096 | — | — | Columns. |
| `height` | `number` | `64` | 1 … 4096 | — | — | Rows. |
| `prefabs` | `readonly RoomPrefab[]` | `[]` | — | — | — | The rooms nodes may take. |
| `nodes` | `readonly RoomNode[]` | `[]` | — | — | — | The graph's rooms. |
| `edges` | `readonly RoomEdge[]` | `[]` | — | — | — | Its connections, in the order corridors are dug. |
| `keys` | `readonly RoomKey[]` | `[]` | — | — | — | The keys and the rooms holding them. |
| `start` | `number` | `0` | — | — | — | The room the player starts in, placed at the centre. |
| `gapMin` | `number` | `2` | ≥ 1 | — | — | The least wall cells between a room and the room it is placed beside. |
| `gapMax` | `number` | `6` | ≥ 1 | — | — | The most. |
| `padding` | `number` | `1` | — | — | — | Wall cells kept between any two rooms and between a room and the edge. |
| `attempts` | `number` | `10` | 1 … 1000 | — | — | Tries before refusing. |

```rust
/// A level from a room graph the game writes: prefab rooms for nodes, a corridor for each edge, doors on locked edges.
#[og::desc]
pub struct RoomGraphDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("level").seed`.
    pub seed: u32,
    /// Columns.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The rooms nodes may take.
    pub prefabs: List<RoomPrefab>,
    /// The graph's rooms.
    pub nodes: List<RoomNode>,
    /// Its connections, in the order corridors are dug.
    pub edges: List<RoomEdge>,
    /// The keys and the rooms holding them.
    pub keys: List<RoomKey>,
    /// The room the player starts in, placed at the centre.
    pub start: u32,
    /// The least wall cells between a room and the room it is placed beside.
    #[og::default(2)]
    #[og::min(1)]
    pub gapMin: u32,
    /// The most.
    #[og::default(6)]
    #[og::min(1)]
    pub gapMax: u32,
    /// Wall cells kept between any two rooms and between a room and the edge.
    #[og::default(1)]
    pub padding: u32,
    /// Tries before refusing.
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(1000)]
    pub attempts: u32,
}
```

<sub>Module `procgen` line 652</sub>
