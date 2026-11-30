<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceLayer"></a>

### `PlaceLayer` (desc struct)

One species for og.procgen.place: what it places and by which rules. Every number is the game's; a zero leaves its rule off.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | ≤ 65535 | — | — | Its instances' kind, 0 to 65535: what the game draws, collides with or spawns for them. |
| `tags` | `number` | `0` | — | — | — | Bits every one of its instances carries. |
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("pines").seed`. |
| `density` | `readonly PlaceBand[]` | `[]` | — | — | — | Its density, the product of these bands (none: 1 everywhere): a candidate is kept with that probability, so 1 fills as tight as the radius allows. |
| `radius` | `number` | `1` | ≥ 0 | `m` | — | The least distance between two of its instances (two keep apart by the larger of theirs). |
| `maxRadius` | `number` | `0` | ≥ 0 | `m` | — | The least distance where radiusField is 1, radius where it is 0; 0: radius everywhere. At least radius. |
| `radiusField` | `number \| null` | `null` | — | — | — | The field (its index in PlaceDesc.fields, 0 to 1) that moves the least distance from radius to maxRadius. |
| `rounds` | `number` | `8` | 1 … 64 | — | — | Poisson rounds: each fills the gaps the last left. 8 fills about as tight as og.procgen.poissonDisk. |
| `priority` | `number` | `0` | — | — | — | Layers of a higher priority are placed first; equal priorities in list order. |
| `footprint` | `number` | `0` | ≥ 0 | `m` | — | How far its instances keep from those of every layer placed before it: the larger of the two footprints (trees placed first keep rocks from their trunks). |
| `clusterScale` | `number` | `8` | ≥ 0.1 | `m` | — | The size of the patches clusterThreshold gathers instances into. |
| `clusterThreshold` | `number` | `0` | 0 … 1 | `ratio` | — | Gathers its instances into patches, as og.TerrainScatter.noiseThreshold does: kept only where a smooth noise of clusterScale patches (0 to 1, about half of it past 0.5) rises past this, thinning over a short band at the edge. 0: everywhere. |
| `exclude` | `readonly PlaceExclusion[]` | `[]` | — | — | — | Where it places nothing. |
| `align` | `number` | `0` | 0 … 1 | `ratio` | — | How far its instances lean with the ground: 0 upright, 1 along its normal. |
| `minScale` | `number` | `1` | ≥ 0 | — | — | The smallest instance's uniform scale. |
| `maxScale` | `number` | `1` | ≥ 0 | — | — | The largest instance's uniform scale. |
| `scaleSkew` | `number` | `0` | -4 … 4 | — | — | How their scales lean between minScale and maxScale: 0 evenly; above 0 most stand small and a few large, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large. |
| `scaleField` | `number \| null` | `null` | — | — | — | The field (its index in PlaceDesc.fields, 0 to 1) grading their sizes from minScale (0) to maxScale (1): three quarters the field, a quarter each one's own draw. A minScale above maxScale grades the other way (scree's largest blocks at an apron's toe). None: the draw alone. |
| `scaleJitter` | `number` | `0` | 0 … 1 | `ratio` | — | How far each axis's scale strays from the uniform one, as a share either way (0: uniform): flatter, longer and squatter stones. |
| `tilt` | `number` | `0` | 0 … 90 | `deg` | — | The most each instance leans from the up it is aligned to, at a random bearing: a stone on its side, a tree's lean. |
| `sink` | `number` | `0` | 0 … 1 | `ratio` | — | How deep each instance is set into the ground, as a share of its height scale times one plus the ground's gradient: a stone bedded in a slope shows no gap under its downhill side. |

```rust
/// One species for og.procgen.place: what it places and by which rules. Every number is the game's; a zero leaves its rule off.
#[og::desc]
pub struct PlaceLayer {
    /// Its instances' kind, 0 to 65535: what the game draws, collides with or spawns for them.
    #[og::max(65535)]
    pub kind: u32,
    /// Bits every one of its instances carries.
    pub tags: u32,
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("pines").seed`.
    pub seed: u32,
    /// Its density, the product of these bands (none: 1 everywhere): a candidate is kept with that probability, so 1 fills as tight as the radius allows.
    pub density: List<PlaceBand>,
    /// The least distance between two of its instances (two keep apart by the larger of theirs).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The least distance where radiusField is 1, radius where it is 0; 0: radius everywhere. At least radius.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxRadius: f32,
    /// The field (its index in PlaceDesc.fields, 0 to 1) that moves the least distance from radius to maxRadius.
    pub radiusField: Option<u32>,
    /// Poisson rounds: each fills the gaps the last left. 8 fills about as tight as og.procgen.poissonDisk.
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(64)]
    pub rounds: u32,
    /// Layers of a higher priority are placed first; equal priorities in list order.
    pub priority: u32,
    /// How far its instances keep from those of every layer placed before it: the larger of the two footprints (trees placed first keep rocks from their trunks).
    #[og::min(0)]
    #[og::unit(m)]
    pub footprint: f32,
    /// The size of the patches clusterThreshold gathers instances into.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::unit(m)]
    pub clusterScale: f32,
    /// Gathers its instances into patches, as og.TerrainScatter.noiseThreshold does: kept only where a smooth noise of clusterScale patches (0 to 1, about half of it past 0.5) rises past this, thinning over a short band at the edge. 0: everywhere.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clusterThreshold: f32,
    /// Where it places nothing.
    pub exclude: List<PlaceExclusion>,
    /// How far its instances lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub align: f32,
    /// The smallest instance's uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub minScale: f32,
    /// The largest instance's uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub maxScale: f32,
    /// How their scales lean between minScale and maxScale: 0 evenly; above 0 most stand small and a few large, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large.
    #[og::min(-4)]
    #[og::max(4)]
    pub scaleSkew: f32,
    /// The field (its index in PlaceDesc.fields, 0 to 1) grading their sizes from minScale (0) to maxScale (1): three quarters the field, a quarter each one's own draw. A minScale above maxScale grades the other way (scree's largest blocks at an apron's toe). None: the draw alone.
    pub scaleField: Option<u32>,
    /// How far each axis's scale strays from the uniform one, as a share either way (0: uniform): flatter, longer and squatter stones.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub scaleJitter: f32,
    /// The most each instance leans from the up it is aligned to, at a random bearing: a stone on its side, a tree's lean.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub tilt: f32,
    /// How deep each instance is set into the ground, as a share of its height scale times one plus the ground's gradient: a stone bedded in a slope shows no gap under its downhill side.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sink: f32,
}
```

<sub>Module `procgen` line 273</sub>
