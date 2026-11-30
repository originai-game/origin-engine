<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFurnish"></a>

### `BuildingFurnish` (struct)

Pieces a room takes (beds, tables, shelves): each a `width` × `depth` footprint on the floor that keeps `clear` metres from doors, the stairs and the other pieces, and stands under a window only below its sill. Places up to `count` per room, as many as fit.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rooms` | `readonly number[]` | `[]` | — | — | — | The rooms it furnishes, their indices in BuildingInterior.rooms; empty: every room. |
| `from` | `number` | `0` | — | — | — | The first storey, from 0. |
| `to` | `number` | `4294967295` | — | — | — | The last storey. |
| `at` | `BuildingFurnishAt` | `"wall"` | — | — | — | Where each piece stands. |
| `pieces` | `readonly ModularPick[]` | `[]` | — | — | — | The pieces, each drawn by weight. |
| `width` | `number` | `1` | ≥ 0.001 | `m` | — | Its footprint along the wall. |
| `depth` | `number` | `0.5` | ≥ 0.001 | `m` | — | Its footprint out from the wall. |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its height: it stands under a window only if no taller than the sill. |
| `count` | `number` | `1` | — | — | — | The most it places in one room. |
| `clear` | `number` | `0.6` | ≥ 0 | `m` | — | Metres it keeps from doorways (either side), the stairs and the other pieces. |

```rust
/// Pieces a room takes (beds, tables, shelves): each a `width` × `depth` footprint on the floor that keeps `clear` metres from doors, the stairs and the other pieces, and stands under a window only below its sill. Places up to `count` per room, as many as fit.
pub struct BuildingFurnish {
    /// The rooms it furnishes, their indices in BuildingInterior.rooms; empty: every room.
    pub rooms: List<u32>,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Where each piece stands.
    pub at: BuildingFurnishAt,
    /// The pieces, each drawn by weight.
    pub pieces: List<ModularPick>,
    /// Its footprint along the wall.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// Its footprint out from the wall.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub depth: f64,
    /// Its height: it stands under a window only if no taller than the sill.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f64,
    /// The most it places in one room.
    #[og::default(1)]
    pub count: u32,
    /// Metres it keeps from doorways (either side), the stairs and the other pieces.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f64,
}
```

<sub>Module `procgen` line 2876</sub>
