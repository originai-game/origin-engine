<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainVolumeDesc"></a>

### `TerrainVolumeDesc` (desc struct)

A terrain's heights and the volumes carved into or added onto them, in order.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector2` | `{ x: 256, y: 256 }` | — | `m` | — | The terrain's extent along x and z, centred on its entity. |
| `columns` | `number` | `257` | 2 … 4097 | — | — | Samples along x. |
| `rows` | `number` | `257` | 2 … 4097 | — | — | Samples along z. |
| `heights` | `Float32Array` | — | — | — | — | The final row-major heights in metres (`columns * rows`), as the terrain draws them: carve after any erosion or edit. |
| `volumes` | `readonly TerrainVolume[]` | `[]` | — | — | — | The volumes, applied in order. |
| `subdivide` | `number` | `2` | 1 … 8 | — | — | Voxels per terrain cell along x and z. |
| `step` | `number` | `0.5` | 0.01 … 100 | `m` | — | Metres between voxel layers. |

```rust
/// A terrain's heights and the volumes carved into or added onto them, in order.
#[og::desc]
pub struct TerrainVolumeDesc {
    /// The terrain's extent along x and z, centred on its entity.
    #[og::default(256, 256)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Samples along x.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// The final row-major heights in metres (`columns * rows`), as the terrain draws them: carve after any erosion or edit.
    pub heights: Float32Array,
    /// The volumes, applied in order.
    pub volumes: List<TerrainVolume>,
    /// Voxels per terrain cell along x and z.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub subdivide: u32,
    /// Metres between voxel layers.
    #[og::default(0.5)]
    #[og::min(0.01)]
    #[og::max(100)]
    #[og::unit(m)]
    pub step: f32,
}
```

<sub>Module `procgen` line 1628</sub>
