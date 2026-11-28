<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-FillDesc"></a>

### `FillDesc` (desc struct)

A block of cells to write at once: a generated grid (og.procgen's BSP cells or WFC tiles mapped to tile ids).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the og.Tilemap. |
| `layer` | `string` | `""` | — | — | — | The layer's name. |
| `x` | `number` | `0` | — | — | — | The block's left column. |
| `y` | `number` | `0` | — | — | — | The block's top row. |
| `width` | `number` | `0` | — | — | — | The block's width in cells: `tiles` is row-major, `width` per row. |
| `tiles` | `Int32Array \| readonly number[] \| null` | `null` | — | — | — | The cells, as og.tilemap.setTile's `tile`: an Int32Array (zero-JSON binary transfer) or number array of tile ids or -1 on a tile layer, 1 or 0 on a terrain layer (re-tiled once, after every cell is written). |

```rust
/// A block of cells to write at once: a generated grid (og.procgen's BSP cells or WFC tiles mapped to tile ids).
#[og::desc]
pub struct FillDesc {
    /// The entity with the og.Tilemap.
    pub entity: Entity,
    /// The layer's name.
    pub layer: String,
    /// The block's left column.
    pub x: u32,
    /// The block's top row.
    pub y: u32,
    /// The block's width in cells: `tiles` is row-major, `width` per row.
    pub width: u32,
    /// The cells, as og.tilemap.setTile's `tile`: an Int32Array (zero-JSON binary transfer) or number array of tile ids or -1 on a tile layer, 1 or 0 on a terrain layer (re-tiled once, after every cell is written).
    pub tiles: Option<OneOf<Int32Array, List<i32>>>,
}
```

<sub>Module `tilemap` line 249</sub>
