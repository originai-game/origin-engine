<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BspResult"></a>

### `BspResult` (struct)

What og.procgen.bsp made.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rooms` | `readonly CellRect[]` | `[]` | — | — | — | One room per leaf, left before right down the tree. |
| `corridors` | `readonly CellRect[]` | `[]` | — | — | — | Corridor segments, two per split plus loop corridors. |
| `edges` | `readonly [number, number][]` | `[]` | — | — | — | Room adjacency graph edges `[roomA, roomB]` connecting rooms joined by corridors. |
| `cells` | `Uint8Array` | — | — | — | — | width × height, row-major from the top: 0 wall, 1 room, 2 corridor (native Uint8Array over binary wire). |

```rust
/// What og.procgen.bsp made.
pub struct BspResult {
    /// One room per leaf, left before right down the tree.
    pub rooms: List<CellRect>,
    /// Corridor segments, two per split plus loop corridors.
    pub corridors: List<CellRect>,
    /// Room adjacency graph edges `[roomA, roomB]` connecting rooms joined by corridors.
    pub edges: List<Array<u32, 2>>,
    /// width × height, row-major from the top: 0 wall, 1 room, 2 corridor (native Uint8Array over binary wire).
    pub cells: Uint8Array,
}
```

<sub>Module `procgen` line 282</sub>
