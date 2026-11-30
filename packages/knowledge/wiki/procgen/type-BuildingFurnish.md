<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFurnish"></a>

### `BuildingFurnish` (struct)

A group of pieces a room takes, placed whole or not at all: a main piece `at` a wall, a corner or the middle, with its satellites round it (a table and its chairs, a bed and its side tables). Every piece keeps clear of each door's swing and the 0.85 m before it, a 0.8 m way between the room's doors and stair landings, and the stairs; stays `clear` metres from doorways, the stairs and earlier groups; and stands under a window only below its sill. Seeded candidates (in the open, nearest the middle first) are tried and the first that fits is taken, up to `count` per room.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `roles` | `readonly BuildingRole[]` | `[]` | — | — | — | The roles of the rooms it furnishes; empty: every room. |
| `from` | `number` | `0` | — | — | — | The first storey, from 0. |
| `to` | `number` | `4294967295` | — | — | — | The last storey. |
| `at` | `BuildingFurnishAt` | `"wall"` | — | — | — | Where the main piece stands. |
| `main` | `BuildingFurniture` | `{ pieces: [], width: 1, depth: 0.5, height: 1 }` | — | — | — | The main piece. |
| `satellites` | `readonly BuildingSatellite[]` | `[]` | — | — | — | The pieces round it. |
| `count` | `number` | `1` | — | — | — | The most groups it places in one room. |
| `clear` | `number` | `0.6` | ≥ 0 | `m` | — | Metres every piece keeps from doorways (either side), the stairs and the other groups; in the open, from the walls too. |

```rust
/// A group of pieces a room takes, placed whole or not at all: a main piece `at` a wall, a corner or the middle, with its satellites round it (a table and its chairs, a bed and its side tables). Every piece keeps clear of each door's swing and the 0.85 m before it, a 0.8 m way between the room's doors and stair landings, and the stairs; stays `clear` metres from doorways, the stairs and earlier groups; and stands under a window only below its sill. Seeded candidates (in the open, nearest the middle first) are tried and the first that fits is taken, up to `count` per room.
pub struct BuildingFurnish {
    /// The roles of the rooms it furnishes; empty: every room.
    pub roles: List<BuildingRole>,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Where the main piece stands.
    pub at: BuildingFurnishAt,
    /// The main piece.
    pub main: BuildingFurniture,
    /// The pieces round it.
    pub satellites: List<BuildingSatellite>,
    /// The most groups it places in one room.
    #[og::default(1)]
    pub count: u32,
    /// Metres every piece keeps from doorways (either side), the stairs and the other groups; in the open, from the walls too.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f64,
}
```

<sub>Module `procgen` line 2965</sub>
