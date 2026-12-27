// The Morning Star, going down six hundred metres out: a second real hull on
// the same sea, listing, held near her place by a sea anchor, and under a
// distress flare. As the lifeboat comes under her side a sea takes her mast and
// deck cargo: they fall in between the two, and the water they part rocks both.
// Once her crew are off she fills and sinks.
import { defineSystem, math, og, vec3, type Entity, type Vector3, type World } from "@origingame/engine";
import { TRAWLER, TRAWLER_DRAFT, hullIndices, hullPoints } from "../lib/hull.ts";
import { BOAT } from "./boat.ts";
import { Mission } from "./mission-state.ts";
import { must } from "./must.ts";
import { DOWNWIND, SEA, SEA_READS, waterAt } from "./sea.ts";

export const WRECK = "wreck";
/** Where she lies, and how she heads. */
export const WRECK_AT = { x: 70, z: 610, heading: 1.1 } as const;
export const WRECK_TUNING = {
  mass: 120000,
  /** Taken on a second once she founders (kg/s), until she is this heavy. */
  floods: 6000,
  founders: 320000,
  /**
   * The mast goes once the lifeboat is this near (m), to a sea that stands this far above her while it is still
   * this far behind the wreck: it has the wreck up on its face, in the lifeboat's sight, as the mast comes down.
   */
  dismasts: 44,
  sea: { above: 3.2, behind: 20 },
  /** The flare burns this long, falling from this height, and another follows. */
  flare: { every: 46, burns: 38, high: 105, falls: 1.9 },
} as const;

/** What stands on her deck until then (her frame), its weight (kg), and how the sea throws it: out over the rail, up, and over. */
const MAST = { at: { x: 0, y: 2.15, z: 3.1 }, mass: 1350, samples: 4, out: 3.6, up: 0.5, over: 1.1 } as const;
const DRUMS = { at: [{ x: -0.7, y: 2.05, z: 0.3 }, { x: 0.05, y: 2.05, z: 0.4 }, { x: 0.75, y: 2.05, z: 0.2 }, { x: -0.3, y: 2.05, z: 1.1 }, { x: 0.5, y: 2.05, z: 1.05 }], mass: 165, samples: 3, out: 5.5, up: 3, over: 3 } as const;

export function startWreck(world: World): void {
  const sea = world.find(SEA)!;
  const geometry = must(og.render.bufferGeometry(world, { positions: new Float32Array(hullPoints(TRAWLER)), indices: new Uint32Array(hullIndices(TRAWLER)), crease: 0.5, physics: true }));
  const e = must(world.spawn({ name: WRECK, position: { x: WRECK_AT.x, y: waterAt(world, sea, WRECK_AT.x, WRECK_AT.z), z: WRECK_AT.z }, quaternion: og.transform.fromHeading(WRECK_AT.heading) }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: WRECK_TUNING.mass, centerOfMass: { x: 0.55, y: -0.2, z: -1.1 }, canSleep: false }));
  must(world.insert(e, og.Collider, { shape: "convex", mesh: geometry, friction: 0.4, restitution: 0.05 }));
  must(world.insert(e, og.Velocity, {}));
  must(world.insert(e, og.Buoyancy, { waterDensity: 1025, samples: 5, drag: 3, angularDrag: 0.6 }));
  must(world.instantiate(must(og.load.gltf(world, "base/models/trawler")), { name: `${WRECK}/body`, parent: e, position: { x: 0, y: -TRAWLER_DRAFT, z: 0 } }));
  must(world.instantiate(must(og.load.gltf(world, "base/models/mast")), { name: `${WRECK}/mast`, parent: e, position: MAST.at }));
  for (const [i, position] of DRUMS.at.entries()) must(world.instantiate(must(og.load.gltf(world, "base/models/drum")), { name: `${WRECK}/drum-${i}`, parent: e, position }));
  const lamp = must(world.spawn({ name: `${WRECK}/lamp`, parent: e, position: { x: 0, y: 3.2, z: 1.6 } }));
  must(world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.72, b: 0.4 }, intensity: 0.05, distance: 26, radius: 0.1, mobility: "movable" }));

  const flare = must(world.spawn({ name: "flare", position: { x: WRECK_AT.x, y: -100, z: WRECK_AT.z } }));
  must(world.insert(flare, og.ParticleSystem, { emitter: must(og.load.emitter(world, "base/fx/flare")), emission: 0 }));
  const smoke = must(world.spawn({ name: "flare/smoke", parent: flare }));
  must(world.insert(smoke, og.ParticleSystem, { emitter: must(og.load.emitter(world, "base/fx/flare-smoke")), seed: 1, emission: 0 }));
  must(world.insert(flare, og.PointLight, { color: { r: 1, g: 0.16, b: 0.08 }, intensity: 0, distance: 400, radius: 0.4, mobility: "movable" }));
}

/** Lets `name` go from her deck, thrown to `side` of her (1: her own +x), afloat from then on. */
function carryAway(world: World, wreck: Entity, name: string, side: number, at: Vector3, how: { mass: number; samples: number; out: number; up: number; over: number }): Entity {
  const e = world.find(name)!;
  const t = must(world.get(wreck, og.Transform));
  const turn = (v: Vector3) => vec3.applyQuaternion(v, t.quaternion);
  must(world.remove(e, og.Parent));
  must(world.set(e, og.Transform, { position: vec3.add(t.position, turn(at)), quaternion: t.quaternion }));
  must(world.insert(e, og.Velocity, {
    linear: vec3.add(must(world.get(wreck, og.Velocity)).linear, turn({ x: side * how.out, y: how.up, z: 0 })),
    angular: turn({ x: 0, y: 0, z: -side * how.over }),
  }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: how.mass, canSleep: false }));
  must(world.insert(e, og.Buoyancy, { waterDensity: 1025, samples: how.samples, drag: 3, angularDrag: 0.5 }));
  return e;
}

function dismast(world: World, wreck: Entity, side: number): void {
  const mast = carryAway(world, wreck, `${WRECK}/mast`, side, MAST.at, MAST);
  must(world.insert(mast, og.Collider, { shape: "cylinder", radius: 0.3, height: 3.7, offset: { x: 0, y: 1.87, z: 0 }, friction: 0.4 }));
  const foot = { x: 0, y: 0.65, z: 0.35 }, tip = { x: 0, y: 2.75, z: 3.6 };
  const boom = must(world.spawn({ name: `${WRECK}/boom`, parent: mast, position: vec3.scale(vec3.add(foot, tip), 0.5), quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, math.atan2(tip.z - foot.z, tip.y - foot.y)) }));
  must(world.insert(boom, og.Collider, { shape: "cylinder", radius: 0.17, height: 3.87, friction: 0.4 }));
  for (const [i, at] of DRUMS.at.entries()) {
    const drum = carryAway(world, wreck, `${WRECK}/drum-${i}`, side, at, { ...DRUMS, out: DRUMS.out + i * 0.5, over: DRUMS.over - i });
    must(world.insert(drum, og.Collider, { shape: "cylinder", radius: 0.3, height: 0.88, friction: 0.4, restitution: 0.2 }));
  }
}

export const Wreck = defineSystem(
  "Wreck",
  { reads: SEA_READS, writes: [Mission, og.RigidBody, og.Collider, og.Buoyancy, og.Velocity, og.Parent, og.Transform, og.PointLight, og.ParticleSystem] },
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
    if (!mission.dismasted && mission.phase === "rescue" && Math.hypot(off.x, off.z) < WRECK_TUNING.dismasts &&
        waterAt(world, sea, t.position.x - DOWNWIND.x * behind, t.position.z - DOWNWIND.z * behind) - waterAt(world, sea, boat.x, boat.z) > above) {
      mission.dismasted = true;
      dismast(world, e, vec3.dot(off, vec3.applyQuaternion({ x: 1, y: 0, z: 0 }, t.quaternion)) < 0 ? -1 : 1);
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
