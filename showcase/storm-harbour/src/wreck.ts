// The Morning Star, going down six hundred metres out: a second real hull on
// the same sea, listing, held near her place by a sea anchor, and under a
// distress flare. Once her crew are off she fills and sinks.
import { defineSystem, math, og, type World } from "@origingame/engine";
import { TRAWLER, TRAWLER_DRAFT, hullIndices, hullPoints } from "../lib/hull.ts";
import { Mission } from "./mission-state.ts";
import { must } from "./must.ts";
import { SEA, SEA_READS, waterAt } from "./sea.ts";

export const WRECK = "wreck";
/** Where she lies, and how she heads. */
export const WRECK_AT = { x: 70, z: 610, heading: 1.1 } as const;
export const WRECK_TUNING = {
  mass: 120000,
  /** Taken on a second once she founders (kg/s), until she is this heavy. */
  floods: 6000,
  founders: 320000,
  /** The flare burns this long, falling from this height, and another follows. */
  flare: { every: 46, burns: 38, high: 105, falls: 1.9 },
} as const;

export function startWreck(world: World): void {
  const sea = world.find(SEA)!;
  const geometry = must(og.render.bufferGeometry(world, { positions: new Float32Array(hullPoints(TRAWLER)), indices: new Uint32Array(hullIndices(TRAWLER)), crease: 0.5, physics: true }));
  const e = must(world.spawn({ name: WRECK, position: { x: WRECK_AT.x, y: waterAt(world, sea, WRECK_AT.x, WRECK_AT.z), z: WRECK_AT.z }, quaternion: og.transform.fromHeading(WRECK_AT.heading) }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: WRECK_TUNING.mass, centerOfMass: { x: 0.55, y: -0.2, z: -1.1 }, canSleep: false }));
  must(world.insert(e, og.Collider, { shape: "convex", mesh: geometry, friction: 0.4, restitution: 0.05 }));
  must(world.insert(e, og.Velocity, {}));
  must(world.insert(e, og.Buoyancy, { waterDensity: 1025, samples: 5, drag: 3, angularDrag: 0.6 }));
  must(world.instantiate(must(og.load.gltf(world, "base/models/trawler")), { name: `${WRECK}/body`, parent: e, position: { x: 0, y: -TRAWLER_DRAFT, z: 0 } }));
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
  { reads: [...SEA_READS, Mission, og.Velocity], writes: [og.RigidBody, og.Transform, og.PointLight, og.ParticleSystem] },
  (_q, time, world) => {
    if (time.dt === 0) return;
    const e = world.find(WRECK)!;
    const t = must(world.get(e, og.Transform));
    const body = must(world.get(e, og.RigidBody));
    const v = must(world.get(e, og.Velocity)).linear;
    // The sea anchor: it lets her ride and brings her back.
    must(og.physics.applyForce(world, e, { x: body.mass * ((WRECK_AT.x - t.position.x) * 0.04 - v.x * 0.25), y: 0, z: body.mass * ((WRECK_AT.z - t.position.z) * 0.04 - v.z * 0.25) }));
    const mission = must(world.resource(Mission));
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
