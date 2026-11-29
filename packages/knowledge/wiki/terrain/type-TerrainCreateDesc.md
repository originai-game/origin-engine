<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainCreateDesc"></a>

### `TerrainCreateDesc` (desc struct)

Create a terrain directly at run time from a heightmap Float32Array (for example from og.procgen.heightmap or og.procgen.noiseGrid), with optional biome control map, holes, material layers and height-field collision. Drawn, sampled, edited, stamped and collided with exactly like a cooked terrain.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector2` | `{ x: 64, y: 64 }` | — | `m` | — | World extent along x and z. |
| `columns` | `number` | `65` | 2 … 4097 | — | — | Height samples along x (at least 2). |
| `rows` | `number` | `65` | 2 … 4097 | — | — | Height samples along z (at least 2). |
| `heights` | `Float32Array` | — | — | — | — | Row-major heights in metres (`columns * rows` values, -z to +z, -x to +x). |
| `control` | `Uint8Array \| null` | `null` | — | — | — | Optional RGBA8 control map pages (`controlWidth * controlHeight * 4 * pages` bytes, 4 layers per page). |
| `controlWidth` | `number` | `0` | ≤ 4096 | — | — | Control map width in texels (0 defaults to `columns`). |
| `controlHeight` | `number` | `0` | ≤ 4096 | — | — | Control map height in texels (0 defaults to `rows`). |
| `holes` | `Uint8Array \| null` | `null` | — | — | — | Optional per-cell hole mask (`(columns - 1) * (rows - 1)` bytes; non-zero cuts a hole). |
| `layers` | `readonly TerrainLayerDesc[]` | `[]` | — | — | — | Material layers (up to 16; empty creates one default neutral layer). |
| `heightBlend` | `number` | `0.15` | 0 … 1 | — | — | Height-blend transition window between layers (0: linear weights). |
| `seaLevel` | `number` | `0` | — | `m` | — | Reference sea level height reported in TerrainInfo.seaLevel. |
| `collision` | `boolean` | `true` | — | — | — | Register a physics height-field collider under TerrainInfo.geometry. |
| `castShadows` | `boolean` | `true` | — | — | — | Whether the terrain casts shadows by default. |

```rust
/// Create a terrain directly at run time from a heightmap Float32Array (for example from og.procgen.heightmap or og.procgen.noiseGrid), with optional biome control map, holes, material layers and height-field collision. Drawn, sampled, edited, stamped and collided with exactly like a cooked terrain.
#[og::desc]
pub struct TerrainCreateDesc {
    /// World extent along x and z.
    #[og::default(64, 64)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Height samples along x (at least 2).
    #[og::default(65)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Height samples along z (at least 2).
    #[og::default(65)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// Row-major heights in metres (`columns * rows` values, -z to +z, -x to +x).
    pub heights: Float32Array,
    /// Optional RGBA8 control map pages (`controlWidth * controlHeight * 4 * pages` bytes, 4 layers per page).
    pub control: Option<Uint8Array>,
    /// Control map width in texels (0 defaults to `columns`).
    #[og::max(4096)]
    pub controlWidth: u32,
    /// Control map height in texels (0 defaults to `rows`).
    #[og::max(4096)]
    pub controlHeight: u32,
    /// Optional per-cell hole mask (`(columns - 1) * (rows - 1)` bytes; non-zero cuts a hole).
    pub holes: Option<Uint8Array>,
    /// Material layers (up to 16; empty creates one default neutral layer).
    pub layers: List<TerrainLayerDesc>,
    /// Height-blend transition window between layers (0: linear weights).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    pub heightBlend: f32,
    /// Reference sea level height reported in TerrainInfo.seaLevel.
    #[og::unit(m)]
    pub seaLevel: f32,
    /// Register a physics height-field collider under TerrainInfo.geometry.
    #[og::default(true)]
    pub collision: bool,
    /// Whether the terrain casts shadows by default.
    #[og::default(true)]
    pub castShadows: bool,
}
```

<sub>Module `terrain` line 722</sub>
