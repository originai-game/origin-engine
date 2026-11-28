<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="fn-setLayer"></a>

### `og.terrain.setLayer`

Replace a terrain's layer look and rules (its textures stay). Drawn from the next frame.

```ts
og.terrain.setLayer(world: World, data: TerrainData, index: number, layer?: TerrainLayerDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `data` | `TerrainData` | no | The terrain. |
| `index` | `number` | no | The layer, from 0. |
| `layer` | `TerrainLayerDesc` | yes | The layer. |

**Returns** `Result<void>`: Refused for an unknown terrain or layer.

Binding symbol `og_terrain_set_layer` · publish builds: kept

```rust
/// Replace a terrain's layer look and rules (its textures stay). Drawn from the next frame.
#[og::returns("Refused for an unknown terrain or layer.")]
pub fn setLayer(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The layer, from 0.
    index: u32,
    /// The layer.
    layer: TerrainLayerDesc,
) -> Result<Void> {
}
```

<sub>Module `terrain` line 861</sub>
