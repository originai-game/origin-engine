<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="fn-load"></a>

### `og.terrain.load`

Load a cooked TS file.terrain output by canonical module/content ID and its layers' textures (or texture arrays, kept resident while it is loaded), and register its height field with physics under TerrainInfo.geometry. Loading the same ID again answers the same terrain. A runtime bundle's terrain is freed with the bundle (og.load.release).

```ts
og.terrain.load(world: World, path: string): Result<TerrainInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | The canonical terrain output ID, such as base/terrain/island. |

**Returns** `Result<TerrainInfo>`: Refused for a path that is not a cooked terrain, or a layer texture that does not load.

Binding symbol `og_terrain_load` · publish builds: kept

```rust
/// Load a cooked TS file.terrain output by canonical module/content ID and its layers' textures (or texture arrays, kept resident while it is loaded), and register its height field with physics under TerrainInfo.geometry. Loading the same ID again answers the same terrain. A runtime bundle's terrain is freed with the bundle (og.load.release).
#[og::returns(
    "Refused for a path that is not a cooked terrain, or a layer texture that does not load."
)]
pub fn load(
    /// The world.
    world: World,
    /// The canonical terrain output ID, such as base/terrain/island.
    path: String,
) -> Result<TerrainInfo> {
}
```

<sub>Module `terrain` line 838</sub>
