<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainVolume"></a>

### `TerrainVolume` (desc struct)

One volume carved into a terrain or added onto it, in terrain-local metres (the terrain centred on its entity, as og.terrain.create's heights).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `TerrainVolumeKind` | `"tunnel"` | — | — | — | What it does. |
| `points` | `readonly Vector3[]` | `[]` | — | `m` | — | A tunnel's centre line (at least one point), or an arch's two feet. |
| `radius` | `readonly number[]` | `[]` | — | `m` | — | A tunnel's radius at each point, or an arch's thickness: at least one, each above 0. |
| `spline` | `boolean` | `false` | — | — | — | A tunnel passes through its points on a uniform Catmull-Rom spline instead of straight segments. |
| `height` | `number` | `0` | ≥ 0 | `m` | — | An arch's rise above its feet. |
| `noise` | `FbmDesc` | `{}` | — | — | — | A cave's noise: its seed, kind, octaves, frequency in cycles per metre, lacunarity and gain (always 3D, never warped). |
| `threshold` | `number` | `0` | -1 … 1 | — | — | A cave's rock is carved where the noise is above this. |
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | A cave's box: its lowest corner. |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | A cave's box: its highest corner. |
| `blend` | `number` | `0` | 0 … 100 | `m` | — | Metres over which it rounds into the ground (a smooth minimum; 0: a sharp edge). |

```rust
/// One volume carved into a terrain or added onto it, in terrain-local metres (the terrain centred on its entity, as og.terrain.create's heights).
#[og::desc]
pub struct TerrainVolume {
    /// What it does.
    pub kind: TerrainVolumeKind,
    /// A tunnel's centre line (at least one point), or an arch's two feet.
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// A tunnel's radius at each point, or an arch's thickness: at least one, each above 0.
    #[og::unit(m)]
    pub radius: List<f32>,
    /// A tunnel passes through its points on a uniform Catmull-Rom spline instead of straight segments.
    pub spline: bool,
    /// An arch's rise above its feet.
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// A cave's noise: its seed, kind, octaves, frequency in cycles per metre, lacunarity and gain (always 3D, never warped).
    pub noise: FbmDesc,
    /// A cave's rock is carved where the noise is above this.
    #[og::min(-1)]
    #[og::max(1)]
    pub threshold: f32,
    /// A cave's box: its lowest corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// A cave's box: its highest corner.
    #[og::unit(m)]
    pub max: Vector3,
    /// Metres over which it rounds into the ground (a smooth minimum; 0: a sharp edge).
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    pub blend: f32,
}
```

<sub>Module `procgen` line 2094</sub>
