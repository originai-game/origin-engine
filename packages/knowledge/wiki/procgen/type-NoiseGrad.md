<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-NoiseGrad"></a>

### `NoiseGrad` (struct)

Noise value together with its analytical partial derivatives `(dx, dy, dz)` (dz is 0 in 2D).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `value` | `number` | `0` | — | — | — | Noise sample at the point, about -1 to 1. |
| `dx` | `number` | `0` | — | — | — | Partial derivative along x. |
| `dy` | `number` | `0` | — | — | — | Partial derivative along y. |
| `dz` | `number` | `0` | — | — | — | Partial derivative along z (0 for 2D noise). |

```rust
/// Noise value together with its analytical partial derivatives `(dx, dy, dz)` (dz is 0 in 2D).
pub struct NoiseGrad {
    /// Noise sample at the point, about -1 to 1.
    pub value: f32,
    /// Partial derivative along x.
    pub dx: f32,
    /// Partial derivative along y.
    pub dy: f32,
    /// Partial derivative along z (0 for 2D noise).
    pub dz: f32,
}
```

<sub>Module `procgen` line 89</sub>
