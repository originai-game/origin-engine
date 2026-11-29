<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFoundation"></a>

### `BuildingFoundation` (struct)

The ground under a building and what it stands on.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `level` | `BuildingLevel` | `"lowest"` | — | — | — | Which height of the ground the floor stands at. |
| `height` | `number` | `0` | — | `m` | — | The height for `fixed`, and the height without a ground. |
| `plinth` | `number` | `0` | ≥ 0 | `m` | — | Metres the ground floor stands above its level. |
| `depth` | `number` | `0` | ≥ 0 | `m` | — | Metres the foundation reaches below the lowest ground under the footprint. |

```rust
/// The ground under a building and what it stands on.
pub struct BuildingFoundation {
    /// Which height of the ground the floor stands at.
    pub level: BuildingLevel,
    /// The height for `fixed`, and the height without a ground.
    #[og::unit(m)]
    pub height: f64,
    /// Metres the ground floor stands above its level.
    #[og::min(0)]
    #[og::unit(m)]
    pub plinth: f64,
    /// Metres the foundation reaches below the lowest ground under the footprint.
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f64,
}
```

<sub>Module `procgen` line 1933</sub>
