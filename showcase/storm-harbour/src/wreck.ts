// The Morning Star, going down six hundred metres out: a second real hull on
// the same sea, listing, held near her place by a sea anchor, and under a
// distress flare. She lists under the loaded container on her foredeck. As the
// lifeboat comes under her side a sea parts its lashings: it slides off down her
// deck, she rolls back up, and the water it heaves aside carries men and boat.
// Once her crew are off she fills and sinks.
import { defineSystem, math, og, quat, vec3, type World } from "@origingame/engine";
import { TRAWLER, TRAWLER_DRAFT, hullIndices, hullPoints } from "../lib/hull.ts";
import { BOAT } from "./boat.ts";
import { Mission } from "./mission-state.ts";
import { must } from "./must.ts";
import { DOWNWIND, SEA, SEA_READS, waterAt } from "./sea.ts";

export const WRECK = "wreck";
/** Where she lies, and how she heads. */
export const WRECK_AT = { x: 70, z: 610, heading: 1.1 } as const;
export const WRECK_TUNING = {
  /** Without the container (kg), and where that weight lies: low, aft and a little to starboard. */
  mass: 98000,
  middle: { x: 0.2, y: -0.96, z: -1.6 },
  /** Taken on a second once she founders (kg/s), until she is this heavy. */
  floods: 6000,
  founders: 320000,
  /**
   * The lashings part once the lifeboat is this near (m), to a sea that stands this far above her while it is still
   * this far behind the wreck: it has the wreck up on its face, in the lifeboat's sight, as the container comes down.
   */
  parts: 28,
  sea: { above: 2.5, behind: 20 },
  /** The flare burns this long, falling from this height, and another follows. */
  flare: { every: 46, burns: 38, high: 105, falls: 1.9 },
} as const;

/** A loaded 20-foot container, across the hatch and the step of the foredeck (her frame): 22 t in 38 m³, so it floats deep. */
const CONTAINER = { at: { x: 0.6, y: 3.23, z: 3 }, pitch: -0.096, size: { x: 2.44, y: 2.59, z: 6.06 }, mass: 22000 } as const;
export const CARGO = `${WRECK}/container`;

/** Her hull in the lengths between its bends: the sheer dips amidships, which one convex shape would fill in. */
const LENGTHS = [TRAWLER.slice(0, 3), TRAWLER.slice(2, 4), TRAWLER.slice(3)];

export function startWreck(world: World): void {
  const sea = world.find(SEA)!;
  const e = must(world.spawn({ name: WRECK, position: { x: WRECK_AT.x, y: waterAt(world, sea, WRECK_AT.x, WRECK_AT.z), z: WRECK_AT.z }, quaternion: og.transform.fromHeading(WRECK_AT.heading) }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: WRECK_TUNING.mass, centerOfMass: WRECK_TUNING.middle, canSleep: false }));
  for (const stations of LENGTHS) {
    const mesh = must(og.render.bufferGeometry(world, { positions: new Float32Array(hullPoints(stations)), indices: new Uint32Array(hullIndices(stations)), crease: 0.5, physics: true }));
    must(world.insert(must(world.spawn({ parent: e })), og.Collider, { shape: "convex", mesh, friction: 0.4, restitution: 0.05 }));
  }
  must(world.insert(e, og.Velocity, {}));
  must(world.insert(e, og.Buoyancy, { waterDensity: 1025, samples: 5, drag: 3, angularDrag: 0.6 }));
  must(world.instantiate(must(og.load.gltf(world, "base/models/trawler")), { name: `${WRECK}/body`, parent: e, position: { x: 0, y: -TRAWLER_DRAFT, z: 0 } }));
  const deck = must(world.get(e, og.Transform));
  const box = must(world.instantiate(must(og.load.gltf(world, "base/models/container")), {
    name: CARGO,
    position: vec3.add(deck.position, vec3.applyQuaternion(CONTAINER.at, deck.quaternion)),
    quaternion: quat.multiply(deck.quaternion, og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, CONTAINER.pitch)),
  }));
  must(world.insert(box, og.RigidBody, { kind: "dynamic", mass: CONTAINER.mass, canSleep: false }));
  // Steel on a streaming deck.
  must(world.insert(box, og.Collider, { shape: "box", size: CONTAINER.size, friction: 0.08, frictionCombine: "min", restitution: 0.05 }));
  must(world.insert(box, og.Velocity, {}));
  must(world.insert(box, og.Buoyancy, { waterDensity: 1025, samples: 5, drag: 2, angularDrag: 0.4 }));
  // Its lashings.
  must(world.insert(box, og.Joint, { kind: "fixed", other: e, otherAnchor: CONTAINER.at }));
  const lamp = must(world.spawn({ name: `${WRECK}/lamp`, parent: e, position: { x: 0, y: 3.2, z: 1.6 } }));
  must(world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.72, b: 0.4 }, intensity: 0.05, distance: 26, radius: 0.1, mobility: "movable" }));

  const flare = must(world.spawn({ name: "flare", position: { x: WRECK_AT.x, y: -100, z: WRECK_AT.z } }));
  must(world.insert(flare, og.ParticleSystem, { emitter: must(og.load.emitter(world, "base/fx/flare")), emission: 0 }));
  const smoke = must(world.spawn({ name: "flare/smoke", parent: flare }));
  must(world.insert(smoke, og.ParticleSystem, { emitter: must(og.load.emitter(world, "base/fx/flare-smoke")), seed: 1, emission: 0 }));
  must(world.insert(flare, og.PointLight, { color: { r: 1, g: 0.16, b: 0.08 }, intensity: 0, distance: 400, radius: 0.4, mobility: "movable" }));
}

export const Wreck = defineSystem(
  "Wreck",
  { reads: [...SEA_READS, og.Velocity], writes: [Mission, og.RigidBody, og.Joint, og.Transform, og.PointLight, og.ParticleSystem] },
  (_q, time, world) => {
    if (time.dt === 0) return;
    const e = world.find(WRECK)!;
    const t = must(world.get(e, og.Transform));
    const body = must(world.get(e, og.RigidBody));
    const v = must(world.get(e, og.Velocity)).linear;
    // The sea anchor: it lets her ride and brings her back.
    must(og.physics.applyForce(world, e, { x: body.mass * ((WRECK_AT.x - t.position.x) * 0.04 - v.x * 0.25), y: 0, z: body.mass * ((WRECK_AT.z - t.position.z) * 0.04 - v.z * 0.25) }));
    const mission = must(world.resource(Mission));
    const sea = world.find(SEA)!;
    const boat = must(world.get(world.find(BOAT)!, og.Transform)).position;
    const off = vec3.sub(boat, t.position);
    const { above, behind } = WRECK_TUNING.sea;
    if (!mission.unlashed && mission.phase === "rescue" && Math.hypot(off.x, off.z) < WRECK_TUNING.parts &&
        waterAt(world, sea, t.position.x - DOWNWIND.x * behind, t.position.z - DOWNWIND.z * behind) - waterAt(world, sea, boat.x, boat.z) > above) {
      mission.unlashed = true;
      must(world.remove(world.find(CARGO)!, og.Joint));
    }
    if (mission.founders && body.mass < WRECK_TUNING.founders) must(world.set(e, og.RigidBody, { mass: body.mass + WRECK_TUNING.floods * time.dt }));

    const { every, burns, high, falls } = WRECK_TUNING.flare;
    const age = time.elapsed % every;
    const lit = age < burns && !mission.founders;
    const flicker = 0.85 + 0.15 * math.sin(time.elapsed * 23) * math.sin(time.elapsed * 9.1);
    must(world.set(world.find("flare")!, og.Transform, { position: { x: WRECK_AT.x + 12 - age * 0.7, y: lit ? high - age * falls : -100, z: WRECK_AT.z - age * 1.1 } }));
    for (const name of ["flare", "flare/smoke"]) must(world.set(world.find(name)!, og.ParticleSystem, { emission: lit ? 1 : 0 }));
    must(world.set(world.find("flare")!, og.PointLight, { intensity: lit ? 22 * flicker * Math.min(1, age * 2, (burns - age) * 0.5) : 0 }));
  },
);
