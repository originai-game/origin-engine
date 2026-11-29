<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="fn-edit"></a>

### `og.terrain.edit`

Change a terrain under a round brush: raise, lower, flatten or smooth its heights (the renderer, physics and og.terrain.sample see the change from the next frame and tick), or paint a layer into its control map (making one when it has none).

Also known as: deform terrain, sculpt, dig, crater, heightmap edit, Unity TerrainData.SetHeights

```ts
og.terrain.edit(world: World, data: TerrainData, brush?: TerrainBrush): Result<TerrainEdit>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `data` | `TerrainData` | no | The terrain. |
| `brush` | `TerrainBrush` | yes | What to do and where. |

**Returns** `Result<TerrainEdit>`: Refused for an unknown terrain, a layer beyond its layers, or a brush that misses it.

Binding symbol `og_terrain_edit` · publish builds: kept

```rust
/// Change a terrain under a round brush: raise, lower, flatten or smooth its heights (the renderer, physics and og.terrain.sample see the change from the next frame and tick), or paint a layer into its control map (making one when it has none).
#[og::aliases("deform terrain, sculpt, dig, crater, heightmap edit, Unity TerrainData.SetHeights")]
#[og::returns(
    "Refused for an unknown terrain, a layer beyond its layers, or a brush that misses it."
)]
pub fn edit(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// What to do and where.
    brush: TerrainBrush,
) -> Result<TerrainEdit> {
}
```

<sub>Module `terrain` line 829</sub>
