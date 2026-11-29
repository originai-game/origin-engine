<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="record-TerrainStamp"></a>

### `og.TerrainStamp` (component)

Draws a mesh as part of a loaded terrain (a cliff, arch or overhang), placed by the entity's world transform. Within `blend` metres of the ground's surface it takes the ground's look and normal, so it meets it without a seam; past that its faces take the layers by their own slope and altitude rules (biplanar where steep), never a surfaceOnly layer under the ground, and they see only the sky the ground around them leaves (a cave is dark inside but by its openings). Drawn with the og.Terrain of the same data; carve the ground under it (og.terrain.stamp) and collide it with an og.Collider.

Token `og.TerrainStamp`, registered under the schema name `og.TerrainStamp`; its value type is `TerrainStamp`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | The terrain (og.terrain.load's TerrainInfo.data). |
| `geometry` | `Geometry` | `0` | — | — | — | The mesh. |
| `blend` | `number` | `1` | 0 … 64 | `m` | tunable | Metres from the ground's surface over which the mesh fades into the ground's look: wholly the ground within a third of it, then fading to the mesh's own (0: a hard edge). |
| `visible` | `boolean` | `true` | — | — | — | Draw it. |
| `castShadows` | `boolean` | `true` | — | — | — | Cast shadows (with its terrain's own castShadows). |

```rust
/// Draws a mesh as part of a loaded terrain (a cliff, arch or overhang), placed by the entity's world transform. Within `blend` metres of the ground's surface it takes the ground's look and normal, so it meets it without a seam; past that its faces take the layers by their own slope and altitude rules (biplanar where steep), never a surfaceOnly layer under the ground, and they see only the sky the ground around them leaves (a cave is dark inside but by its openings). Drawn with the og.Terrain of the same data; carve the ground under it (og.terrain.stamp) and collide it with an og.Collider.
#[og::component]
pub struct TerrainStamp {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The mesh.
    pub geometry: Geometry,
    /// Metres from the ground's surface over which the mesh fades into the ground's look: wholly the ground within a third of it, then fading to the mesh's own (0: a hard edge).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub blend: f32,
    /// Draw it.
    #[og::default(true)]
    pub visible: bool,
    /// Cast shadows (with its terrain's own castShadows).
    #[og::default(true)]
    pub castShadows: bool,
}
```

<sub>Module `terrain` line 99</sub>
