<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-VehicleModel"></a>

### `VehicleModel` (enum)

How a vehicle's engine is modelled: Vehicle.model.

A string: one of the variants below. The zero value is `"arcade"`.

| Variant | Doc |
|---|---|
| `"arcade"` | The arcade car: engineForce, faded out towards maxSpeed. |
| `"drivetrain"` | An engine with a torque curve driving through a gearbox. |

```rust
/// How a vehicle's engine is modelled: Vehicle.model.
pub enum VehicleModel {
    /// The arcade car: engineForce, faded out towards maxSpeed.
    arcade,
    /// An engine with a torque curve driving through a gearbox.
    drivetrain,
}
```

<sub>Module `physics` line 1056</sub>
