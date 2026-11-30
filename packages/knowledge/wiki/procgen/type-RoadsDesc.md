<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoadsDesc"></a>

### `RoadsDesc` (desc struct)

A road network routed over the heights as they stand and conformed into them: the places in `points` joined by a spanning tree of roads (plus `loops`), and the roads in `paths` laid where they are given. Rivers come from the drainage of the ground the roads are laid on, the sea from the terrain's sea level.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector2[]` | `[]` | — | `m` | — | Places to join, terrain-local x and z metres (a Vector2's y is z). |
| `sites` | `SitesDesc \| null` | `null` | — | — | — | Sites chosen from the terrain and joined with the points; absent chooses none. |
| `paths` | `readonly (readonly Vector2[])[]` | `[]` | — | `m` | — | Roads given as the points their spline passes through, terrain-local x and z. They follow the ground's grade, smoothed; `cost.grade` holds only the routed roads. |
| `cost` | `RoadCostDesc` | `{}` | — | — | — | What routing costs. |
| `loops` | `number` | `0` | 0 … 8 | `ratio` | — | Further pairs joined beyond the spanning tree, as a share of its edges (0: a tree). |
| `simplify` | `number` | `1.5` | ≥ 0 | `m` | — | Metres a routed road's points may stray before its spline drops them. |
| `ford` | `number` | `0` | ≥ 0 | — | — | Samples of gathered flow at which a river is water a road fords; 0: rivers are not water. |
| `deep` | `number` | `0` | ≥ 0 | — | — | Samples of gathered flow past which a river must be bridged; 0: never. |
| `section` | `SplineSection` | `{}` | — | — | — | The road's cross-section conformed into the ground. |
| `smooth` | `number` | `40` | ≥ 0 | `m` | — | Metres the road's height is smoothed over along it. |
| `parts` | `readonly RoadPart[]` | `[]` | — | — | — | The bands it paints into the paint overlay, outward from its line (a carriageway, then its verge), over earlier stages' paint; none paints nothing. At most 8, the last within the shoulder. Cut and fill banks keep the ground's materials. |

```rust
/// A road network routed over the heights as they stand and conformed into them: the places in `points` joined by a spanning tree of roads (plus `loops`), and the roads in `paths` laid where they are given. Rivers come from the drainage of the ground the roads are laid on, the sea from the terrain's sea level.
#[og::desc]
pub struct RoadsDesc {
    /// Places to join, terrain-local x and z metres (a Vector2's y is z).
    #[og::unit(m)]
    pub points: List<Vector2>,
    /// Sites chosen from the terrain and joined with the points; absent chooses none.
    pub sites: Option<SitesDesc>,
    /// Roads given as the points their spline passes through, terrain-local x and z. They follow the ground's grade, smoothed; `cost.grade` holds only the routed roads.
    #[og::unit(m)]
    pub paths: List<List<Vector2>>,
    /// What routing costs.
    pub cost: RoadCostDesc,
    /// Further pairs joined beyond the spanning tree, as a share of its edges (0: a tree).
    #[og::min(0)]
    #[og::max(8)]
    #[og::unit(ratio)]
    pub loops: f32,
    /// Metres a routed road's points may stray before its spline drops them.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub simplify: f32,
    /// Samples of gathered flow at which a river is water a road fords; 0: rivers are not water.
    #[og::min(0)]
    pub ford: f32,
    /// Samples of gathered flow past which a river must be bridged; 0: never.
    #[og::min(0)]
    pub deep: f32,
    /// The road's cross-section conformed into the ground.
    pub section: SplineSection,
    /// Metres the road's height is smoothed over along it.
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(m)]
    pub smooth: f32,
    /// The bands it paints into the paint overlay, outward from its line (a carriageway, then its verge), over earlier stages' paint; none paints nothing. At most 8, the last within the shoulder. Cut and fill banks keep the ground's materials.
    pub parts: List<RoadPart>,
}
```

<sub>Module `procgen` line 1481</sub>
