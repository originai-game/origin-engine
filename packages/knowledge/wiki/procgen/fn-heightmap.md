<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-heightmap"></a>

### `og.procgen.heightmap`

Generate a deterministic eroded terrain heightmap and optional biome control map as native TypedArrays (hand directly to og.terrain.create).

Also known as: runtime heightmap, terrain generation at run time, fluvial erosion, stream power, hydraulic erosion, thermal erosion, biome map

```ts
og.procgen.heightmap(desc?: HeightmapDesc): Result<HeightmapResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `HeightmapDesc` | yes | Size, noise, erosion, river and biome rules. |

**Returns** `Result<HeightmapResult>`: Refused for invalid dimensions or non-finite parameters.

Binding symbol `og_procgen_heightmap` · publish builds: kept

```rust
/// Generate a deterministic eroded terrain heightmap and optional biome control map as native TypedArrays (hand directly to og.terrain.create).
#[og::aliases(
    "runtime heightmap, terrain generation at run time, fluvial erosion, stream power, hydraulic erosion, thermal erosion, biome map"
)]
#[og::returns("Refused for invalid dimensions or non-finite parameters.")]
pub fn heightmap(
    /// Size, noise, erosion, river and biome rules.
    desc: HeightmapDesc,
) -> Result<HeightmapResult> {
}
```

<sub>Module `procgen` line 1133</sub>
