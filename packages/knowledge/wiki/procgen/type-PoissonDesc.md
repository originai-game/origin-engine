<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PoissonDesc"></a>

### `PoissonDesc` (desc struct)

Points no closer than `radius` to each other, filling an area evenly with no grid look (Bridson 2007): trees in a forest, loot in a field.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("trees").seed`. |
| `width` | `number` | `0` | ≥ 0 | `m` | — | The area's width, from x 0. |
| `height` | `number` | `0` | ≥ 0 | `m` | — | The area's height, from y 0. |
| `radius` | `number` | `1` | ≥ 0 | `m` | — | The least distance between two points. |
| `region` | `readonly Vector2[]` | `[]` | — | — | — | Optional polygon in rectangular-domain metres; at least three finite points. Points outside it are excluded. |
| `holes` | `readonly (readonly Vector2[])[]` | `[]` | — | — | — | Exclusion polygons in the same coordinates; each at least three points. |
| `points` | `readonly Vector2[]` | `[]` | — | — | — | Existing points retained first in this order. Must lie in the allowed region and satisfy pairwise separation; count includes them in maxPoints. Supply one in each disconnected region to seed every region. |
| `columns` | `number` | `0` | — | — | — | Density/radii grid columns; required when a grid is supplied. |
| `rows` | `number` | `0` | — | — | — | Density/radii grid rows; required when a grid is supplied. |
| `density` | `Float32Array` | — | — | — | — | Optional columns × rows probability field in 0..1, nearest-cell sampled across width × height. Zero excludes, one keeps all candidates; does not promise an exact population. |
| `radii` | `Float32Array` | — | — | — | — | Optional columns × rows minimum separations in metres, each finite and at least radius. Pairwise distance must meet the larger endpoint radius. Nearest-cell lookup, no implicit normalization. |
| `attempts` | `number` | `30` | 1 … 256 | — | — | Candidates tried around a point before it is done (more fills tighter). |
| `maxPoints` | `number` | `4096` | 0 … 1048576 | — | — | The most points made. |
| `wrap` | `boolean` | `false` | — | — | — | Wrap distances toroidally across opposite edges for seamless tileable scatter. |

```rust
/// Points no closer than `radius` to each other, filling an area evenly with no grid look (Bridson 2007): trees in a forest, loot in a field.
#[og::desc]
pub struct PoissonDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("trees").seed`.
    pub seed: u32,
    /// The area's width, from x 0.
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// The area's height, from y 0.
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// The least distance between two points.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Optional polygon in rectangular-domain metres; at least three finite points. Points outside it are excluded.
    pub region: List<Vector2>,
    /// Exclusion polygons in the same coordinates; each at least three points.
    pub holes: List<List<Vector2>>,
    /// Existing points retained first in this order. Must lie in the allowed region and satisfy pairwise separation; count includes them in maxPoints. Supply one in each disconnected region to seed every region.
    pub points: List<Vector2>,
    /// Density/radii grid columns; required when a grid is supplied.
    pub columns: u32,
    /// Density/radii grid rows; required when a grid is supplied.
    pub rows: u32,
    /// Optional columns × rows probability field in 0..1, nearest-cell sampled across width × height. Zero excludes, one keeps all candidates; does not promise an exact population.
    pub density: Float32Array,
    /// Optional columns × rows minimum separations in metres, each finite and at least radius. Pairwise distance must meet the larger endpoint radius. Nearest-cell lookup, no implicit normalization.
    pub radii: Float32Array,
    /// Candidates tried around a point before it is done (more fills tighter).
    #[og::default(30)]
    #[og::min(1)]
    #[og::max(256)]
    pub attempts: u32,
    /// The most points made.
    #[og::default(4096)]
    #[og::min(0)]
    #[og::max(1048576)]
    pub maxPoints: u32,
    /// Wrap distances toroidally across opposite edges for seamless tileable scatter.
    pub wrap: bool,
}
```

<sub>Module `procgen` line 166</sub>
