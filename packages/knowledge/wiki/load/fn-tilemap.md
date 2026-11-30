<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-tilemap"></a>

### `og.load.tilemap`

Load a cooked map (a `file.tilemap`, a Tiled `.tmj` or an LDtk `.ldtk`), its tilesets and their textures. Loading the same path again answers the same handles.

```ts
og.load.tilemap(world: World, path: string): Result<TilemapInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer and tilemaps own it. |
| `path` | `string` | no | The map's asset id, such as `maps/room.tmj`. |

**Returns** `Result<TilemapInfo>`: Refused for a path not in the bundle, a missing tileset or texture, or a terrain its tileset lacks.

Binding symbol `og_load_tilemap` · publish builds: kept

```rust
/// Load a cooked map (a `file.tilemap`, a Tiled `.tmj` or an LDtk `.ldtk`), its tilesets and their textures. Loading the same path again answers the same handles.
#[og::returns(
    "Refused for a path not in the bundle, a missing tileset or texture, or a terrain its tileset lacks."
)]
pub fn tilemap(
    /// The world whose renderer and tilemaps own it.
    world: World,
    /// The map's asset id, such as `maps/room.tmj`.
    path: String,
) -> Result<TilemapInfo> {
}
```

<sub>Module `load` line 705</sub>
