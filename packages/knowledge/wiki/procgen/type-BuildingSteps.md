<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingSteps"></a>

### `BuildingSteps` (struct)

Steps down from each ground-floor door to the ground (riser 0: none).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `riser` | `number` | `0` | ≥ 0 | `m` | — | Its riser. |
| `tread` | `number` | `0.3` | ≥ 0.001 | `m` | — | Its tread. |
| `margin` | `number` | `0` | ≥ 0 | `m` | — | Metres they reach past the door on each side. |

```rust
/// Steps down from each ground-floor door to the ground (riser 0: none).
pub struct BuildingSteps {
    /// Its riser.
    #[og::min(0)]
    #[og::unit(m)]
    pub riser: f64,
    /// Its tread.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub tread: f64,
    /// Metres they reach past the door on each side.
    #[og::min(0)]
    #[og::unit(m)]
    pub margin: f64,
}
```

<sub>Module `procgen` line 2324</sub>
