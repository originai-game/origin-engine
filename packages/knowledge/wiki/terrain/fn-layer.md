<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="fn-layer"></a>

### `og.terrain.layer`

A terrain's layer as it is now (for a tuning tool: read it, change it, setLayer it).

```ts
og.terrain.layer(world: World, data: TerrainData, index: number): Result<TerrainLayerDesc>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `data` | `TerrainData` | no | The terrain. |
| `index` | `number` | no | The layer, from 0. |

**Returns** `Result<TerrainLayerDesc>`: Refused for an unknown terrain or layer.

Binding symbol `og_terrain_layer` · publish builds: kept

```rust
/// A terrain's layer as it is now (for a tuning tool: read it, change it, setLayer it).
#[og::returns("Refused for an unknown terrain or layer.")]
pub fn layer(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The layer, from 0.
    index: u32,
) -> Result<TerrainLayerDesc> {
}
```

<sub>Module `terrain` line 907</sub>
