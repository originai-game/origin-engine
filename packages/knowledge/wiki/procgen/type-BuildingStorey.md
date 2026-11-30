<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingStorey"></a>

### `BuildingStorey` (struct)

One storey of a building's massing.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `height` | `number` | `3` | ≥ 0.001 | `m` | — | Floor to floor. |
| `inset` | `number` | `0` | ≥ 0 | `m` | — | Metres its footprint is set in from the storey below's (the ring left is a walkable terrace). |
| `slab` | `number` | `0` | ≥ 0 | `m` | — | Its floor slab's thickness: the storey below's ceiling is this far under its floor. |

```rust
/// One storey of a building's massing.
pub struct BuildingStorey {
    /// Floor to floor.
    #[og::default(3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Metres its footprint is set in from the storey below's (the ring left is a walkable terrace).
    #[og::min(0)]
    #[og::unit(m)]
    pub inset: f64,
    /// Its floor slab's thickness: the storey below's ceiling is this far under its floor.
    #[og::min(0)]
    #[og::unit(m)]
    pub slab: f64,
}
```

<sub>Module `procgen` line 2646</sub>
