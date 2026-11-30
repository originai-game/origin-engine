<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-heightmap"></a>

### `og.procgen.heightmap`

Run a terrain's stages (the same TerrainDesc as `file.terrain`) and answer its heightmap and material control map as native TypedArrays (hand directly to og.terrain.create).

Also known as: runtime heightmap, terrain generation at run time, hydraulic erosion, thermal erosion, biome map, material map, terrain texturing rules, terrain edit layer, sculpt, flatten, brush, stamp, paint terrain, non-destructive edit

```ts
og.procgen.heightmap(desc?: TerrainDesc, heights?: Float32Array | null, preserve?: Float32Array | null): Result<HeightmapResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `TerrainDesc` | yes | Size, source and stages. |
| `heights` | `Float32Array \| null` | yes | The source when desc.noise is absent: row-major metres (columns × rows), used as they are. |
| `preserve` | `Float32Array \| null` | yes | The preserve stage's weights, columns × rows in 0..1. |

**Returns** `Result<HeightmapResult>`: Refused for invalid dimensions, a parameter outside its range, a source missing or given twice, preserve weights without a preserve stage, rivers, materials or shore without the flow or sea they read, materials after a painting stage, or an edit's shape or stamp that is not finite or whole.

Binding symbol `og_procgen_heightmap` · publish builds: kept

```rust
/// Run a terrain's stages (the same TerrainDesc as `file.terrain`) and answer its heightmap and material control map as native TypedArrays (hand directly to og.terrain.create).
#[og::aliases(
    "runtime heightmap, terrain generation at run time, hydraulic erosion, thermal erosion, biome map, material map, terrain texturing rules, terrain edit layer, sculpt, flatten, brush, stamp, paint terrain, non-destructive edit"
)]
#[og::returns(
    "Refused for invalid dimensions, a parameter outside its range, a source missing or given twice, preserve weights without a preserve stage, rivers, materials or shore without the flow or sea they read, materials after a painting stage, or an edit's shape or stamp that is not finite or whole."
)]
pub fn heightmap(
    /// Size, source and stages.
    desc: TerrainDesc,
    /// The source when desc.noise is absent: row-major metres (columns × rows), used as they are.
    #[og::optional]
    heights: Option<Float32Array>,
    /// The preserve stage's weights, columns × rows in 0..1.
    #[og::optional]
    preserve: Option<Float32Array>,
) -> Result<HeightmapResult> {
}
```

<sub>Module `procgen` line 2080</sub>
