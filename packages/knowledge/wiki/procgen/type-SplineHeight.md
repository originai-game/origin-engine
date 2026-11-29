<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineHeight"></a>

### `SplineHeight` (enum)

Where a spline's heights come from.

A string: one of the variants below. The zero value is `"spline"`.

| Variant | Doc |
|---|---|
| `"spline"` | The curve's own y. |
| `"ground"` | The ground under it (the curve's y where the ground has no sample), smoothed and graded by the profile. |

```rust
/// Where a spline's heights come from.
pub enum SplineHeight {
    /// The curve's own y.
    spline,
    /// The ground under it (the curve's y where the ground has no sample), smoothed and graded by the profile.
    ground,
}
```

<sub>Module `procgen` line 1355</sub>
