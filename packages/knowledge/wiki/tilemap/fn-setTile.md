<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="fn-setTile"></a>

### `og.tilemap.setTile`

Change a cell. It applies at once to getTile, and to drawing and colliders at the og.tilemap system (this tick when called before it). Deterministic: equal edits in equal order give equal maps.

Also known as: set cell, erase a tile, place a tile, edit the map, Unity Tilemap.SetTile, Godot set_cell

```ts
og.tilemap.setTile(world: World, desc?: SetTileDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `SetTileDesc` | yes | The map, the layer, the cell and the tile. |

**Returns** `Result<void>`: Refused for an entity whose map is not adopted yet, an unknown layer, a cell outside the map or a tile the tileset lacks.

Binding symbol `og_tilemap_set_tile` · publish builds: kept

```rust
/// Change a cell. It applies at once to getTile, and to drawing and colliders at the og.tilemap system (this tick when called before it). Deterministic: equal edits in equal order give equal maps.
#[og::aliases(
    "set cell, erase a tile, place a tile, edit the map, Unity Tilemap.SetTile, Godot set_cell"
)]
#[og::returns(
    "Refused for an entity whose map is not adopted yet, an unknown layer, a cell outside the map or a tile the tileset lacks."
)]
pub fn setTile(
    /// The world.
    world: World,
    /// The map, the layer, the cell and the tile.
    desc: SetTileDesc,
) -> Result<Void> {
}
```

<sub>Module `tilemap` line 234</sub>
