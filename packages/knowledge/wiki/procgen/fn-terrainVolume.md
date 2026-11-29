<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-terrainVolume"></a>

### `og.procgen.terrainVolume`

Caves, arches and overhangs on a heightfield: the volumes become signed distances in a voxel band around the ground they reach, and their surface is extracted by marching tetrahedra. The mesh meets the heightfield on its own edges where the hole mask ends, and two terrains that share an edge make the same vertices on it. Draw the mesh as an og.TerrainStamp (blend 1 or more) over a terrain with the holes, and make it solid with an og.Collider of shape trimesh; a cooked file.navmesh walks it as a model next to the terrain. Deterministic, bit for bit alike on every host.

Also known as: caves, cave generation, tunnels, overhangs, arches, voxel terrain, SDF terrain, marching cubes, dual contouring, carve terrain, 3D terrain

```ts
og.procgen.terrainVolume(desc?: TerrainVolumeDesc): Result<TerrainVolumeResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `TerrainVolumeDesc` | yes | The heights and the volumes. |

**Returns** `Result<TerrainVolumeResult>`: Refused for heights that do not match columns × rows, a volume without the points or radii its kind needs, non-finite values, or a voxel band over 33 million voxels.

Binding symbol `og_procgen_terrain_volume` · publish builds: kept

```rust
/// Caves, arches and overhangs on a heightfield: the volumes become signed distances in a voxel band around the ground they reach, and their surface is extracted by marching tetrahedra. The mesh meets the heightfield on its own edges where the hole mask ends, and two terrains that share an edge make the same vertices on it. Draw the mesh as an og.TerrainStamp (blend 1 or more) over a terrain with the holes, and make it solid with an og.Collider of shape trimesh; a cooked file.navmesh walks it as a model next to the terrain. Deterministic, bit for bit alike on every host.
#[og::aliases(
    "caves, cave generation, tunnels, overhangs, arches, voxel terrain, SDF terrain, marching cubes, dual contouring, carve terrain, 3D terrain"
)]
#[og::returns(
    "Refused for heights that do not match columns × rows, a volume without the points or radii its kind needs, non-finite values, or a voxel band over 33 million voxels."
)]
pub fn terrainVolume(
    /// The heights and the volumes.
    desc: TerrainVolumeDesc,
) -> Result<TerrainVolumeResult> {
}
```

<sub>Module `procgen` line 2174</sub>
