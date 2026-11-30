<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainStampDesc"></a>

### `TerrainStampDesc` (desc struct)

One stamp of a mesh into a terrain (og.terrain.stamp).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | The terrain. |
| `origin` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the terrain stands: its og.Terrain entity's world position. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | How it is turned: its og.Terrain entity's world rotation. |
| `scale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | How it is scaled: its og.Terrain entity's world scale. |
| `geometry` | `Geometry` | `0` | — | — | — | The mesh (its og.TerrainStamp's geometry). |
| `meshPosition` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the mesh stands: its og.TerrainStamp entity's world position. |
| `meshQuaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | How the mesh is turned: its entity's world rotation. |
| `meshScale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | How the mesh is scaled: its entity's world scale. |
| `mode` | `TerrainStampMode` | `"carve"` | — | — | — | What it does to the ground. |
| `depth` | `number` | `0.25` | ≥ 0 | `m` | — | carve: how far below the mesh's underside the ground goes, so it stays hidden under the mesh. |

```rust
/// One stamp of a mesh into a terrain (og.terrain.stamp).
#[og::desc]
pub struct TerrainStampDesc {
    /// The terrain.
    pub data: TerrainData,
    /// Where the terrain stands: its og.Terrain entity's world position.
    #[og::unit(m)]
    pub origin: Vector3,
    /// How it is turned: its og.Terrain entity's world rotation.
    pub quaternion: Quaternion,
    /// How it is scaled: its og.Terrain entity's world scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// The mesh (its og.TerrainStamp's geometry).
    pub geometry: Geometry,
    /// Where the mesh stands: its og.TerrainStamp entity's world position.
    #[og::unit(m)]
    pub meshPosition: Vector3,
    /// How the mesh is turned: its entity's world rotation.
    pub meshQuaternion: Quaternion,
    /// How the mesh is scaled: its entity's world scale.
    #[og::default(1, 1, 1)]
    pub meshScale: Vector3,
    /// What it does to the ground.
    pub mode: TerrainStampMode,
    /// carve: how far below the mesh's underside the ground goes, so it stays hidden under the mesh.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f32,
}
```

<sub>Module `terrain` line 651</sub>
