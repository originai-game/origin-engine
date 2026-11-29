<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BspDesc"></a>

### `BspDesc` (desc struct)

A dungeon by binary space partition: the area is split in two along its longer side, again and again, each leaf gets a room and every split's halves are joined by an L-shaped corridor (plus optional extra loop corridors).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("dungeon").seed`. |
| `width` | `number` | `48` | 1 … 4096 | — | — | Columns. |
| `height` | `number` | `32` | 1 … 4096 | — | — | Rows. |
| `minRoom` | `number` | `4` | ≥ 1 | — | — | A room's least side, in cells. |
| `maxRoom` | `number` | `12` | ≥ 1 | — | — | A room's greatest side; an area larger than it with its padding is always split. |
| `depth` | `number` | `5` | ≤ 16 | — | — | The most splits, down any branch (up to 2^depth rooms). |
| `padding` | `number` | `1` | — | — | — | Wall cells kept between a room and its leaf's edge. |
| `corridor` | `number` | `1` | ≥ 1 | — | — | Corridor width, in cells. |
| `loops` | `number` | `0` | 0 … 1 | `ratio` | — | Share of nearby non-tree room pairs also connected by loop corridors (0: pure spanning tree, 0.25: rich dungeon loops). |
| `mask` | `Uint8Array` | — | — | — | — | Optional width × height writable cells; zero excludes both rooms and corridors. Corridors route through writable squares at the declared width. Refuses disconnected output rather than clipping rooms or cutting through exclusions. |
| `rooms` | `readonly CellRect[]` | `[]` | — | — | — | Optional non-overlapping authored rooms, retained first in this order; must fit writable cells. Generated rooms avoid them, and the same corridor mechanism connects them. |

```rust
/// A dungeon by binary space partition: the area is split in two along its longer side, again and again, each leaf gets a room and every split's halves are joined by an L-shaped corridor (plus optional extra loop corridors).
#[og::desc]
pub struct BspDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("dungeon").seed`.
    pub seed: u32,
    /// Columns.
    #[og::default(48)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A room's least side, in cells.
    #[og::default(4)]
    #[og::min(1)]
    pub minRoom: u32,
    /// A room's greatest side; an area larger than it with its padding is always split.
    #[og::default(12)]
    #[og::min(1)]
    pub maxRoom: u32,
    /// The most splits, down any branch (up to 2^depth rooms).
    #[og::default(5)]
    #[og::max(16)]
    pub depth: u32,
    /// Wall cells kept between a room and its leaf's edge.
    #[og::default(1)]
    pub padding: u32,
    /// Corridor width, in cells.
    #[og::default(1)]
    #[og::min(1)]
    pub corridor: u32,
    /// Share of nearby non-tree room pairs also connected by loop corridors (0: pure spanning tree, 0.25: rich dungeon loops).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub loops: f32,
    /// Optional width × height writable cells; zero excludes both rooms and corridors. Corridors route through writable squares at the declared width. Refuses disconnected output rather than clipping rooms or cutting through exclusions.
    pub mask: Uint8Array,
    /// Optional non-overlapping authored rooms, retained first in this order; must fit writable cells. Generated rooms avoid them, and the same corridor mechanism connects them.
    pub rooms: List<CellRect>,
}
```

<sub>Module `procgen` line 467</sub>
