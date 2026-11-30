<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingCourse"></a>

### `BuildingCourse` (struct)

A band round a storey's outer walls, cut where an opening crosses it: a plinth, a string course, a cornice.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `label` | `string` | `""` | — | — | — | Its part's label. |
| `from` | `number` | `0` | — | — | — | The first storey, from 0. |
| `to` | `number` | `4294967295` | — | — | — | The last storey. |
| `bottom` | `number` | `0` | — | `m` | — | Its bottom above the storey's floor (below 0: down the plinth). |
| `height` | `number` | `0.2` | ≥ 0.001 | `m` | — | Its height. |
| `projection` | `number` | `0` | ≥ 0 | `m` | — | Metres it stands out of the walls. |

```rust
/// A band round a storey's outer walls, cut where an opening crosses it: a plinth, a string course, a cornice.
pub struct BuildingCourse {
    /// Its part's label.
    pub label: String,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Its bottom above the storey's floor (below 0: down the plinth).
    #[og::unit(m)]
    pub bottom: f64,
    /// Its height.
    #[og::default(0.2)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres it stands out of the walls.
    #[og::min(0)]
    #[og::unit(m)]
    pub projection: f64,
}
```

<sub>Module `procgen` line 2744</sub>
