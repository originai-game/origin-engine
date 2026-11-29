<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-VehicleWheel"></a>

### `og.VehicleWheel` (component)

A wheel of its nearest Vehicle ancestor in either profile. Up to sixteen in entity order replace the implicit wheels. Mount is independent of the visual Transform, which game code may update from vehicleWheels.

Token `og.VehicleWheel`, registered under the schema name `og.VehicleWheel`; its value type is `VehicleWheel`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mount` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Chassis-local suspension hard point. Zero captures the initial local Transform once, never the animated wheel pose. |
| `radius` | `number` | `0.4` | ≥ 0.01 | `m` | tunable | The wheel's radius. |
| `suspensionRest` | `number` | `0.35` | ≥ 0 | `m` | tunable | The suspension's length at rest, down from the wheel's position. |
| `suspensionTravel` | `number` | `0.25` | ≥ 0 | `m` | tunable | How far the suspension compresses or extends from rest. |
| `suspensionStiffness` | `number` | `30` | ≥ 0 | — | tunable | The suspension's stiffness. |
| `compressionDamping` | `number` | `0` | ≥ 0 | — | tunable | Compression damping per chassis kilogram; zero disables it. |
| `reboundDamping` | `number` | `0` | ≥ 0 | — | tunable | Rebound damping per chassis kilogram; zero disables it. |
| `grip` | `number` | `1` | ≥ 0 | — | tunable | The tyre's grip, as og.Vehicle's `grip`. |
| `steer` | `number` | `0` | -1 … 1 | — | tunable | How much of the vehicle's steering it takes: 1 a front wheel, 0 none, negative steers the other way (rear-wheel steering). |
| `drive` | `boolean` | `false` | — | — | — | Whether the engine drives it (og.Vehicle.drive is then unused). |
| `brake` | `boolean` | `true` | — | — | — | Whether the brake brakes it. |
| `handbrake` | `boolean` | `false` | — | — | — | Whether the handbrake brakes it and handbrakeGrip applies to it. |

```rust
/// A wheel of its nearest Vehicle ancestor in either profile. Up to sixteen in entity order replace the implicit wheels. Mount is independent of the visual Transform, which game code may update from vehicleWheels.
#[og::component]
pub struct VehicleWheel {
    /// Chassis-local suspension hard point. Zero captures the initial local Transform once, never the animated wheel pose.
    #[og::unit(m)]
    pub mount: Vector3,
    /// The wheel's radius.
    #[og::default(0.4)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The suspension's length at rest, down from the wheel's position.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub suspensionRest: f32,
    /// How far the suspension compresses or extends from rest.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub suspensionTravel: f32,
    /// The suspension's stiffness.
    #[og::default(30)]
    #[og::min(0)]
    #[og::tunable]
    pub suspensionStiffness: f32,
    /// Compression damping per chassis kilogram; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub compressionDamping: f32,
    /// Rebound damping per chassis kilogram; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub reboundDamping: f32,
    /// The tyre's grip, as og.Vehicle's `grip`.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub grip: f32,
    /// How much of the vehicle's steering it takes: 1 a front wheel, 0 none, negative steers the other way (rear-wheel steering).
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub steer: f32,
    /// Whether the engine drives it (og.Vehicle.drive is then unused).
    pub drive: bool,
    /// Whether the brake brakes it.
    #[og::default(true)]
    pub brake: bool,
    /// Whether the handbrake brakes it and handbrakeGrip applies to it.
    pub handbrake: bool,
}
```

<sub>Module `physics` line 1317</sub>
