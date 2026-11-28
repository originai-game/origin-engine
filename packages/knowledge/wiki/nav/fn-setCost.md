<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-setCost"></a>

### `og.nav.setCost`

Change a grid cell's cost (0 blocks it): agents on the grid re-plan, flow fields over it rebuild.

```ts
og.nav.setCost(world: World, grid: Navigation, x: number, y: number, cost: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `grid` | `Navigation` | no | The grid. |
| `x` | `number` | no | The column. |
| `y` | `number` | no | The row, as NavCell.y: 0 is the bottom on a grid from og.nav.grid, the top on a grid from og.nav.gridFromTilemap (a tile's row). |
| `cost` | `number` | no | 0 blocked, 1 normal, up to 255. |

**Returns** `Result<void>`: Refused for an unknown grid or a cell outside it.

Binding symbol `og_nav_set_cost` · publish builds: kept

```rust
/// Change a grid cell's cost (0 blocks it): agents on the grid re-plan, flow fields over it rebuild.
#[og::returns("Refused for an unknown grid or a cell outside it.")]
pub fn setCost(
    /// The world.
    world: World,
    /// The grid.
    grid: Navigation,
    /// The column.
    x: u32,
    /// The row, as NavCell.y: 0 is the bottom on a grid from og.nav.grid, the top on a grid from og.nav.gridFromTilemap (a tile's row).
    y: u32,
    /// 0 blocked, 1 normal, up to 255.
    cost: u32,
) -> Result<Void> {
}
```

<sub>Module `nav` line 593</sub>
