// The cars' tuning as a data table (content/tables/cars.ts, og.table): each
// row sets a chassis' mass, its og.Vehicle and its paint (src/car.ts).
import { og, type Entity, type Material, type Vehicle, type VehicleDrive, type VehicleModel, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { CarTuning } from "./schema/car.ts";

/** The table's asset id. */
export const CARS = "base/tables/cars";

export function startTuning(world: World): void {
  must(og.table.load(world, CARS, CarTuning));
}

/** A car's tuning row, by its id. */
export function tuning(world: World, id: string) {
  return must(og.table.get(world, must(og.table.row(world, CARS, id)), CarTuning));
}

/** The ids of every car a driver can take out, in the table's order. */
export function carIds(world: World): string[] {
  return must(og.table.rows(world, CARS)).map((row) => must(og.table.name(world, row)).id);
}

/** The og.Vehicle fields a row sets. */
export function vehicleOf(world: World, id: string): Partial<Vehicle> {
  const t = tuning(world, id);
  return {
    wheelBase: t.wheelBase, track: t.track, wheelRadius: t.wheelRadius, mountHeight: t.mountHeight,
    suspensionRest: t.suspensionRest, suspensionTravel: t.suspensionTravel, suspensionStiffness: t.suspensionStiffness,
    compressionDamping: t.compressionDamping, reboundDamping: t.reboundDamping,
    maxSteer: t.maxSteer, rollInfluence: t.rollInfluence, engineForce: t.engineForce, maxSpeed: t.maxSpeed, grip: t.grip,
    drive: t.drive as VehicleDrive, model: t.model as VehicleModel, automatic: t.automatic, gears: t.gears,
    finalDrive: t.finalDrive, maxRpm: t.maxRpm, engineInertia: t.engineInertia, clutchStrength: t.clutchStrength, engineBraking: t.engineBraking,
  };
}

/** The cooked PBR car model for each tuning row. */
const CAR_MODELS: Record<string, string> = {
  roadster: "base/models/gt-roadster",
  rally: "base/models/rally-car",
  coupe: "base/models/coupe-car",
};

export function carModelAsset(id: string): string {
  return CAR_MODELS[id] ?? CAR_MODELS.roadster!;
}

/** Bottom-pivot models sit one tyre radius below the uncompressed axle. */
export function bodyOffset(t: ReturnType<typeof tuning>): number {
  return -t.mountHeight - t.suspensionRest - t.wheelRadius;
}

export function chassisSize(t: ReturnType<typeof tuning>) {
  return { x: t.track + 0.2, y: 0.7, z: t.wheelBase + 1.6 };
}

/** A car's paint from its row. */
export function paintOf(world: World, id: string): Material {
  return must(og.render.standardMaterial(world, { color: tuning(world, id).paint, metalness: 0.35, roughness: 0.25 }));
}

/** Retune a car that is in place, `body` its model entity: its mass, og.Vehicle and 3D model from the row; a manual gearbox in first. */
export function tune(world: World, car: Entity, body: Entity, id: string): void {
  const t = tuning(world, id);
  must(world.set(car, og.RigidBody, { mass: t.mass }));
  must(world.set(car, og.Collider, { size: chassisSize(t) }));
  must(world.set(body, og.Transform, { position: { x: 0, y: bodyOffset(t), z: 0 } }));
  const vehicle = vehicleOf(world, id);
  must(world.set(car, og.Vehicle, vehicle.model === "drivetrain" && vehicle.automatic === false ? { ...vehicle, gear: 1 } : vehicle));
  must(world.set(body, og.Model, { asset: must(og.load.gltf(world, carModelAsset(id))) }));
}
