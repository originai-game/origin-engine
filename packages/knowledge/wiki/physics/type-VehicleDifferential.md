<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-VehicleDifferential"></a>

### `VehicleDifferential` (enum)

Driven-wheel angular coupling.

A string: one of the variants below. The zero value is `"open"`.

| Variant | Doc |
|---|---|
| `"open"` | Equal torque, independent wheel speed. |
| `"lsd"` | Limited-slip coupling at differentialStrength. |
| `"locked"` | Locked angular velocities. |

```rust
/// Driven-wheel angular coupling.
pub enum VehicleDifferential {
    /// Equal torque, independent wheel speed.
    open,
    /// Limited-slip coupling at differentialStrength.
    lsd,
    /// Locked angular velocities.
    locked,
}
```

<sub>Module `physics` line 1382</sub>
