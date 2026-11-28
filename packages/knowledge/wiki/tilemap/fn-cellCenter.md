<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="fn-cellCenter"></a>

### `og.tilemap.cellCenter`

A cell's centre in world coordinates (z of the map).

```ts
og.tilemap.cellCenter(world: World, entity: Entity, x: number, y: number): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity with the og.Tilemap. |
| `x` | `number` | no | The column. |
| `y` | `number` | no | The row. |

**Returns** `Vector3`.

Binding symbol `og_tilemap_cell_center` · publish builds: kept

```rust
/// A cell's centre in world coordinates (z of the map).
pub fn cellCenter(
    /// The world.
    world: World,
    /// The entity with the og.Tilemap.
    entity: Entity,
    /// The column.
    x: u32,
    /// The row.
    y: u32,
) -> Vector3 {
}
```

<sub>Module `tilemap` line 344</sub>
