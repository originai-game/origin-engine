<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-terrainTile"></a>

### `og.procgen.terrainTile`

Make one tile of a tiled terrain (a TerrainDesc with `detail`) at run time, as `file.terrain` cooks it: the macro level over the whole world, then tile (x, z)'s detail. Its heights and control map are samples × samples, its -x, -z corner at x × (samples - 1) × spacing and z × (samples - 1) × spacing metres from the world's -x, -z corner; neighbouring tiles share their edge samples bit for bit. Its settlement's roads are the whole world's; its sites and plots are those whose point (a plot's centre) lies in the tile, so each belongs to one tile. Positions are world-centred.

Also known as: terrain tile, tiled terrain, large world, world tiles, chunked terrain, generate terrain chunk, terrain streaming

```ts
og.procgen.terrainTile(desc: TerrainDesc, x: number, z: number, heights?: Float32Array | null, preserve?: Float32Array | null): Result<HeightmapResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `TerrainDesc` | no | Size, source, stages and the detail level. |
| `x` | `number` | no | The tile's column, 0 to detail.tilesX - 1. |
| `z` | `number` | no | The tile's row, 0 to detail.tilesZ - 1. |
| `heights` | `Float32Array \| null` | yes | The macro source when desc.noise is absent: row-major metres (columns × rows), used as they are. |
| `preserve` | `Float32Array \| null` | yes | The preserve stage's weights, columns × rows in 0..1. |

**Returns** `Result<HeightmapResult>`: Refused for a desc without detail, a tile outside its tiles, or anything og.procgen.heightmap refuses.

Binding symbol `og_procgen_terrain_tile` · publish builds: kept

```rust
/// Make one tile of a tiled terrain (a TerrainDesc with `detail`) at run time, as `file.terrain` cooks it: the macro level over the whole world, then tile (x, z)'s detail. Its heights and control map are samples × samples, its -x, -z corner at x × (samples - 1) × spacing and z × (samples - 1) × spacing metres from the world's -x, -z corner; neighbouring tiles share their edge samples bit for bit. Its settlement's roads are the whole world's; its sites and plots are those whose point (a plot's centre) lies in the tile, so each belongs to one tile. Positions are world-centred.
#[og::aliases(
    "terrain tile, tiled terrain, large world, world tiles, chunked terrain, generate terrain chunk, terrain streaming"
)]
#[og::returns(
    "Refused for a desc without detail, a tile outside its tiles, or anything og.procgen.heightmap refuses."
)]
pub fn terrainTile(
    /// Size, source, stages and the detail level.
    desc: TerrainDesc,
    /// The tile's column, 0 to detail.tilesX - 1.
    x: u32,
    /// The tile's row, 0 to detail.tilesZ - 1.
    z: u32,
    /// The macro source when desc.noise is absent: row-major metres (columns × rows), used as they are.
    #[og::optional]
    heights: Option<Float32Array>,
    /// The preserve stage's weights, columns × rows in 0..1.
    #[og::optional]
    preserve: Option<Float32Array>,
) -> Result<HeightmapResult> {
}
```

<sub>Module `procgen` line 2086</sub>
