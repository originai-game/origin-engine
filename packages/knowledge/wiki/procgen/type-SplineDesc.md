<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineDesc"></a>

### `SplineDesc` (desc struct)

A spline over the ground: the curve (an og.path's CurveDesc, in world metres of the ground's lattice), its stations and its height profile. One line serves conform, along and ribbon, so a road's cut, its posts and its surface agree.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `curve` | `CurveDesc` | `{}` | — | — | — | The curve. |
| `step` | `number` | `1` | ≥ 0.001 | `m` | — | The most metres between two stations; they close up where the curve turns. |
| `profile` | `SplineProfile` | `{ height: "spline", smooth: 0, grade: 0, lift: 0 }` | — | — | — | Its heights. |
| `spans` | `readonly Vector2[]` | `[]` | — | `m` | — | Distance ranges along the line [from, to] that a ground profile runs straight across (a bridge's deck between its abutments) and that conform leaves alone. |
| `ground` | `SplineGround \| null` | `null` | — | — | — | The ground; absent, the line keeps the curve's heights, conform has nothing to change and along and ribbon stand at the line. |

```rust
/// A spline over the ground: the curve (an og.path's CurveDesc, in world metres of the ground's lattice), its stations and its height profile. One line serves conform, along and ribbon, so a road's cut, its posts and its surface agree.
#[og::desc]
pub struct SplineDesc {
    /// The curve.
    pub curve: CurveDesc,
    /// The most metres between two stations; they close up where the curve turns.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub step: f32,
    /// Its heights.
    pub profile: SplineProfile,
    /// Distance ranges along the line [from, to] that a ground profile runs straight across (a bridge's deck between its abutments) and that conform leaves alone.
    #[og::unit(m)]
    pub spans: List<Vector2>,
    /// The ground; absent, the line keeps the curve's heights, conform has nothing to change and along and ribbon stand at the line.
    pub ground: Option<SplineGround>,
}
```

<sub>Module `procgen` line 2283</sub>
