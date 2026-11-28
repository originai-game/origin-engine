<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="fn-cellAt"></a>

### `og.tilemap.cellAt`

The cell under a world point (its xy), for a map at its entity's position.

Also known as: world to cell, tile at position, pick a tile, Unity Tilemap.WorldToCell, Godot local_to_map

```ts
og.tilemap.cellAt(world: World, entity: Entity, point: Vector3): TileCell
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity with the og.Tilemap. |
| `point` | `Vector3` | no | A world point. |

**Returns** `TileCell`.

Binding symbol `og_tilemap_cell_at` · publish builds: kept

```rust
/// The cell under a world point (its xy), for a map at its entity's position.
#[og::aliases(
    "world to cell, tile at position, pick a tile, Unity Tilemap.WorldToCell, Godot local_to_map"
)]
pub fn cellAt(
    /// The world.
    world: World,
    /// The entity with the og.Tilemap.
    entity: Entity,
    /// A world point.
    point: Vector3,
) -> TileCell {
}
```

<sub>Module `tilemap` line 330</sub>
