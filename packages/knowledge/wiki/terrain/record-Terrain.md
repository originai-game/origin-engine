<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="record-Terrain"></a>

### `og.Terrain` (component)

Draws a loaded terrain placed by the entity's world transform (centred on its position, turned and scaled with it), with its layers (as cooked, or as og.terrain.setLayer left them), casting shadows unless told not to.

A terrain loaded from a runtime bundle is freed once that bundle is released (og.load.release) and its last og.Terrain has despawned (with every other record naming it); the boot bundle's terrains stay loaded.

Token `og.Terrain`, registered under the schema name `og.Terrain`; its value type is `Terrain`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | The terrain (og.terrain.load's TerrainInfo.data). |
| `visible` | `boolean` | `true` | — | — | — | Draw it; false keeps it only as the ground its og.TerrainScatter copies stand on (nothing else sees it). |
| `castShadows` | `boolean` | `true` | — | — | — | Cast the directional and local lights' shadows (it always receives them). |
| `horizonShadows` | `boolean` | `true` | — | — | — | Shade it by its own horizon, baked by the cook: past the sun's shadow cascades a valley behind a ridge falls into its shade (to the horizon), and everywhere the sky a valley's walls hide lights it less. |
| `lodSpacing` | `number` | `0` | 0 … 64 | `m` | tunable | The finest clipmap level's spacing (0: the terrain file's, or the samples' spacing). |
| `lodRing` | `number` | `0` | 0 … 256 | — | — | Quads per side of every clipmap level at least (0: the terrain file's, else 64, or 256 for a terrain whose layers displace it; 16 to 256, rounded to a multiple of 4). Levels grow to 128 quads where a coarser level's height error would show (`lodError`). |
| `lodError` | `number` | `0` | 0 … 64 | — | tunable | Pixels of height error a coarser clipmap level may show before the finer one reaches further out (0: 1), as far as levels of 128 quads reach: past that the error may exceed it (a lodRing of 256 halves every level's spacing at a distance). Larger draws fewer vertices. |
| `displacementDistance` | `number` | `40` | 0 … 1000 | `m` | tunable | Metres from the camera within which layers with a `displacement` raise and lower the drawn ground, fading out over the last 40%. Near the camera the clipmap's levels then grow finer and denser to carry the relief (`lodSpacing` and `lodRing` above 0 decide instead). 0: no displacement. |

```rust
/// Draws a loaded terrain placed by the entity's world transform (centred on its position, turned and scaled with it), with its layers (as cooked, or as og.terrain.setLayer left them), casting shadows unless told not to.
/// A terrain loaded from a runtime bundle is freed once that bundle is released (og.load.release) and its last og.Terrain has despawned (with every other record naming it); the boot bundle's terrains stay loaded.
#[og::component]
pub struct Terrain {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// Draw it; false keeps it only as the ground its og.TerrainScatter copies stand on (nothing else sees it).
    #[og::default(true)]
    pub visible: bool,
    /// Cast the directional and local lights' shadows (it always receives them).
    #[og::default(true)]
    pub castShadows: bool,
    /// Shade it by its own horizon, baked by the cook: past the sun's shadow cascades a valley behind a ridge falls into its shade (to the horizon), and everywhere the sky a valley's walls hide lights it less.
    #[og::default(true)]
    pub horizonShadows: bool,
    /// The finest clipmap level's spacing (0: the terrain file's, or the samples' spacing).
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub lodSpacing: f32,
    /// Quads per side of every clipmap level at least (0: the terrain file's, else 64, or 256 for a terrain whose layers displace it; 16 to 256, rounded to a multiple of 4). Levels grow to 128 quads where a coarser level's height error would show (`lodError`).
    #[og::min(0)]
    #[og::max(256)]
    pub lodRing: u32,
    /// Pixels of height error a coarser clipmap level may show before the finer one reaches further out (0: 1), as far as levels of 128 quads reach: past that the error may exceed it (a lodRing of 256 halves every level's spacing at a distance). Larger draws fewer vertices.
    #[og::min(0)]
    #[og::max(64)]
    #[og::tunable]
    pub lodError: f32,
    /// Metres from the camera within which layers with a `displacement` raise and lower the drawn ground, fading out over the last 40%. Near the camera the clipmap's levels then grow finer and denser to carry the relief (`lodSpacing` and `lodRing` above 0 decide instead). 0: no displacement.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub displacementDistance: f32,
}
```

<sub>Module `terrain` line 60</sub>
