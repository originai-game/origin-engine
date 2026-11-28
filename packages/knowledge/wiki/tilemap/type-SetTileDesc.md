<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-SetTileDesc"></a>

### `SetTileDesc` (desc struct)

One cell to change.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the og.Tilemap. |
| `layer` | `string` | `""` | — | — | — | The layer's name. |
| `x` | `number` | `0` | — | — | — | The column (0 is the left). |
| `y` | `number` | `0` | — | — | — | The row (0 is the top). |
| `tile` | `number` | `-1` | ≥ -1 | — | — | A tile layer: the tile id, -1 empty. A terrain layer: 1 fills, 0 clears, and the neighbours re-tile. |

```rust
/// One cell to change.
#[og::desc]
pub struct SetTileDesc {
    /// The entity with the og.Tilemap.
    pub entity: Entity,
    /// The layer's name.
    pub layer: String,
    /// The column (0 is the left).
    pub x: u32,
    /// The row (0 is the top).
    pub y: u32,
    /// A tile layer: the tile id, -1 empty. A terrain layer: 1 fills, 0 clears, and the neighbours re-tile.
    #[og::default(-1)]
    #[og::min(-1)]
    pub tile: i32,
}
```

<sub>Module `tilemap` line 207</sub>
