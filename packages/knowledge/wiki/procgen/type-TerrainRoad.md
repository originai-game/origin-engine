<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainRoad"></a>

### `TerrainRoad` (struct)

A road a roads stage laid, in terrain-local metres. A linear og.path through its stations is the road as conformed: hand it to og.procgen.splineRibbon for its surface and splineAlong for its posts and lamps.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `stations` | `readonly Vector3[]` | `[]` | — | `m` | — | Its stations: x, the road's height, z. |
| `distances` | `readonly number[]` | `[]` | — | `m` | — | Each station's distance along it. |
| `bridges` | `readonly Vector2[]` | `[]` | — | `m` | — | Distance ranges [from, to] it bridges (spans for its spline and ribbon). |
| `fords` | `readonly Vector2[]` | `[]` | — | `m` | — | Distance ranges [from, to] it fords. |

```rust
/// A road a roads stage laid, in terrain-local metres. A linear og.path through its stations is the road as conformed: hand it to og.procgen.splineRibbon for its surface and splineAlong for its posts and lamps.
pub struct TerrainRoad {
    /// Its stations: x, the road's height, z.
    #[og::unit(m)]
    pub stations: List<Vector3>,
    /// Each station's distance along it.
    #[og::unit(m)]
    pub distances: List<f32>,
    /// Distance ranges [from, to] it bridges (spans for its spline and ribbon).
    #[og::unit(m)]
    pub bridges: List<Vector2>,
    /// Distance ranges [from, to] it fords.
    #[og::unit(m)]
    pub fords: List<Vector2>,
}
```

<sub>Module `procgen` line 2063</sub>
