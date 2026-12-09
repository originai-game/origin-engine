// The cars: an og.Vehicle on a box chassis tuned from its table row. The
// player's car has the implicit four wheels, drawn as meshes at the chassis'
// corners; a car spawned with its own og.VehicleWheel children draws each
// wheel where og.physics.vehicleWheels says it is. The player's car is driven
// through the vehicle actions; its speed and slip are read back for the HUD,
// the tyres and the sound.
import { defineComponent, defineResource, defineSystem, f32, og, quat, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";
import { Hills, START } from "./hills.ts";
import { must, named } from "./must.ts";
import { paintOf, tuning, vehicleOf } from "./tuning.ts";

/** The run as the HUD, the tyres and the playtest read it. */
export const Drive = defineResource("Drive", { kmh: f32(), slip: f32(), lowest: f32(99) });

/** A wheel cylinder turned to roll about the chassis' x axis. */
const ACROSS = og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, Math.PI / 2);

/** The wheel spots: left front, right front, left rear, right rear (the order og.physics.vehicleWheels answers in). */
const CORNERS = [["lf", -1, 1], ["rf", 1, 1], ["lb", -1, -1], ["rb", 1, -1]] as const;

/**
 * Spawn a car of the tuning row `id`: with
 * `ownWheels`, four og.VehicleWheel children (front steering, all four
 * driven) in place of the implicit wheels.
 */
export function spawnCar(world: World, name: string, id: string, at: Vector3, quaternion: Quaternion, ownWheels = false): Entity {
  const t = tuning(world, id);
  const car = must(world.spawn({ name, position: at, quaternion }));
  must(world.insert(car, og.RigidBody, { kind: "dynamic", mass: t.mass, angularDamping: 0.4, ccd: true }));
  must(world.insert(car, og.Collider, { shape: "box", size: { x: t.track, y: 0.25, z: t.wheelBase + 1.4 }, friction: 0.05 }));
  must(world.insert(car, og.Velocity, {}));
  must(world.insert(car, og.Vehicle, vehicleOf(world, id)));
  const box = must(og.render.boxGeometry(world, {}));
  const body = must(world.spawn({ name: `${name}/body`, parent: car, position: { x: 0, y: 0.25, z: 0 }, scale: { x: t.track, y: 0.6, z: t.wheelBase + 1.4 } }));
  must(world.insert(body, og.Mesh, { geometry: box, material: paintOf(world, id), castShadow: true }));
  const tyre = must(og.render.cylinderGeometry(world, { radiusTop: t.wheelRadius, radiusBottom: t.wheelRadius, height: 0.25, radialSegments: 16 }));
  const rubber = must(og.render.standardMaterial(world, { color: { r: 0.06, g: 0.06, b: 0.06 }, roughness: 0.8 }));
  for (const [spot, side, end] of CORNERS) {
    const mount = { x: (side * t.track) / 2, y: t.mountHeight, z: (end * t.wheelBase) / 2 };
    const w = must(world.spawn({ name: `${name}/wheel-${spot}`, parent: car, position: mount, quaternion: ACROSS }));
    must(world.insert(w, og.Mesh, { geometry: tyre, material: rubber, castShadow: true }));
    if (ownWheels) {
      must(world.insert(w, og.VehicleWheel, {
        mount, radius: t.wheelRadius, suspensionRest: t.suspensionRest, suspensionTravel: t.suspensionTravel, suspensionStiffness: t.suspensionStiffness,
        compressionDamping: t.compressionDamping, reboundDamping: t.reboundDamping, grip: t.grip, steer: end > 0 ? 1 : 0, drive: true, handbrake: end < 0,
      }));
    }
  }
  return car;
}

export function startCar(world: World): void {
  const ground = must(world.resource(Hills)).startGround;
  const car = spawnCar(world, "car", "roadster", { x: START.x, y: ground + 1, z: START.z }, { x: 0, y: 0, z: 0, w: 1 });
  must(world.insert(car, PlayerControls, {}));
}

/** A car whose controls are the player's vehicle actions. */
export const PlayerControls = defineComponent("PlayerControls", {});
/** A car held at the line: brakes on, throttle off, whoever drives it. */
export const Held = defineComponent("Held", {});

/**
 * The vehicle actions into the player's car: throttle, brake, steering and
 * handbrake, and with a manual gearbox the shifts (first to the top gear,
 * reverse below neutral).
 */
export const Driver = defineSystem(
  "Driver",
  { queries: { driven: { all: [PlayerControls, og.Vehicle] } }, access: { read: [Held], write: [og.Vehicle], resources: [og.Input] } },
  (q, _t, world) => {
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const car = a.entity(i);
        const held = world.has(car, Held);
        const v = must(world.get(car, og.Vehicle));
        const shift = (og.input.isActionJustPressed(world, "shiftUp") ? 1 : 0) - (og.input.isActionJustPressed(world, "shiftDown") ? 1 : 0);
        const top = v.gears.length > 0 ? v.gears.length : 6;
        const gear = v.model === "drivetrain" && !v.automatic ? Math.max(-1, Math.min(top, v.gear + shift)) : v.gear;
        if (gear !== v.gear) og.assert.reachable("the driver shifts a manual gearbox");
        must(world.set(car, og.Vehicle, {
          throttle: held ? 0 : og.input.actionValue(world, "throttle"),
          brake: held ? 1 : og.input.actionValue(world, "brake"),
          handbrake: og.input.actionValue(world, "handbrake"),
          steer: og.input.actionValue(world, "steer"),
          gear,
        }));
      }
    }
  },
);

/** The player's car's speed and slip, read back after its controls are set. */
export const Speedo = defineSystem("Speedo", { reads: [og.Vehicle], writes: [Drive], after: ["Driver"] }, (_q, _t, world) => {
  const v = must(world.get(named(world, "car"), og.Vehicle));
  const d = must(world.resource(Drive));
  d.kmh = Math.abs(v.speed) * 3.6;
  d.slip = v.slip;
  og.assert.always(Number.isFinite(d.kmh) && d.kmh < 250, "the car's speed stays finite and plausible", { kmh: d.kmh });
  og.assert.sometimes(d.kmh > 20, "the car drives over 20 km/h");
});

/** The car never sinks under the hills (their lowest point is 0). */
export const Ground = defineSystem("Ground", { reads: [og.Transform], writes: [Drive], after: ["Speedo"] }, (_q, _t, world) => {
  const y = must(world.get(named(world, "car"), og.Transform)).position.y;
  const d = must(world.resource(Drive));
  d.lowest = Math.min(d.lowest, y);
  og.assert.always(y > -0.5, "the car never falls through the terrain", { y });
});

/** Each og.VehicleWheel drawn where the last step left it: its pose turned into its chassis' frame. */
export const WheelPoses = defineSystem(
  "WheelPoses",
  { queries: { wheels: { all: [og.VehicleWheel, og.Parent] } }, access: { read: [og.Vehicle, og.Parent], write: [og.Transform] } },
  (q, _t, world) => {
  const cars = new Set<Entity>();
  for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) cars.add(must(world.get(a.entity(i), og.Parent)).entity);
  for (const car of cars) {
    // A car spawned this tick has not stepped: its wheels stay at their mounts until it has.
    const poses = og.physics.vehicleWheels(world, car);
    if (!poses.ok) continue;
    const inverse = quat.invert(must(world.get(car, og.Transform)).quaternion);
    for (const pose of poses.value) {
      must(world.set(pose.entity, og.Transform, {
        position: must(og.transform.worldToLocal(world, car, pose.position)),
        quaternion: quat.multiply(quat.multiply(inverse, pose.quaternion), ACROSS),
      }));
    }
    og.assert.reachable("a car's own wheels are drawn from their poses");
  }
  },
);

export function carFacts(world: World) {
  const d = must(world.resource(Drive));
  return { kmh: d.kmh, slip: d.slip, lowest: d.lowest, gear: must(world.get(named(world, "car"), og.Vehicle)).gear };
}
