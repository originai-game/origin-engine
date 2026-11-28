<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavGridDesc"></a>

### `NavGridDesc` (desc struct)

A grid of square cells over the plane: cell (0, 0)'s lower corner at `origin`, rows running up (row 0 at the bottom). A grid made by og.nav.gridFromTilemap counts its rows as its map does instead.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `32` | 1 … 4096 | — | — | Cells across. |
| `height` | `number` | `32` | 1 … 4096 | — | — | Cells up. |
| `cellSize` | `number` | `1` | 0.01 … 100 | `m` | — | A cell's side. |
| `origin` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | Where cell (0, 0)'s lower corner is (x, y in 2D; x, z in 3D). |
| `costs` | `Uint8Array \| readonly number[] \| null` | `null` | — | — | — | Row-major cell costs from row 0 (0 blocked, 1 normal, up to 255 to avoid) as a Uint8Array (zero-JSON binary transfer) or number array; omitted or empty: every cell 1. |

```rust
/// A grid of square cells over the plane: cell (0, 0)'s lower corner at `origin`, rows running up (row 0 at the bottom). A grid made by og.nav.gridFromTilemap counts its rows as its map does instead.
#[og::desc]
pub struct NavGridDesc {
    /// Cells across.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Cells up.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A cell's side.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// Where cell (0, 0)'s lower corner is (x, y in 2D; x, z in 3D).
    #[og::unit(m)]
    pub origin: Vector2,
    /// Row-major cell costs from row 0 (0 blocked, 1 normal, up to 255 to avoid) as a Uint8Array (zero-JSON binary transfer) or number array; omitted or empty: every cell 1.
    pub costs: Option<OneOf<Uint8Array, List<u32>>>,
}
```

<sub>Module `nav` line 394</sub>
