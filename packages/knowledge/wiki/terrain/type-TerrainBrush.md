<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainBrush"></a>

### `TerrainBrush` (desc struct)

One runtime edit of a terrain (og.terrain.edit).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mode` | `TerrainBrushMode` | `"raise"` | — | — | — | What it does. |
| `origin` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the terrain stands: its og.Terrain entity's world position. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | How it is turned: its og.Terrain entity's world rotation. |
| `scale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | How it is scaled: its og.Terrain entity's world scale. |
| `center` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The brush's centre in world space; its y is flatten's target height. |
| `radius` | `number` | `8` | ≥ 0.01 | `m` | — | The brush's radius in world metres (across the terrain's surface). |
| `strength` | `number` | `1` | ≥ 0 | — | — | World metres at the centre (raise, lower), or how far to go, 0 to 1 (flatten, smooth, paint; hole and fill cut where it times the falloff is at least half). |
| `falloff` | `number` | `0.5` | 0 … 1 | `ratio` | — | The outer part of the radius over which it fades to nothing (0: a hard edge, 1: fading from the centre). |
| `layer` | `number` | `0` | ≤ 15 | — | — | paint: the layer painted, 0 to 15. |

```rust
/// One runtime edit of a terrain (og.terrain.edit).
#[og::desc]
pub struct TerrainBrush {
    /// What it does.
    pub mode: TerrainBrushMode,
    /// Where the terrain stands: its og.Terrain entity's world position.
    #[og::unit(m)]
    pub origin: Vector3,
    /// How it is turned: its og.Terrain entity's world rotation.
    pub quaternion: Quaternion,
    /// How it is scaled: its og.Terrain entity's world scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// The brush's centre in world space; its y is flatten's target height.
    #[og::unit(m)]
    pub center: Vector3,
    /// The brush's radius in world metres (across the terrain's surface).
    #[og::default(8)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub radius: f32,
    /// World metres at the centre (raise, lower), or how far to go, 0 to 1 (flatten, smooth, paint; hole and fill cut where it times the falloff is at least half).
    #[og::default(1)]
    #[og::min(0)]
    pub strength: f32,
    /// The outer part of the radius over which it fades to nothing (0: a hard edge, 1: fading from the centre).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub falloff: f32,
    /// paint: the layer painted, 0 to 15.
    #[og::max(15)]
    pub layer: u32,
}
```

<sub>Module `terrain` line 601</sub>
