#![og::part(physics)]

/// Which wheels the engine drives: Vehicle.drive.
pub enum VehicleDrive {
    /// The rear wheels drive.
    rear,
    /// The front wheels drive.
    front,
    /// Every wheel drives.
    all,
}

/// A VehicleDrive field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = VehicleDrive)]
pub struct VehicleDrive;

/// How a vehicle's engine is modelled: Vehicle.model.
pub enum VehicleModel {
    /// The arcade car: engineForce, faded out towards maxSpeed.
    arcade,
    /// An engine with a torque curve driving through a gearbox.
    drivetrain,
}

/// A VehicleModel field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = VehicleModel)]
pub struct VehicleModel;

/// A car: independent wheels under a dynamic chassis, forward +z in 3D and +x in 2D, its body painted with `carPaint: 1` (StandardMaterialDesc.carPaint). Four implicit wheels in 3D, two physical wheels in 2D, or up to sixteen VehicleWheel children in either profile. Game code copies vehicleWheels poses to its own Transforms; the engine draws no wheels.
/// Suspension stiffness and damping are per chassis kilogram. Drive and brake are wheel torques in N·m. Grip is the real friction coefficient multiplied by the ground friction. Left alone it has a passenger car's damping, anti-roll bars, air drag and rolling resistance, the last three by its own mass and size; each is off at 0.
/// 3D wheels cast the full suspension droop, skip sensors and honour ContactHook.
/// Dust and powder snow need nothing more either: the wheels raise them off a terrain layer whose `ground` is dirt, sand or snow (TerrainSoftDesc.dust).
/// Driving through water needs nothing more: the wheels raise the bow wave, side sheets and wake, throw spray, and drip and leave wet tracks after.
/// A whole car for `src/main.ts`: `spawnCar` from `start`, `WheelPoses` among the systems. A model's own body takes the paint from its own source, `carPaint` among its materials' fields.
#[doc = r#"```ts
import { defineSystem, og, type Entity, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

export function spawnCar(world: World): Entity {
  const car = must(world.spawn({ name: "car", position: { x: 0, y: 1, z: 0 } }));
  must(world.insert(car, og.RigidBody, { mass: 1400 }));
  must(world.insert(car, og.Collider, { shape: "box", size: { x: 1.7, y: 0.7, z: 4.2 }, offset: { x: 0, y: 0.2, z: 0 } }));
  must(world.insert(car, og.Vehicle, { engineForce: 1200, maxSpeed: 45 }));
  must(world.insert(car, og.FollowCamera, { offset: { x: 0, y: 2, z: 6.5 }, followRotation: true }));
  // carPaint: the lacquer, the flakes and the ripple of a sprayed coat. Without it the body is plain plastic.
  const body = must(world.spawn({ name: "car/body", parent: car, position: { x: 0, y: 0.2, z: 0 } }));
  must(world.insert(body, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 1.8, height: 0.7, depth: 4.3 })),
    material: must(og.render.standardMaterial(world, { color: { r: 0.5, g: 0.02, b: 0.02 }, carPaint: 1 })),
  }));
  const tyre = must(og.render.standardMaterial(world, { color: { r: 0.02, g: 0.02, b: 0.02 }, roughness: 0.9 }));
  for (let i = 0; i < 4; i++) {
    const wheel = must(world.spawn({ name: `car/wheel/${i}` }));
    must(world.insert(wheel, og.Mesh, { geometry: must(og.render.sphereGeometry(world, { radius: 0.35 })), material: tyre }));
  }
  return car;
}

// The engine rolls the wheels and draws none: each drawn one follows its own.
export const WheelPoses = defineSystem("WheelPoses", { reads: [og.Vehicle], writes: [og.Transform], phase: "late" }, (_q, _time, world) => {
  const wheels = og.physics.vehicleWheels(world, world.find("car")!);
  if (!wheels.ok) return; // before the car's first step
  wheels.value.forEach((w, i) => must(world.set(world.find(`car/wheel/${i}`)!, og.Transform, { position: w.position, quaternion: w.quaternion })));
});
```"#]
#[og::aliases("car, truck, car splash wake, vehicle drives through water, ford a river, wade, tyre spray, wet tyre tracks, aquaplaning, dust trail behind a car, wheel dust, snow powder off tyres, rally")]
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
    /// Compression damping per chassis kilogram: a passenger car's, a quarter of critical on the default springs. 0 disables it.
    #[og::default(1.4)]
    #[og::min(0)]
    #[og::tunable]
    pub compressionDamping: f32,
    /// Rebound damping per chassis kilogram: a passenger car's, stiffer than in compression. 0 disables it.
    #[og::default(2.5)]
    #[og::min(0)]
    #[og::tunable]
    pub reboundDamping: f32,
    /// Progressive bump stop coefficient, N/m²; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub bumpStopStiffness: f32,
    /// Opposite wheels on the same axle exchange this many N per metre of compression difference (3D). -1, the default: a third of a wheel's spring, as a passenger car's bars (15000 on 1500 kg). 0 disables it.
    #[og::default(-1)]
    #[og::min(-1)]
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
    /// Quadratic drag coefficient in kg/m. -1, the default: a passenger car's for its track (0.4 at 1.6 m, by the square of the track). 0 disables drag.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub aeroDrag: f32,
    /// Downforce coefficient in kg/m along chassis down, times forward speed squared; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub aeroDownforce: f32,
    /// Rolling resistance force per wheel, N. -1, the default: road tyres', 1.2 % of the weight, shared by its wheels (44 each on 1500 kg). 0 disables it.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub rollingResistance: f32,
    /// What a cubic metre of water weighs against it. In og.Water, og.WaterSurface or og.WaterLine each wheel parts the water it stands in, is held back and a little up by it and drives with its tread; the chassis is held back as a hull is. A light vehicle feels less, so that it never floats off its wheels: og.Buoyancy floats one. 0: it feels no water.
    #[og::default(1000)]
    #[og::min(0)]
    #[og::unit(kgPerM3)]
    #[og::tunable]
    pub waterDensity: f32,
    /// How much of its grip water takes from a wheel, more the deeper and the faster; 0 none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub waterGrip: f32,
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
    /// Compression damping per chassis kilogram: a passenger car's, a quarter of critical on the default springs. 0 disables it.
    #[og::default(1.4)]
    #[og::min(0)]
    #[og::tunable]
    pub compressionDamping: f32,
    /// Rebound damping per chassis kilogram: a passenger car's, stiffer than in compression. 0 disables it.
    #[og::default(2.5)]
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

/// The 3D wheel contact cast shape.
pub enum VehicleWheelCast {
    /// Ray through full droop plus wheel radius.
    ray,
    /// Sphere sweep through full droop.
    sphere,
    /// Steered cylinder sweep through full droop.
    cylinder,
}

/// A VehicleWheelCast variant index.
#[og::column(array = Uint32Array, stride = 1, value = VehicleWheelCast)]
pub struct VehicleWheelCast;

/// Driven-wheel angular coupling.
pub enum VehicleDifferential {
    /// Equal torque, independent wheel speed.
    open,
    /// Limited-slip coupling at differentialStrength.
    lsd,
    /// Locked angular velocities.
    locked,
}

/// A VehicleDifferential variant index.
#[og::column(array = Uint32Array, stride = 1, value = VehicleDifferential)]
pub struct VehicleDifferential;
