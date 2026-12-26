// The rescue boat: a real hull of 18.5 t that og.Buoyancy floats on the drawn
// sea, driven by propellers that push only while they are under water. Its
// keel holds it to its course; the seas do the rest.
import { bool, defineComponent, defineEvent, defineSystem, f32, og, u32, vec3, type World } from "@origingame/engine";
import { DRAFT, LENGTH, LIFEBOAT, MASS, PROPELLER, hullIndices, hullPoints } from "../lib/hull.ts";
import { Mission, Survivor } from "./mission-state.ts";
import { Pilot, pilotWish } from "./pilot.ts";
import { must } from "./must.ts";
import { SEA, SEA_READS, waterAt } from "./sea.ts";

export const BOAT = "boat";

/** Where the bow cuts the water (boat frame). */
const BOW = { x: 0, y: -0.4, z: LENGTH / 2 - 1.2 } as const;

export const BOAT_TUNING = {
  /** Newtons ahead at full throttle, and the share astern. */
  thrust: 165000,
  astern: 0.45,
  /** How far the drives swivel (rad). */
  steer: 0.5,
  /** Throttle and helm move this much a second. */
  throttleRate: 0.7,
  helmRate: 2.4,
  /** Resistance ahead (N per (m/s)²): what tops its speed out. */
  resistance: 780,
} as const;

export const Boat = defineComponent("Boat", {
  throttle: f32(0),
  helm: f32(0),
  /** Speed ahead (m/s). */
  speed: f32(0),
  /** How much of the propellers is under water. */
  bite: f32(0),
  /** How fast the bow was falling into the water last tick (m/s), and whether it was out of it. */
  bowOut: bool(false),
  slams: u32(0),
});

/** The bow met the water hard. */
export const Slam = defineEvent("Slam", { speed: f32(0) });

export function startBoat(world: World): void {
  must(og.input.defineAction(world, { name: "drive", kind: "axis2", label: "Steer and throttle", actionMap: "gameplay", bindings: [
    { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
    { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
    { control: "pad.leftXY" },
  ] }));

  const geometry = must(og.render.bufferGeometry(world, { positions: new Float32Array(hullPoints(LIFEBOAT)), indices: new Uint32Array(hullIndices(LIFEBOAT)), crease: 0.5, physics: true }));
  const sea = world.find(SEA)!;
  const boat = must(world.spawn({ name: BOAT, position: { x: 0, y: waterAt(world, sea, 0, 0) + 0.2, z: 0 } }));
  must(world.insert(boat, Boat, {}));
  must(world.insert(boat, og.RigidBody, { kind: "dynamic", mass: MASS, centerOfMass: { x: 0, y: -0.45, z: -0.9 }, canSleep: false }));
  must(world.insert(boat, og.Collider, { shape: "convex", mesh: geometry, friction: 0.3, restitution: 0.1 }));
  // Rising or falling through the water at 3 m/s, 45 m² of bottom meets about 200 kN: 14 a second at her draft.
  must(world.insert(boat, og.Buoyancy, { waterDensity: 1025, samples: 7, drag: 14, dragAxes: { x: 0.5, y: 1, z: 0.01 }, angularDrag: 0 }));

  must(world.instantiate(must(og.load.gltf(world, "base/models/lifeboat")), { name: `${BOAT}/body`, parent: boat, position: { x: 0, y: -DRAFT, z: 0 } }));

  // Two floodlights on the wheelhouse roof, and a white lamp over each deck: spray takes the colour of what lights it.
  for (const side of [-1, 1]) {
    const at = { x: side * 1.15, y: 3.35, z: 3.1 };
    const flood = must(world.spawn({ name: `${BOAT}/flood-${side}`, parent: boat, position: at, quaternion: og.transform.lookAt(at, { x: side * 4, y: -0.5, z: 30 }) }));
    must(world.insert(flood, og.SpotLight, { color: { r: 1, g: 0.93, b: 0.82 }, intensity: 3, distance: 160, angle: 0.42, penumbra: 0.6, radius: 0.12, castShadow: side === 1, mobility: "movable" }));
  }
  for (const [name, y, z] of [["deck-lamp", 2.6, -3.4], ["bow-lamp", 3, 4]] as const) {
    const lamp = must(world.spawn({ name: `${BOAT}/${name}`, parent: boat, position: { x: 0, y, z } }));
    must(world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.97, b: 0.92 }, intensity: 0.02, distance: 14, radius: 0.1, mobility: "movable" }));
  }
}

export const Helm = defineSystem(
  "Helm",
  { reads: [...SEA_READS, Pilot, Mission, Survivor, og.Input, og.Velocity, og.RigidBody, og.Collider, og.Buoyancy], writes: [Boat, Slam, og.Transform, og.Vfx, og.Parent], state: "session", value: "playing" },
  (_q, time, world) => {
    if (time.dt === 0) return;
    const e = world.find(BOAT)!;
    const sea = world.find(SEA)!;
    const boat = must(world.get(e, Boat));
    const t = must(world.get(e, og.Transform));
    const velocity = must(world.get(e, og.Velocity));
    const toward = (from: number, to: number, step: number) => from + Math.max(-step, Math.min(step, to - from));

    const point = (p: { x: number; y: number; z: number }) => vec3.add(t.position, vec3.applyQuaternion(p, t.quaternion));
    const ahead = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, t.quaternion);
    const up = vec3.applyQuaternion({ x: 0, y: 1, z: 0 }, t.quaternion);
    const speed = vec3.dot(velocity.linear, ahead);
    const wish = must(world.resource(Pilot)).on ? pilotWish(world, t, speed, velocity.angular.y) : og.input.actionVector(world, "drive");
    const wet = must(world.get(e, og.Buoyancy)).submerged > 0.02 ? 1 : 0;

    const throttle = toward(boat.throttle, wish.y, BOAT_TUNING.throttleRate * time.dt);
    const helm = toward(boat.helm, wish.x, BOAT_TUNING.helmRate * time.dt);

    // The propellers push where they are, as far as they are under: a stern lifted out of a crest races and gives nothing.
    const screw = point(PROPELLER);
    const bite = Math.max(0, Math.min(1, (waterAt(world, sea, screw.x, screw.z) - screw.y) / 0.6));
    const push = throttle * (throttle < 0 ? BOAT_TUNING.astern : 1) * BOAT_TUNING.thrust * bite;
    const swivel = og.transform.fromAxisAngle(up, helm * BOAT_TUNING.steer);
    must(og.physics.applyForce(world, e, vec3.scale(vec3.applyQuaternion(ahead, swivel), push), screw));
    must(og.physics.applyForce(world, e, vec3.scale(ahead, -BOAT_TUNING.resistance * speed * Math.abs(speed) * wet)));

    // The bow's meeting with the water.
    const bow = point(BOW);
    const clear = bow.y - waterAt(world, sea, bow.x, bow.z);
    const fall = -must(og.physics.velocityAtPoint(world, e, bow))!.y;
    let bowOut = boat.bowOut;
    let slams = boat.slams;
    if (clear > 0.35) bowOut = true;
    else if (bowOut && clear < 0) {
      bowOut = false;
      if (fall > 2) {
        slams += 1;
        must(world.emit(Slam, { speed: fall }));
        must(og.vfx.spawn(world, {
          asset: must(og.load.vfx(world, "base/vfx/bow-spray")),
          // On the boat, so that the water it throws leaves the bow with her way on it.
          parent: e, position: BOW,
          scale: Math.min(1.5, 0.6 + fall * 0.11), amount: Math.min(1.4, 0.3 + fall * 0.14), significanceRadius: 6,
        }));
      }
    }
    must(world.set(e, Boat, { throttle, helm, speed, bite, bowOut, slams }));
  },
);

export function boatFacts(world: World) {
  const e = world.find(BOAT);
  if (e === null) return {};
  const boat = must(world.get(e, Boat));
  const t = must(world.get(e, og.Transform));
  const up = vec3.applyQuaternion({ x: 0, y: 1, z: 0 }, t.quaternion);
  return {
    boatX: t.position.x, boatY: t.position.y, boatZ: t.position.z,
    boatSpeed: boat.speed, boatUpright: up.y, slams: boat.slams, bite: boat.bite,
    submerged: must(world.get(e, og.Buoyancy)).submerged,
  };
}

