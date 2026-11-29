<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="fn-create"></a>

### `og.terrain.create`

Create a procedural terrain at run time from height, control and hole TypedArrays, ready for og.Terrain, og.Collider (shape heightfield), og.Grass, og.TerrainScatter, og.terrain.sample, edit and stamp.

Also known as: runtime terrain, terrain at run time, heightfield from arrays, create heightfield

```ts
og.terrain.create(world: World, desc?: TerrainCreateDesc): Result<TerrainInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `TerrainCreateDesc` | yes | Dimensions, heights, optional control/holes and layers. |

**Returns** `Result<TerrainInfo>`: Refused for invalid dimensions, mismatched array lengths, non-finite heights or more than 16 layers.

Binding symbol `og_terrain_create` · publish builds: kept

```rust
/// Create a procedural terrain at run time from height, control and hole TypedArrays, ready for og.Terrain, og.Collider (shape heightfield), og.Grass, og.TerrainScatter, og.terrain.sample, edit and stamp.
#[og::aliases("runtime terrain, terrain at run time, heightfield from arrays, create heightfield")]
#[og::returns(
    "Refused for invalid dimensions, mismatched array lengths, non-finite heights or more than 16 layers."
)]
pub fn create(
    /// The world.
    world: World,
    /// Dimensions, heights, optional control/holes and layers.
    desc: TerrainCreateDesc,
) -> Result<TerrainInfo> {
}
```

<sub>Module `terrain` line 806</sub>
