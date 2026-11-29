<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainSampleDesc"></a>

### `TerrainSampleDesc` (desc struct)

Where og.terrain.sample looks.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | The terrain. |
| `origin` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it stands: its og.Terrain entity's world position. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | How it is turned: its og.Terrain entity's world rotation (the zero value: along world x and z). |
| `scale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | How it is scaled: its og.Terrain entity's world scale. |
| `x` | `number` | `0` | — | `m` | — | The world x. |
| `z` | `number` | `0` | — | `m` | — | The world z. |

```rust
/// Where og.terrain.sample looks.
#[og::desc]
pub struct TerrainSampleDesc {
    /// The terrain.
    pub data: TerrainData,
    /// Where it stands: its og.Terrain entity's world position.
    #[og::unit(m)]
    pub origin: Vector3,
    /// How it is turned: its og.Terrain entity's world rotation (the zero value: along world x and z).
    pub quaternion: Quaternion,
    /// How it is scaled: its og.Terrain entity's world scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// The world x.
    #[og::unit(m)]
    pub x: f32,
    /// The world z.
    #[og::unit(m)]
    pub z: f32,
}
```

<sub>Module `terrain` line 507</sub>
