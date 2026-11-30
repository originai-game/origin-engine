<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingTrim"></a>

### `BuildingTrim` (struct)

A block standing out of a wall over or under an opening: a sill, a lintel, a canopy.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `height` | `number` | `0.1` | ≥ 0.001 | `m` | — | Its thickness, up the wall. |
| `projection` | `number` | `0` | ≥ 0 | `m` | — | Metres it stands out of the wall's outer face. |
| `overhang` | `number` | `0` | ≥ 0 | `m` | — | Metres it reaches past the opening on each side. |

```rust
/// A block standing out of a wall over or under an opening: a sill, a lintel, a canopy.
pub struct BuildingTrim {
    /// Its thickness, up the wall.
    #[og::default(0.1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres it stands out of the wall's outer face.
    #[og::min(0)]
    #[og::unit(m)]
    pub projection: f64,
    /// Metres it reaches past the opening on each side.
    #[og::min(0)]
    #[og::unit(m)]
    pub overhang: f64,
}
```

<sub>Module `procgen` line 2597</sub>
