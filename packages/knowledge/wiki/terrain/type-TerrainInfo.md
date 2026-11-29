<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainInfo"></a>

### `TerrainInfo` (struct)

A loaded terrain.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | Its handle, for og.Terrain.data and this module's functions. |
| `geometry` | `Geometry` | `0` | — | — | — | The height field registered with physics under this handle: the mesh of an og.Collider of shape heightfield. |
| `size` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | Its extent along x and z, centred on its entity. |
| `columns` | `number` | `0` | — | — | — | Height samples along x. |
| `rows` | `number` | `0` | — | — | — | Height samples along z. |
| `minHeight` | `number` | `0` | — | `m` | — | The lowest point above its entity. |
| `maxHeight` | `number` | `0` | — | `m` | — | The highest. |
| `layers` | `number` | `0` | — | — | — | Its material layers (up to 16). |
| `collision` | `boolean` | `false` | — | — | — | Whether its terrain file asks for a collider (`collision`, default true). |
| `castShadows` | `boolean` | `false` | — | — | — | Its terrain file's `castShadows`. |
| `holes` | `boolean` | `false` | — | — | — | Whether it has holes (its terrain file's `holes` map, or og.terrain.edit's `hole` brush): cells cut out of the surface, neither drawn nor collided with. |
| `seaLevel` | `number \| null` | `null` | — | `m` | — | A generated terrain's sea level (`generate.sea`) above its entity: place an og.Water there, the terrain's size; null without a sea. |
| `rivers` | `number` | `0` | — | — | — | The rivers its water stage made: an og.Water whose `terrain` is the og.Terrain's entity draws them. |
| `lakes` | `number` | `0` | — | — | — | The lakes its water stage made, drawn by the same og.Water. |

```rust
/// A loaded terrain.
pub struct TerrainInfo {
    /// Its handle, for og.Terrain.data and this module's functions.
    pub data: TerrainData,
    /// The height field registered with physics under this handle: the mesh of an og.Collider of shape heightfield.
    pub geometry: Geometry,
    /// Its extent along x and z, centred on its entity.
    #[og::unit(m)]
    pub size: Vector2,
    /// Height samples along x.
    pub columns: u32,
    /// Height samples along z.
    pub rows: u32,
    /// The lowest point above its entity.
    #[og::unit(m)]
    pub minHeight: f32,
    /// The highest.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Its material layers (up to 16).
    pub layers: u32,
    /// Whether its terrain file asks for a collider (`collision`, default true).
    pub collision: bool,
    /// Its terrain file's `castShadows`.
    pub castShadows: bool,
    /// Whether it has holes (its terrain file's `holes` map, or og.terrain.edit's `hole` brush): cells cut out of the surface, neither drawn nor collided with.
    pub holes: bool,
    /// A generated terrain's sea level (`generate.sea`) above its entity: place an og.Water there, the terrain's size; null without a sea.
    #[og::unit(m)]
    pub seaLevel: Option<f32>,
    /// The rivers its water stage made: an og.Water whose `terrain` is the og.Terrain's entity draws them.
    pub rivers: u32,
    /// The lakes its water stage made, drawn by the same og.Water.
    pub lakes: u32,
}
```

<sub>Module `terrain` line 498</sub>
