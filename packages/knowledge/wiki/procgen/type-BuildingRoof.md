<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingRoof"></a>

### `BuildingRoof` (struct)

A building's roof over its top storey.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `BuildingRoofKind` | `"flat"` | — | — | — | Its kind. |
| `angle` | `number` | `35` | 0 … 89 | `deg` | — | Degrees from level. |
| `upper` | `number` | `0` | 0 … 89 | `deg` | — | Gambrel and mansard: degrees from level above the break. |
| `rise` | `number` | `0` | ≥ 0 | `m` | — | Gambrel and mansard: metres from the eaves up to the break. |
| `overhang` | `number` | `0` | ≥ 0 | `m` | — | How far the eaves stand out past the walls. Pitched: the top storey's walls rise as far as its openings and their lintels and canopies need for the soffit to clear them. |
| `thickness` | `number` | `0` | ≥ 0 | `m` | — | Pitched: the roof's build-up. Soffits (`eave`) hang this far under the slopes, closing them onto the walls; fascia and barge boards (`fascia`) this deep run along every free edge (0: soffits only); the top storey's ceiling hangs this far under the walls' top. |
| `parapet` | `number` | `0` | ≥ 0 | `m` | — | Flat: metres the walls go on up past the roof. |
| `coping` | `number` | `0` | ≥ 0 | `m` | — | Flat with a parapet: metres its coping (`coping`) stands out past both faces (0: the wall's own cap). |

```rust
/// A building's roof over its top storey.
pub struct BuildingRoof {
    /// Its kind.
    pub kind: BuildingRoofKind,
    /// Degrees from level.
    #[og::default(35)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub angle: f64,
    /// Gambrel and mansard: degrees from level above the break.
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub upper: f64,
    /// Gambrel and mansard: metres from the eaves up to the break.
    #[og::min(0)]
    #[og::unit(m)]
    pub rise: f64,
    /// How far the eaves stand out past the walls. Pitched: the top storey's walls rise as far as its openings and their lintels and canopies need for the soffit to clear them.
    #[og::min(0)]
    #[og::unit(m)]
    pub overhang: f64,
    /// Pitched: the roof's build-up. Soffits (`eave`) hang this far under the slopes, closing them onto the walls; fascia and barge boards (`fascia`) this deep run along every free edge (0: soffits only); the top storey's ceiling hangs this far under the walls' top.
    #[og::min(0)]
    #[og::unit(m)]
    pub thickness: f64,
    /// Flat: metres the walls go on up past the roof.
    #[og::min(0)]
    #[og::unit(m)]
    pub parapet: f64,
    /// Flat with a parapet: metres its coping (`coping`) stands out past both faces (0: the wall's own cap).
    #[og::min(0)]
    #[og::unit(m)]
    pub coping: f64,
}
```

<sub>Module `procgen` line 2867</sub>
