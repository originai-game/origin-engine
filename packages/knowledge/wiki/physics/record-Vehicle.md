<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Vehicle"></a>

### `og.Vehicle` (component)

Independent wheels on a dynamic chassis: forward +z in 3D, +x in 2D. Four implicit wheels in 3D, two physical wheels in 2D, or up to sixteen VehicleWheel children in either profile. Game code copies vehicleWheels poses to its own Transforms; the engine draws no wheels.

Suspension stiffness and damping are per chassis kilogram. Drive and brake are wheel torques in N·m. Grip is the real friction coefficient multiplied by the ground friction. New numeric tuning fields are off at zero.

3D wheels cast the full suspension droop, skip sensors and honour ContactHook.

Token `og.Vehicle`, registered under the schema name `og.Vehicle`; its value type is `Vehicle`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `throttle` | `number` | `0` | -1 … 1 | — | — | The accelerator, -1 (reverse) to 1. Set it every tick. |
| `steer` | `number` | `0` | -1 … 1 | — | — | The steering, -1 (left) to 1 (right); 3D only. |
| `brake` | `number` | `0` | 0 … 1 | — | — | The brake, 0 to 1. |
| `wheelBase` | `number` | `2.6` | ≥ 0 | `m` | tunable | The distance between the front and rear axles. |
| `track` | `number` | `1.6` | ≥ 0 | `m` | tunable | The distance between the left and right wheels (3D). |
| `wheelRadius` | `number` | `0.4` | ≥ 0.01 | `m` | tunable | The wheels' radius. |
| `mountHeight` | `number` | `0.2` | — | `m` | tunable | The height of the wheel mounts below the chassis centre. |
| `suspensionRest` | `number` | `0.35` | ≥ 0 | `m` | tunable | The suspension's length at rest. |
| `suspensionTravel` | `number` | `0.25` | ≥ 0 | `m` | tunable | How far the suspension compresses or extends from rest. |
| `suspensionStiffness` | `number` | `30` | ≥ 0 | — | tunable | The suspension's stiffness. |
| `compressionDamping` | `number` | `0` | ≥ 0 | — | tunable | Compression damping per chassis kilogram; zero disables it. |
| `reboundDamping` | `number` | `0` | ≥ 0 | — | tunable | Rebound damping per chassis kilogram; zero disables it. |
| `bumpStopStiffness` | `number` | `0` | ≥ 0 | — | tunable | Progressive bump stop coefficient, N/m²; zero disables it. |
| `antiRollStiffness` | `number` | `0` | ≥ 0 | — | tunable | Opposite wheels on the same axle exchange this many N per metre of compression difference; zero disables it (3D). |
| `grip` | `number` | `1` | ≥ 0 | — | tunable | The real tyre friction coefficient, multiplied by the ground friction; no hidden scale. |
| `engineForce` | `number` | `2500` | ≥ 0 | — | tunable | Arcade drive torque per driven wheel in N·m, faded towards maxSpeed. |
| `maxSpeed` | `number` | `40` | ≥ 0 | `mps` | tunable | The top speed: the engine's force fades out towards it (throttle against the motion brakes first). |
| `brakeForce` | `number` | `2000` | ≥ 0 | — | tunable | Brake torque per wheel in N·m before brakeBias. Solved with drive and tyre reaction on wheel angular velocity. |
| `maxSteer` | `number` | `0.55` | 0 … 1.2 | `rad` | tunable | The front wheels' largest steering angle (3D). |
| `drive` | `VehicleDrive` | `"rear"` | — | — | — | Which wheels drive: rear, front or all. |
| `wheelMass` | `number` | `20` | ≥ 0.01 | `kg` | tunable | Wheel mass in both profiles; spin inertia is half the mass times radius squared. |
| `rollInfluence` | `number` | `0` | 0 … 1 | — | tunable | How much the tyres' sideways grip rolls the chassis in a bend (3D): 0 pushes at the centre of mass's height, so the car corners flat and never tips over from steering; towards 1 at the road, the roll that tips a tall car over. |
| `wheelCast` | `VehicleWheelCast` | `"ray"` | — | — | — | 3D wheel contact cast shape; cylinder axle follows steering, width is half its radius. |
| `brakeBias` | `number` | `0` | 0 … 1 | — | tunable | Zero disables bias (equal torque per wheel); otherwise the front axle share of service braking. |
| `aeroDrag` | `number` | `0` | ≥ 0 | — | tunable | Quadratic drag coefficient in kg/m; zero disables drag. |
| `aeroDownforce` | `number` | `0` | ≥ 0 | — | tunable | Downforce coefficient in kg/m along chassis down, times forward speed squared; zero disables it. |
| `rollingResistance` | `number` | `0` | ≥ 0 | — | tunable | Rolling resistance force per wheel, N; zero disables it. |
| `ackermann` | `number` | `0` | 0 … 1 | — | tunable | 3D steering blend from parallel (zero) to Ackermann (one). |
| `steeringFade` | `number` | `0` | ≥ 0 | — | tunable | 3D steering angle divides by one plus this times absolute speed; zero disables it. |
| `abs` | `number` | `0` | 0 … 1 | — | tunable | Service brake release at wheel slip, zero off to one full assistance; handbrake remains unassisted. |
| `tcs` | `number` | `0` | 0 … 1 | — | tunable | Drive torque reduction at wheel slip, zero off to one full assistance. |
| `speed` | `number` | `0` | — | `mps` | read only | Written: the forward speed (m/s; negative reversing). |
| `contacts` | `number` | `0` | — | — | read only | Written: how many wheels touch the ground. |
| `slip` | `number` | `0` | 0 … 1 | — | read only | Written after the step: largest regularised wheel slip, zero gripping towards one sliding, in either profile. |
| `model` | `VehicleModel` | `"arcade"` | — | — | — | Arcade torque or an engine flywheel coupled through a clutch and gearbox to measured wheel angular velocities. Drivetrain requires nonzero engineInertia and clutchStrength. |
| `handbrake` | `number` | `0` | 0 … 1 | — | — | Extra brake torque on flagged wheels (implicit rear), independent of drive torque; blends their friction towards handbrakeGrip. |
| `handbrakeGrip` | `number` | `0.2` | 0 … 1 | — | tunable | Handbrake wheels' friction multiplier at full handbrake, in either profile. |
| `gears` | `readonly number[]` | `[]` | — | — | a list of at most 8 `f32` (`List.f32.8`): reads a frozen copy, writes a whole array | Drivetrain: the forward gears' ratios, first gear first; empty uses 3.4, 2.2, 1.6, 1.25, 1.0, 0.82. |
| `reverseRatio` | `number` | `3.2` | ≥ 0 | — | tunable | Drivetrain: the reverse gear's ratio. |
| `finalDrive` | `number` | `3.6` | ≥ 0 | — | tunable | Drivetrain: the final drive's ratio, after every gear. |
| `idleRpm` | `number` | `900` | ≥ 0 | `rpm` | tunable | Drivetrain: the engine's speed at rest. |
| `maxRpm` | `number` | `6800` | ≥ 1 | `rpm` | tunable | Drivetrain: the rev limit: the engine gives no torque at or above it. |
| `torqueCurve` | `readonly number[]` | `[]` | — | — | a list of at most 8 `f32` (`List.f32.8`): reads a frozen copy, writes a whole array | Drivetrain: the engine's torque (N·m) at full throttle, at evenly spaced speeds from 0 to maxRpm, interpolated between them; empty uses 140, 170, 195, 210, 215, 205, 185, 150 (a 1,000 kg road car's). |
| `automatic` | `boolean` | `true` | — | — | — | Drivetrain: the gearbox shifts by itself, up at shiftUpRpm and down at shiftDownRpm, into reverse when throttle is negative at a standstill and back into first when it is positive. False leaves `gear` to the game (a manual gearbox). |
| `shiftUpRpm` | `number` | `6000` | ≥ 0 | `rpm` | tunable | Drivetrain, automatic: the engine speed it shifts up at. |
| `shiftDownRpm` | `number` | `2800` | ≥ 0 | `rpm` | tunable | Drivetrain, automatic: the engine speed it shifts down at. |
| `clutchTime` | `number` | `0.25` | ≥ 0 | `s` | tunable | Drivetrain: clutch re-engagement ramp after a gear change; first engagement has no delay. |
| `engineInertia` | `number` | `0` | ≥ 0 | — | tunable | Engine flywheel inertia in kg·m²; zero disables the engine. |
| `clutchStrength` | `number` | `0` | ≥ 0 | — | tunable | Maximum clutch torque in N·m; zero disconnects the engine. |
| `engineBraking` | `number` | `0` | ≥ 0 | — | tunable | Engine drag torque per rad/s above idle with closed throttle; zero disables drag. |
| `differential` | `VehicleDifferential` | `"open"` | — | — | — | Open equal-torque, limited slip, or locked wheel angular velocities. |
| `differentialStrength` | `number` | `0` | ≥ 0 | — | tunable | LSD angular-speed convergence rate per second; zero disables LSD coupling. |
| `awdBias` | `number` | `0` | 0 … 1 | — | tunable | Zero disables axle bias (equal driven-wheel torque); otherwise front axle drive share when both axles drive. |
| `gear` | `number` | `0` | -1 … 8 | — | — | Drivetrain: the gear, -1 reverse, 0 neutral, 1 and up forward. An automatic gearbox writes it; for a manual one the game sets it, and each change takes clutchTime. |
| `rpm` | `number` | `0` | — | `rpm` | read only | Written, drivetrain: the engine's speed, for the engine's sound and the tachometer. |

```rust
/// Independent wheels on a dynamic chassis: forward +z in 3D, +x in 2D. Four implicit wheels in 3D, two physical wheels in 2D, or up to sixteen VehicleWheel children in either profile. Game code copies vehicleWheels poses to its own Transforms; the engine draws no wheels.
/// Suspension stiffness and damping are per chassis kilogram. Drive and brake are wheel torques in N·m. Grip is the real friction coefficient multiplied by the ground friction. New numeric tuning fields are off at zero.
/// 3D wheels cast the full suspension droop, skip sensors and honour ContactHook.
#[og::component]
pub struct Vehicle {
    /// The accelerator, -1 (reverse) to 1. Set it every tick.
    #[og::min(-1)]
    #[og::max(1)]
    pub throttle: f32,
    /// The steering, -1 (left) to 1 (right); 3D only.
    #[og::min(-1)]
    #[og::max(1)]
    pub steer: f32,
    /// The brake, 0 to 1.
    #[og::min(0)]
    #[og::max(1)]
    pub brake: f32,
    /// The distance between the front and rear axles.
    #[og::default(2.6)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub wheelBase: f32,
    /// The distance between the left and right wheels (3D).
    #[og::default(1.6)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub track: f32,
    /// The wheels' radius.
    #[og::default(0.4)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub wheelRadius: f32,
    /// The height of the wheel mounts below the chassis centre.
    #[og::default(0.2)]
    #[og::unit(m)]
    #[og::tunable]
    pub mountHeight: f32,
    /// The suspension's length at rest.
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
    /// Progressive bump stop coefficient, N/m²; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub bumpStopStiffness: f32,
    /// Opposite wheels on the same axle exchange this many N per metre of compression difference; zero disables it (3D).
    #[og::min(0)]
    #[og::tunable]
    pub antiRollStiffness: f32,
    /// The real tyre friction coefficient, multiplied by the ground friction; no hidden scale.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub grip: f32,
    /// Arcade drive torque per driven wheel in N·m, faded towards maxSpeed.
    #[og::default(2500)]
    #[og::min(0)]
    #[og::tunable]
    pub engineForce: f32,
    /// The top speed: the engine's force fades out towards it (throttle against the motion brakes first).
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxSpeed: f32,
    /// Brake torque per wheel in N·m before brakeBias. Solved with drive and tyre reaction on wheel angular velocity.
    #[og::default(2000)]
    #[og::min(0)]
    #[og::tunable]
    pub brakeForce: f32,
    /// The front wheels' largest steering angle (3D).
    #[og::default(0.55)]
    #[og::min(0)]
    #[og::max(1.2)]
    #[og::unit(rad)]
    #[og::tunable]
    pub maxSteer: f32,
    /// Which wheels drive: rear, front or all.
    pub drive: VehicleDrive,
    /// Wheel mass in both profiles; spin inertia is half the mass times radius squared.
    #[og::default(20)]
    #[og::min(0.01)]
    #[og::unit(kg)]
    #[og::tunable]
    pub wheelMass: f32,
    /// How much the tyres' sideways grip rolls the chassis in a bend (3D): 0 pushes at the centre of mass's height, so the car corners flat and never tips over from steering; towards 1 at the road, the roll that tips a tall car over.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub rollInfluence: f32,
    /// 3D wheel contact cast shape; cylinder axle follows steering, width is half its radius.
    pub wheelCast: VehicleWheelCast,
    /// Zero disables bias (equal torque per wheel); otherwise the front axle share of service braking.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub brakeBias: f32,
    /// Quadratic drag coefficient in kg/m; zero disables drag.
    #[og::min(0)]
    #[og::tunable]
    pub aeroDrag: f32,
    /// Downforce coefficient in kg/m along chassis down, times forward speed squared; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub aeroDownforce: f32,
    /// Rolling resistance force per wheel, N; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub rollingResistance: f32,
    /// 3D steering blend from parallel (zero) to Ackermann (one).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub ackermann: f32,
    /// 3D steering angle divides by one plus this times absolute speed; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub steeringFade: f32,
    /// Service brake release at wheel slip, zero off to one full assistance; handbrake remains unassisted.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub abs: f32,
    /// Drive torque reduction at wheel slip, zero off to one full assistance.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub tcs: f32,
    /// Written: the forward speed (m/s; negative reversing).
    #[og::unit(mps)]
    #[og::readonly]
    pub speed: f32,
    /// Written: how many wheels touch the ground.
    #[og::readonly]
    pub contacts: u32,
    /// Written after the step: largest regularised wheel slip, zero gripping towards one sliding, in either profile.
    #[og::min(0)]
    #[og::max(1)]
    #[og::readonly]
    pub slip: f32,
    /// Arcade torque or an engine flywheel coupled through a clutch and gearbox to measured wheel angular velocities. Drivetrain requires nonzero engineInertia and clutchStrength.
    pub model: VehicleModel,
    /// Extra brake torque on flagged wheels (implicit rear), independent of drive torque; blends their friction towards handbrakeGrip.
    #[og::min(0)]
    #[og::max(1)]
    pub handbrake: f32,
    /// Handbrake wheels' friction multiplier at full handbrake, in either profile.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub handbrakeGrip: f32,
    /// Drivetrain: the forward gears' ratios, first gear first; empty uses 3.4, 2.2, 1.6, 1.25, 1.0, 0.82.
    pub gears: List<f32, 8>,
    /// Drivetrain: the reverse gear's ratio.
    #[og::default(3.2)]
    #[og::min(0)]
    #[og::tunable]
    pub reverseRatio: f32,
    /// Drivetrain: the final drive's ratio, after every gear.
    #[og::default(3.6)]
    #[og::min(0)]
    #[og::tunable]
    pub finalDrive: f32,
    /// Drivetrain: the engine's speed at rest.
    #[og::default(900)]
    #[og::min(0)]
    #[og::unit(rpm)]
    #[og::tunable]
    pub idleRpm: f32,
    /// Drivetrain: the rev limit: the engine gives no torque at or above it.
    #[og::default(6800)]
    #[og::min(1)]
    #[og::unit(rpm)]
    #[og::tunable]
    pub maxRpm: f32,
    /// Drivetrain: the engine's torque (N·m) at full throttle, at evenly spaced speeds from 0 to maxRpm, interpolated between them; empty uses 140, 170, 195, 210, 215, 205, 185, 150 (a 1,000 kg road car's).
    pub torqueCurve: List<f32, 8>,
    /// Drivetrain: the gearbox shifts by itself, up at shiftUpRpm and down at shiftDownRpm, into reverse when throttle is negative at a standstill and back into first when it is positive. False leaves `gear` to the game (a manual gearbox).
    #[og::default(true)]
    pub automatic: bool,
    /// Drivetrain, automatic: the engine speed it shifts up at.
    #[og::default(6000)]
    #[og::min(0)]
    #[og::unit(rpm)]
    #[og::tunable]
    pub shiftUpRpm: f32,
    /// Drivetrain, automatic: the engine speed it shifts down at.
    #[og::default(2800)]
    #[og::min(0)]
    #[og::unit(rpm)]
    #[og::tunable]
    pub shiftDownRpm: f32,
    /// Drivetrain: clutch re-engagement ramp after a gear change; first engagement has no delay.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub clutchTime: f32,
    /// Engine flywheel inertia in kg·m²; zero disables the engine.
    #[og::min(0)]
    #[og::tunable]
    pub engineInertia: f32,
    /// Maximum clutch torque in N·m; zero disconnects the engine.
    #[og::min(0)]
    #[og::tunable]
    pub clutchStrength: f32,
    /// Engine drag torque per rad/s above idle with closed throttle; zero disables drag.
    #[og::min(0)]
    #[og::tunable]
    pub engineBraking: f32,
    /// Open equal-torque, limited slip, or locked wheel angular velocities.
    pub differential: VehicleDifferential,
    /// LSD angular-speed convergence rate per second; zero disables LSD coupling.
    #[og::min(0)]
    #[og::tunable]
    pub differentialStrength: f32,
    /// Zero disables axle bias (equal driven-wheel torque); otherwise front axle drive share when both axles drive.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub awdBias: f32,
    /// Drivetrain: the gear, -1 reverse, 0 neutral, 1 and up forward. An automatic gearbox writes it; for a manual one the game sets it, and each change takes clutchTime.
    #[og::min(-1)]
    #[og::max(8)]
    pub gear: i32,
    /// Written, drivetrain: the engine's speed, for the engine's sound and the tachometer.
    #[og::unit(rpm)]
    #[og::readonly]
    pub rpm: f32,
}
```

<sub>Module `physics` line 1068</sub>
