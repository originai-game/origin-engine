<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineProfile"></a>

### `SplineProfile` (struct)

A spline's height profile: where its heights come from, then smoothed and held to a greatest grade.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `height` | `SplineHeight` | `"spline"` | — | — | — | Where the heights come from. |
| `smooth` | `number` | `0` | ≥ 0 | `m` | — | Metres the heights are averaged over along the line (about a Gaussian this wide); 0 keeps them. |
| `grade` | `number` | `0` | ≥ 0 | `ratio` | — | The greatest rise per metre along the line (0.08 is an 8 % road); 0 sets none. |
| `lift` | `number` | `0` | — | `m` | — | Metres added to every height. |

```rust
/// A spline's height profile: where its heights come from, then smoothed and held to a greatest grade.
pub struct SplineProfile {
    /// Where the heights come from.
    pub height: SplineHeight,
    /// Metres the heights are averaged over along the line (about a Gaussian this wide); 0 keeps them.
    #[og::min(0)]
    #[og::unit(m)]
    pub smooth: f32,
    /// The greatest rise per metre along the line (0.08 is an 8 % road); 0 sets none.
    #[og::min(0)]
    #[og::unit(ratio)]
    pub grade: f32,
    /// Metres added to every height.
    #[og::unit(m)]
    pub lift: f32,
}
```

<sub>Module `procgen` line 2237</sub>
