<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-cellAt"></a>

### `og.nav.cellAt`

The grid cell under a world point, counted as the grid counts its rows (NavCell).

```ts
og.nav.cellAt(world: World, grid: Navigation, point: Vector3): NavCell
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `grid` | `Navigation` | no | The grid. |
| `point` | `Vector3` | no | A world point. |

**Returns** `NavCell`.

Binding symbol `og_nav_cell_at` · publish builds: kept

```rust
/// The grid cell under a world point, counted as the grid counts its rows (NavCell).
pub fn cellAt(
    /// The world.
    world: World,
    /// The grid.
    grid: Navigation,
    /// A world point.
    point: Vector3,
) -> NavCell {
}
```

<sub>Module `nav` line 609</sub>
