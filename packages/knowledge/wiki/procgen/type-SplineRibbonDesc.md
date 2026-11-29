<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineRibbonDesc"></a>

### `SplineRibbonDesc` (desc struct)

A cross-section swept along a spline.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `profile` | `readonly Vector2[]` | `[]` | — | `m` | — | The section's points, left to right seen along the line: x metres to the right, y metres up. A point given twice makes a hard edge (a kerb's face). |
| `u` | `readonly number[]` | `[]` | — | — | — | Each point's u; empty is metres across from the first over uScale. |
| `uScale` | `number` | `1` | ≥ 0.001 | `m` | — | Metres across per unit of u when u is empty. |
| `vScale` | `number` | `1` | ≥ 0.001 | `m` | — | Metres along the line per unit of v. |
| `from` | `number` | `0` | ≥ 0 | `m` | — | Distance along the line it starts at. |
| `to` | `number` | `0` | ≥ 0 | `m` | — | Distance along the line it ends at; 0 its end. |
| `drape` | `boolean` | `true` | — | — | — | Lay each point on the ground plus its y and lift (a road on conformed ground); otherwise at the line's height plus its y. |
| `lift` | `number` | `0.03` | — | `m` | — | Metres a draped point stands above the ground (against z-fighting). |
| `follow` | `readonly Vector2[]` | `[]` | — | `m` | — | Distance ranges [from, to] that keep the line's heights though draped (a bridge's deck over the river). |
| `widths` | `readonly Vector2[]` | `[]` | — | — | — | The profile's scale across as [distance, scale] keys in order of distance, linear between them and held past the ends; empty is 1 (a river widening down its course). |
| `v` | `readonly Vector2[]` | `[]` | — | — | — | Each station's v as [distance, v] keys in order of distance, linear between them; empty is distance over vScale (a flow map's rows where the course needs them). |

```rust
/// A cross-section swept along a spline.
#[og::desc]
pub struct SplineRibbonDesc {
    /// The section's points, left to right seen along the line: x metres to the right, y metres up. A point given twice makes a hard edge (a kerb's face).
    #[og::unit(m)]
    pub profile: List<Vector2>,
    /// Each point's u; empty is metres across from the first over uScale.
    pub u: List<f32>,
    /// Metres across per unit of u when u is empty.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub uScale: f32,
    /// Metres along the line per unit of v.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub vScale: f32,
    /// Distance along the line it starts at.
    #[og::min(0)]
    #[og::unit(m)]
    pub from: f32,
    /// Distance along the line it ends at; 0 its end.
    #[og::min(0)]
    #[og::unit(m)]
    pub to: f32,
    /// Lay each point on the ground plus its y and lift (a road on conformed ground); otherwise at the line's height plus its y.
    #[og::default(true)]
    pub drape: bool,
    /// Metres a draped point stands above the ground (against z-fighting).
    #[og::default(0.03)]
    #[og::unit(m)]
    pub lift: f32,
    /// Distance ranges [from, to] that keep the line's heights though draped (a bridge's deck over the river).
    #[og::unit(m)]
    pub follow: List<Vector2>,
    /// The profile's scale across as [distance, scale] keys in order of distance, linear between them and held past the ends; empty is 1 (a river widening down its course).
    pub widths: List<Vector2>,
    /// Each station's v as [distance, v] keys in order of distance, linear between them; empty is distance over vScale (a flow map's rows where the course needs them).
    pub v: List<Vector2>,
}
```

<sub>Module `procgen` line 1928</sub>
