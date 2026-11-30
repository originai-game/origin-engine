<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="record-TerrainScatter"></a>

### `og.TerrainScatter` (component)

Scatters copies of a mesh (grass, flowers, stones) over a loaded terrain near the camera, where one of its layers shows: on a jittered grid fixed to the terrain, each cell growing one with the probability of the layer's weight there; or draws the copies of an InstanceSet (`instances`). Over the outer `fade` of `distance` copies shrink and thin out. The renderer places them a chunk at a time, once. They grow over the og.Terrain drawing the same data, placed as it is. Drawn only: no colliders, and the copies are not entities.

Token `og.TerrainScatter`, registered under the schema name `og.TerrainScatter`; its value type is `TerrainScatter`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | The terrain (og.terrain.load's TerrainInfo.data). |
| `geometry` | `Geometry` | `0` | — | — | — | The mesh, its origin at its root. When it belongs to the named impostor model, all of that primitive's node placements are applied in model space, at every distance (including impostorDistance 0). Other geometry must already be in that space. |
| `material` | `Material` | `0` | — | — | — | Its material. |
| `layer` | `number` | `0` | ≤ 15 | — | — | The terrain layer that places it, 0 to 15. With a height blend it grows where the layer is drawn, the layers taken as standing level: a layer whose texture stands higher shows a little past that edge. |
| `anyLayer` | `boolean` | `false` | — | — | — | Grow on every layer, `layer` unread: densityMap and the other rules say where (a cooked file.scatter GPU layer). |
| `density` | `number` | `2` | 0 … 400 | — | tunable | Copies per square metre where the layer's weight is 1. |
| `distance` | `number` | `40` | 0 … 8000 | `m` | tunable | How far from the camera, along x and z, copies are placed: a wood drawn as impostors reaches the horizon. |
| `fade` | `number` | `0.3` | 0 … 1 | `ratio` | tunable | The outer part of `distance` over which copies shrink and thin out to nothing. |
| `minScale` | `number` | `0.8` | ≥ 0 | — | tunable | The smallest copy's uniform scale. |
| `maxScale` | `number` | `1.2` | ≥ 0 | — | tunable | The largest copy's uniform scale. |
| `scaleSkew` | `number` | `0` | -4 … 4 | — | tunable | How copies' scales lean between minScale and maxScale: 0 evenly; above 0 most stand small, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large. Placed instances keep their layer's. |
| `scaleJitter` | `number` | `0` | 0 … 1 | `ratio` | tunable | How far each axis's scale strays from the uniform one, as a share either way (0: uniform). Placed instances keep their layer's. |
| `tilt` | `number` | `0` | 0 … 90 | `deg` | tunable | The most each copy leans from the up it is aligned to, at a random bearing. Placed instances keep their layer's. |
| `sink` | `number` | `0` | 0 … 1 | `ratio` | tunable | How deep each copy is set into the ground, as a share of its height scale times one plus the ground's gradient. Placed instances keep their layer's. |
| `colorVariation` | `number` | `0` | 0 … 1 | `ratio` | tunable | How much each copy's brightness varies, lighter or darker by up to this share, its mesh and its impostor alike (from a hash of its place), so a wood of one model does not read as one green. 0: none. |
| `hueVariation` | `number` | `0` | 0 … 1 | `ratio` | tunable | How far each copy's colour turns warmer (towards yellow) or cooler (towards blue) at its brightness, up to this share, its mesh and its impostor alike. 0: none. |
| `align` | `number` | `0` | 0 … 1 | `ratio` | tunable | How far copies lean with the ground: 0 upright, 1 along its normal. |
| `seed` | `number` | `1` | — | — | — | Another seed places the copies elsewhere. |
| `castShadows` | `boolean` | `true` | — | — | — | Whether the copies cast shadows (grass usually does not: three.js meshes cast only with castShadow set). |
| `sway` | `number` | `0` | 0 … 2 | — | tunable | How much og.Wind sways the copies: 0 still (the default: stones, lamps, furniture), 1 as it blows (grass, leaves), between for stiffer stems. Each vertex above the mesh's origin moves by its height, so model the copy with its root at the origin. |
| `impostor` | `Asset` | `0` | — | — | — | A glTF (og.load.gltf) of the same mesh cooked with an octahedral impostor (`model { impostor true }`): copies past impostorDistance draw as it. Mesh and impostor bounds must agree in model space, else the scatter is skipped (render.scatterIssue). None: the mesh at every distance. |
| `impostorDistance` | `number` | `0` | 0 … 500 | `m` | tunable | How far from the camera, along x and z, copies draw as their mesh before the impostor takes over (crossfaded over the last tenth); past it, out to `distance` (the far field), only cards draw. 0: where a card texel covers a pixel on a copy of maxScale. |
| `noiseScale` | `number` | `8` | 0.1 … 1000 | `m` | tunable | The size of the patches noiseThreshold gathers copies into. |
| `noiseThreshold` | `number` | `0` | 0 … 1 | `ratio` | tunable | Gathers the copies into patches: a cell grows its copy only where a smooth noise of noiseScale patches (0 to 1, about half of it past 0.5) rises past this, the patches' edges thinning over a short band. 0: everywhere. |
| `footprint` | `number` | `0` | 0 … 100 | `m` | tunable | How far, along x and z, this scatter's copies keep from the copies of every og.TerrainScatter placed before it over the same og.Terrain: the larger of the two footprints (trees placed first keep flowers from their trunks). 0: none. |
| `priority` | `number` | `0` | — | — | — | Scatters of a higher priority over the same og.Terrain are placed first, their footprints cleared in the ones after; equal priorities are placed in entity order. |
| `avoidWater` | `number` | `0` | 0 … 100 | `m` | tunable | Grows no copy whose ground stands less than this above an og.Water surface over it (an endless sea everywhere), nor under it: reeds stop short of the shore. 0: anywhere. |
| `densityMap` | `Texture` | `0` | — | — | — | Thins the copies where its red channel is below 1, over the terrain's extent (top row along -z, loaded linear), each copy kept while its own value is below the map's. Drawn only, where the renderer culls on the GPU (RenderCapabilities.compute). 0: none. |
| `gpuPlacement` | `boolean` | `true` | — | — | — | Place the copies on the GPU, a chunk per compute pass by the same rules, nothing per copy on the CPU; matching the CPU's but for the last bits. Without compute (RenderCapabilities.compute), or for a footprint chain too long or wide, the CPU places them. False places every chunk on the CPU. |
| `model` | `Asset` | `0` | — | — | — | A glTF (og.load.gltf) scattered whole, in place of geometry and material: every part with its own material, as one copy, placed and swaying together (a grown tree's wood and its leaves). Cooked with an impostor, copies past impostorDistance draw as it. None: geometry and material. |
| `instances` | `InstanceSet` | `0` | — | — | — | Draws this set's copies of `kind` where it put them, in the entity's frame, instead of placing copies over data (which may then be none; the placement fields do nothing). None: placed over data. |
| `kind` | `number` | `0` | ≤ 65535 | — | — | The kind of `instances` drawn. |

```rust
/// Scatters copies of a mesh (grass, flowers, stones) over a loaded terrain near the camera, where one of its layers shows: on a jittered grid fixed to the terrain, each cell growing one with the probability of the layer's weight there; or draws the copies of an InstanceSet (`instances`). Over the outer `fade` of `distance` copies shrink and thin out. The renderer places them a chunk at a time, once. They grow over the og.Terrain drawing the same data, placed as it is. Drawn only: no colliders, and the copies are not entities.
#[og::component]
pub struct TerrainScatter {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The mesh, its origin at its root. When it belongs to the named impostor model, all of that primitive's node placements are applied in model space, at every distance (including impostorDistance 0). Other geometry must already be in that space.
    pub geometry: Geometry,
    /// Its material.
    pub material: Material,
    /// The terrain layer that places it, 0 to 15. With a height blend it grows where the layer is drawn, the layers taken as standing level: a layer whose texture stands higher shows a little past that edge.
    #[og::max(15)]
    pub layer: u32,
    /// Grow on every layer, `layer` unread: densityMap and the other rules say where (a cooked file.scatter GPU layer).
    pub anyLayer: bool,
    /// Copies per square metre where the layer's weight is 1.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(400)]
    #[og::tunable]
    pub density: f32,
    /// How far from the camera, along x and z, copies are placed: a wood drawn as impostors reaches the horizon.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(8000)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The outer part of `distance` over which copies shrink and thin out to nothing.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub fade: f32,
    /// The smallest copy's uniform scale.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::tunable]
    pub minScale: f32,
    /// The largest copy's uniform scale.
    #[og::default(1.2)]
    #[og::min(0)]
    #[og::tunable]
    pub maxScale: f32,
    /// How copies' scales lean between minScale and maxScale: 0 evenly; above 0 most stand small, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large. Placed instances keep their layer's.
    #[og::min(-4)]
    #[og::max(4)]
    #[og::tunable]
    pub scaleSkew: f32,
    /// How far each axis's scale strays from the uniform one, as a share either way (0: uniform). Placed instances keep their layer's.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub scaleJitter: f32,
    /// The most each copy leans from the up it is aligned to, at a random bearing. Placed instances keep their layer's.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub tilt: f32,
    /// How deep each copy is set into the ground, as a share of its height scale times one plus the ground's gradient. Placed instances keep their layer's.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sink: f32,
    /// How much each copy's brightness varies, lighter or darker by up to this share, its mesh and its impostor alike (from a hash of its place), so a wood of one model does not read as one green. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub colorVariation: f32,
    /// How far each copy's colour turns warmer (towards yellow) or cooler (towards blue) at its brightness, up to this share, its mesh and its impostor alike. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub hueVariation: f32,
    /// How far copies lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub align: f32,
    /// Another seed places the copies elsewhere.
    #[og::default(1)]
    pub seed: u32,
    /// Whether the copies cast shadows (grass usually does not: three.js meshes cast only with castShadow set).
    #[og::default(true)]
    pub castShadows: bool,
    /// How much og.Wind sways the copies: 0 still (the default: stones, lamps, furniture), 1 as it blows (grass, leaves), between for stiffer stems. Each vertex above the mesh's origin moves by its height, so model the copy with its root at the origin.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// A glTF (og.load.gltf) of the same mesh cooked with an octahedral impostor (`model { impostor true }`): copies past impostorDistance draw as it. Mesh and impostor bounds must agree in model space, else the scatter is skipped (render.scatterIssue). None: the mesh at every distance.
    pub impostor: Asset,
    /// How far from the camera, along x and z, copies draw as their mesh before the impostor takes over (crossfaded over the last tenth); past it, out to `distance` (the far field), only cards draw. 0: where a card texel covers a pixel on a copy of maxScale.
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    #[og::tunable]
    pub impostorDistance: f32,
    /// The size of the patches noiseThreshold gathers copies into.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub noiseScale: f32,
    /// Gathers the copies into patches: a cell grows its copy only where a smooth noise of noiseScale patches (0 to 1, about half of it past 0.5) rises past this, the patches' edges thinning over a short band. 0: everywhere.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub noiseThreshold: f32,
    /// How far, along x and z, this scatter's copies keep from the copies of every og.TerrainScatter placed before it over the same og.Terrain: the larger of the two footprints (trees placed first keep flowers from their trunks). 0: none.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub footprint: f32,
    /// Scatters of a higher priority over the same og.Terrain are placed first, their footprints cleared in the ones after; equal priorities are placed in entity order.
    pub priority: u32,
    /// Grows no copy whose ground stands less than this above an og.Water surface over it (an endless sea everywhere), nor under it: reeds stop short of the shore. 0: anywhere.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub avoidWater: f32,
    /// Thins the copies where its red channel is below 1, over the terrain's extent (top row along -z, loaded linear), each copy kept while its own value is below the map's. Drawn only, where the renderer culls on the GPU (RenderCapabilities.compute). 0: none.
    pub densityMap: Texture,
    /// Place the copies on the GPU, a chunk per compute pass by the same rules, nothing per copy on the CPU; matching the CPU's but for the last bits. Without compute (RenderCapabilities.compute), or for a footprint chain too long or wide, the CPU places them. False places every chunk on the CPU.
    #[og::default(true)]
    pub gpuPlacement: bool,
    /// A glTF (og.load.gltf) scattered whole, in place of geometry and material: every part with its own material, as one copy, placed and swaying together (a grown tree's wood and its leaves). Cooked with an impostor, copies past impostorDistance draw as it. None: geometry and material.
    pub model: Asset,
    /// Draws this set's copies of `kind` where it put them, in the entity's frame, instead of placing copies over data (which may then be none; the placement fields do nothing). None: placed over data.
    pub instances: InstanceSet,
    /// The kind of `instances` drawn.
    #[og::max(65535)]
    pub kind: u32,
}
```

<sub>Module `terrain` line 121</sub>
