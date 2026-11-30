<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoadCostDesc"></a>

### `RoadCostDesc` (desc struct)

What a road costs to route: a move steeper than `grade` is never taken, so a climb goes across the slope and up a narrow valley as switchbacks; fordable water costs more per metre; water too deep to ford is crossed only by a bridge.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `step` | `number` | `2` | 1 … 64 | — | — | Lattice samples between two router nodes. |
| `reach` | `number` | `4` | 1 … 8 | — | — | The farthest move in router nodes: 1 is the eight neighbours, 4 takes a slope at 14° to its contours. |
| `grade` | `number` | `0.08` | 0.001 … 10 | `ratio` | — | The greatest rise per metre of a routed road (0.08 is 8 %); a road given in `paths` follows the ground's. |
| `climbCost` | `number` | `4` | ≥ 0 | — | — | Extra cost per metre at the full grade, quadratic in the grade: higher keeps the road flatter than its limit. |
| `turnCost` | `number` | `6` | ≥ 0 | `m` | — | Metres of cost per 90° of turn. |
| `hairpinCost` | `number` | `30` | ≥ 0 | `m` | — | Metres of cost for a turn past 90° (a hairpin). |
| `reuse` | `number` | `0.3` | 0.01 … 1 | `ratio` | — | Cost factor along a road already laid, its bridges included, so later roads join earlier ones as trunks and cross water on a bridge already there. |
| `fordCost` | `number` | `3` | ≥ 1 | — | — | Cost factor per metre of ford. |
| `bridge` | `number` | `40` | ≥ 0 | `m` | — | The longest bridge; 0 builds none. |
| `bridgeCost` | `number` | `8` | ≥ 1 | — | — | Cost factor per metre of bridge. |

```rust
/// What a road costs to route: a move steeper than `grade` is never taken, so a climb goes across the slope and up a narrow valley as switchbacks; fordable water costs more per metre; water too deep to ford is crossed only by a bridge.
#[og::desc]
pub struct RoadCostDesc {
    /// Lattice samples between two router nodes.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(64)]
    pub step: u32,
    /// The farthest move in router nodes: 1 is the eight neighbours, 4 takes a slope at 14° to its contours.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(8)]
    pub reach: u32,
    /// The greatest rise per metre of a routed road (0.08 is 8 %); a road given in `paths` follows the ground's.
    #[og::default(0.08)]
    #[og::min(0.001)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub grade: f32,
    /// Extra cost per metre at the full grade, quadratic in the grade: higher keeps the road flatter than its limit.
    #[og::default(4)]
    #[og::min(0)]
    pub climbCost: f32,
    /// Metres of cost per 90° of turn.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub turnCost: f32,
    /// Metres of cost for a turn past 90° (a hairpin).
    #[og::default(30)]
    #[og::min(0)]
    #[og::unit(m)]
    pub hairpinCost: f32,
    /// Cost factor along a road already laid, its bridges included, so later roads join earlier ones as trunks and cross water on a bridge already there.
    #[og::default(0.3)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub reuse: f32,
    /// Cost factor per metre of ford.
    #[og::default(3)]
    #[og::min(1)]
    pub fordCost: f32,
    /// The longest bridge; 0 builds none.
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(m)]
    pub bridge: f32,
    /// Cost factor per metre of bridge.
    #[og::default(8)]
    #[og::min(1)]
    pub bridgeCost: f32,
}
```

<sub>Module `procgen` line 1327</sub>
