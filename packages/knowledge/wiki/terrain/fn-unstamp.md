<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="fn-unstamp"></a>

### `og.terrain.unstamp`

Take a stamp back: the terrain is rebuilt from its initial heights with every other edit and stamp replayed in order, as if it had never been made.

```ts
og.terrain.unstamp(world: World, data: TerrainData, stamp: number): Result<TerrainEdit>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `data` | `TerrainData` | no | The terrain. |
| `stamp` | `number` | no | The id og.terrain.stamp answered. |

**Returns** `Result<TerrainEdit>`: Refused for an unknown terrain or a stamp it does not hold.

Binding symbol `og_terrain_unstamp` · publish builds: kept

```rust
/// Take a stamp back: the terrain is rebuilt from its initial heights with every other edit and stamp replayed in order, as if it had never been made.
#[og::returns("Refused for an unknown terrain or a stamp it does not hold.")]
pub fn unstamp(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The id og.terrain.stamp answered.
    stamp: u32,
) -> Result<TerrainEdit> {
}
```

<sub>Module `terrain` line 890</sub>
