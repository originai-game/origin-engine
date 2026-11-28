<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-TilemapDesc"></a>

### `TilemapDesc` (desc struct)

A map to make at run time: empty layers on tilesets the bundle cooked.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `16` | ≥ 1 | — | — | Cells across. |
| `height` | `number` | `16` | ≥ 1 | — | — | Cells down. |
| `tilePixelWidth` | `number` | `16` | ≥ 1 | — | — | A tile's width in pixels (its cell's). |
| `tilePixelHeight` | `number` | `16` | ≥ 1 | — | — | A tile's height in pixels (its cell's; half the width for the usual isometric diamond). |
| `tileSize` | `number` | `1` | — | — | — | World units per tile width. |
| `orientation` | `TileOrientation` | `"orthogonal"` | — | — | — | How the cells are laid out. |
| `tilesets` | `readonly string[]` | `[]` | — | — | — | The tilesets' asset ids (such as `base/tiles/dungeon`). |
| `layers` | `readonly TileLayerDesc[]` | `[]` | — | — | — | The layers, drawing order. |

```rust
/// A map to make at run time: empty layers on tilesets the bundle cooked.
#[og::desc]
pub struct TilemapDesc {
    /// Cells across.
    #[og::default(16)]
    #[og::min(1)]
    pub width: u32,
    /// Cells down.
    #[og::default(16)]
    #[og::min(1)]
    pub height: u32,
    /// A tile's width in pixels (its cell's).
    #[og::default(16)]
    #[og::min(1)]
    pub tilePixelWidth: u32,
    /// A tile's height in pixels (its cell's; half the width for the usual isometric diamond).
    #[og::default(16)]
    #[og::min(1)]
    pub tilePixelHeight: u32,
    /// World units per tile width.
    #[og::default(1)]
    pub tileSize: f32,
    /// How the cells are laid out.
    pub orientation: TileOrientation,
    /// The tilesets' asset ids (such as `base/tiles/dungeon`).
    pub tilesets: List<String>,
    /// The layers, drawing order.
    pub layers: List<TileLayerDesc>,
}
```

<sub>Module `tilemap` line 158</sub>
