<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingSatellite"></a>

### `BuildingSatellite` (struct)

A piece standing at a side of a group's main piece, its footprint `gap` metres off the main piece's.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `piece` | `BuildingFurniture` | `{ pieces: [], width: 1, depth: 0.5, height: 1 }` | — | — | — | The piece. |
| `side` | `BuildingGroupSide` | `"front"` | — | — | — | The side it stands at. |
| `facing` | `BuildingGroupFacing` | `"toward"` | — | — | — | The way it faces. |
| `offset` | `number` | `0` | — | `m` | — | Metres from the middle of that side: toward the main piece's front at its left or right (a bed's side tables at its head: minus half the bed's depth less half the table's), toward its left at its front or back. |
| `gap` | `number` | `0` | ≥ 0 | `m` | — | Metres between the main piece's footprint and its own. |

```rust
/// A piece standing at a side of a group's main piece, its footprint `gap` metres off the main piece's.
pub struct BuildingSatellite {
    /// The piece.
    pub piece: BuildingFurniture,
    /// The side it stands at.
    pub side: BuildingGroupSide,
    /// The way it faces.
    pub facing: BuildingGroupFacing,
    /// Metres from the middle of that side: toward the main piece's front at its left or right (a bed's side tables at its head: minus half the bed's depth less half the table's), toward its left at its front or back.
    #[og::unit(m)]
    pub offset: f64,
    /// Metres between the main piece's footprint and its own.
    #[og::min(0)]
    #[og::unit(m)]
    pub gap: f64,
}
```

<sub>Module `procgen` line 2948</sub>
