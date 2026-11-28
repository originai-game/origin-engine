<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-TilemapInfo"></a>

### `TilemapInfo` (struct)

What og.load.tilemap loaded.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `map` | `TilemapAsset` | `0` | — | — | — | What Tilemap.map takes. |
| `width` | `number` | `0` | — | — | — | Cells across. |
| `height` | `number` | `0` | — | — | — | Cells down. |
| `tileWidth` | `number` | `0` | — | `m` | — | A cell's width in world units. |
| `tileHeight` | `number` | `0` | — | `m` | — | A cell's height in world units. |
| `layers` | `readonly TileLayerInfo[]` | `[]` | — | — | — | Its layers, drawing order. |
| `objects` | `readonly TileObject[]` | `[]` | — | — | — | Its objects. |
| `orientation` | `TileOrientation` | `"orthogonal"` | — | — | — | How its cells are laid out. |

```rust
/// What og.load.tilemap loaded.
pub struct TilemapInfo {
    /// What Tilemap.map takes.
    pub map: TilemapAsset,
    /// Cells across.
    pub width: u32,
    /// Cells down.
    pub height: u32,
    /// A cell's width in world units.
    #[og::unit(m)]
    pub tileWidth: f32,
    /// A cell's height in world units.
    #[og::unit(m)]
    pub tileHeight: f32,
    /// Its layers, drawing order.
    pub layers: List<TileLayerInfo>,
    /// Its objects.
    pub objects: List<TileObject>,
    /// How its cells are laid out.
    pub orientation: TileOrientation,
}
```

<sub>Module `tilemap` line 112</sub>
