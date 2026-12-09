import { file } from "@origingame/engine/author";

// The cars a driver can take out: the roadster (an arcade car, the free
// drive's), the rally car (an engine, a clutch and a manual gearbox) and the
// rival's coupe (the same drivetrain, shifting by itself, all four wheels driven).
export default file.table({ record: "CarTuning", rows: [
  { id: "roadster", values: {
    name: "cars.roadster",
    paint: [0.8, 0.15, 0.1],
    wheelBase: 2.6, track: 1.7, wheelRadius: 0.35, mountHeight: -0.3,
    suspensionRest: 0.3, suspensionTravel: 0.18, suspensionStiffness: 50, compressionDamping: 4.5, reboundDamping: 4.5,
    maxSteer: 0.5, rollInfluence: 0.1, engineForce: 2100, maxSpeed: 30, grip: 1.2,
  } },
  { id: "rally", values: {
    name: "cars.rally",
    paint: [0.1, 0.35, 0.8],
    mass: 1100, wheelBase: 2.6, track: 1.7, wheelRadius: 0.35, mountHeight: -0.3,
    suspensionRest: 0.32, suspensionTravel: 0.22, suspensionStiffness: 45, compressionDamping: 4.5, reboundDamping: 4.5,
    maxSteer: 0.5, rollInfluence: 0.1, maxSpeed: 40, grip: 1.3,
    drive: "all", model: "drivetrain", automatic: false, gears: [3.2, 2.1, 1.5, 1.15, 0.92],
    finalDrive: 3.9, engineInertia: 0.25, clutchStrength: 600, engineBraking: 0.4,
  } },
  { id: "coupe", values: {
    name: "cars.coupe",
    paint: [0.9, 0.75, 0.15],
    mass: 1050, wheelBase: 2.6, track: 1.7, wheelRadius: 0.35, mountHeight: -0.3,
    suspensionRest: 0.3, suspensionTravel: 0.2, suspensionStiffness: 50, compressionDamping: 4.5, reboundDamping: 4.5,
    maxSteer: 0.5, rollInfluence: 0.1, maxSpeed: 36, grip: 1.25,
    drive: "all", model: "drivetrain", automatic: true, gears: [3.2, 2.1, 1.5, 1.15, 0.92],
    finalDrive: 3.9, engineInertia: 0.25, clutchStrength: 600, engineBraking: 0.3,
  } },
] });
