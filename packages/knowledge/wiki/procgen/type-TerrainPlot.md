<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainPlot"></a>

### `TerrainPlot` (struct)

A plot a plots stage laid: the ground a building, a yard or placement fills. Terrain-local metres.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `footprint` | `readonly Vector2[]` | `[]` | — | `m` | — | Four corners, x and z (a Vector2's y is z), counter-clockwise seen from above; footprint[0] → footprint[1] is the frontage on the road. |
| `height` | `number` | `0` | — | `m` | — | The ground's mean height inside it (its pad's height when levelled). |
| `minHeight` | `number` | `0` | — | `m` | — | The ground's lowest height inside it. |
| `maxHeight` | `number` | `0` | — | `m` | — | The ground's highest height inside it. |
| `slope` | `number` | `0` | — | `deg` | — | The ground's slope inside it (a least-squares plane). |
| `site` | `number` | `0` | — | — | — | The site it belongs to: an index into HeightmapResult.sites. |
| `road` | `number` | `0` | — | — | — | The road it fronts: an index into HeightmapResult.roads. |

```rust
/// A plot a plots stage laid: the ground a building, a yard or placement fills. Terrain-local metres.
pub struct TerrainPlot {
    /// Four corners, x and z (a Vector2's y is z), counter-clockwise seen from above; footprint[0] → footprint[1] is the frontage on the road.
    #[og::unit(m)]
    pub footprint: List<Vector2>,
    /// The ground's mean height inside it (its pad's height when levelled).
    #[og::unit(m)]
    pub height: f32,
    /// The ground's lowest height inside it.
    #[og::unit(m)]
    pub minHeight: f32,
    /// The ground's highest height inside it.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// The ground's slope inside it (a least-squares plane).
    #[og::unit(deg)]
    pub slope: f32,
    /// The site it belongs to: an index into HeightmapResult.sites.
    pub site: u32,
    /// The road it fronts: an index into HeightmapResult.roads.
    pub road: u32,
}
```

<sub>Module `procgen` line 2003</sub>
