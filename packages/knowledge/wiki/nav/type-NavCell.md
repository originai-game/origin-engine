<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavCell"></a>

### `NavCell` (struct)

A grid cell, counted as the grid counts: a grid from og.nav.grid has row 0 at the bottom, rows running up from its origin; a grid from og.nav.gridFromTilemap has row 0 at the top, as og.tilemap's TileCell, so one cell means one tile in both modules.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | — | — | The column (0 is the left). |
| `y` | `number` | `0` | — | — | — | The row: 0 is the bottom on a grid from og.nav.grid, the top on a grid from og.nav.gridFromTilemap. |
| `inside` | `boolean` | `false` | — | — | — | Whether the point was on the grid. |

```rust
/// A grid cell, counted as the grid counts: a grid from og.nav.grid has row 0 at the bottom, rows running up from its origin; a grid from og.nav.gridFromTilemap has row 0 at the top, as og.tilemap's TileCell, so one cell means one tile in both modules.
pub struct NavCell {
    /// The column (0 is the left).
    pub x: u32,
    /// The row: 0 is the bottom on a grid from og.nav.grid, the top on a grid from og.nav.gridFromTilemap.
    pub y: u32,
    /// Whether the point was on the grid.
    pub inside: bool,
}
```

<sub>Module `nav` line 432</sub>
