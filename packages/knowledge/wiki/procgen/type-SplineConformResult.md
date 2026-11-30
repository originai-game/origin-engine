<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineConformResult"></a>

### `SplineConformResult` (struct)

The ground after a conform, and where it lies under the line.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `heights` | `Float32Array` | — | — | — | — | columns × rows metres, as the ground's. |
| `weight` | `Float32Array` | — | — | — | — | columns × rows in 0..1: 1 on the bed, falling to 0 across the shoulder (a road's material weight, a placement exclusion mask). |

```rust
/// The ground after a conform, and where it lies under the line.
pub struct SplineConformResult {
    /// columns × rows metres, as the ground's.
    pub heights: Float32Array,
    /// columns × rows in 0..1: 1 on the bed, falling to 0 across the shoulder (a road's material weight, a placement exclusion mask).
    pub weight: Float32Array,
}
```

<sub>Module `procgen` line 2365</sub>
