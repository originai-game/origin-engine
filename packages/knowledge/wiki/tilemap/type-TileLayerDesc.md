<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-TileLayerDesc"></a>

### `TileLayerDesc` (desc struct)

One layer of a map og.tilemap.create makes (empty).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its name (unique in the map). |
| `tileset` | `number` | `0` | — | — | — | The index of its tileset in TilemapDesc.tilesets. |
| `terrain` | `string` | `""` | — | — | — | An auto-tiling terrain of that tileset: a terrain layer (cells 1 or 0); empty for a tile layer. |
| `z` | `number` | `0` | — | — | — | Its sprite-layer offset from Tilemap.layer. |
| `collision` | `boolean` | `false` | — | — | — | Its solid tiles collide. |
| `colliderLayers` | `number` | `0` | — | — | — | Its colliders' collision layers (0: Tilemap.colliderLayers). |
| `colliderMask` | `number` | `0` | — | — | — | The layers its colliders collide with (0: every layer). |
| `cellColliders` | `boolean` | `false` | — | — | — | Off the orthogonal grid, one collider per solid cell (a diamond or hexagon) instead of one per connected solid region (its outline, the default). |
| `visible` | `boolean` | `true` | — | — | — | Whether it is drawn. |

```rust
/// One layer of a map og.tilemap.create makes (empty).
#[og::desc]
pub struct TileLayerDesc {
    /// Its name (unique in the map).
    pub name: String,
    /// The index of its tileset in TilemapDesc.tilesets.
    pub tileset: u32,
    /// An auto-tiling terrain of that tileset: a terrain layer (cells 1 or 0); empty for a tile layer.
    pub terrain: String,
    /// Its sprite-layer offset from Tilemap.layer.
    pub z: i32,
    /// Its solid tiles collide.
    pub collision: bool,
    /// Its colliders' collision layers (0: Tilemap.colliderLayers).
    pub colliderLayers: u32,
    /// The layers its colliders collide with (0: every layer).
    pub colliderMask: u32,
    /// Off the orthogonal grid, one collider per solid cell (a diamond or hexagon) instead of one per connected solid region (its outline, the default).
    pub cellColliders: bool,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
}
```

<sub>Module `tilemap` line 134</sub>
