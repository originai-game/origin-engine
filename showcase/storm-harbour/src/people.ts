// The people: three fishermen afloat in lifejackets, a lamp on each, bodies in
// the same water as the boats, and the crewman who goes to the rail on the side they lie and brings them in.
import { defineSystem, math, og, quat, vec3, type Entity, type Vector3, type World } from "@origingame/engine";
import { BOAT } from "./boat.ts";
import { Survivor } from "./mission-state.ts";
import { must } from "./must.ts";
import { SEA, waterAt } from "./sea.ts";
import { WRECK_AT } from "./wreck.ts";

export const PEOPLE = {
  /** Where they float, from the wreck. */
  adrift: [{ x: -26, z: -52 }, { x: -10, z: -46 }, { x: 5, z: -10 }],
  /** Where they sit on the after deck (boat frame), and the crewman's line across it. */
  seats: [{ x: -1.1, z: -1.3 }, { x: 1.1, z: -1.3 }, { x: -1.1, z: -3.4 }],
  deck: 1.13,
  station: -2.3,
  walk: 1.1,
  /** The crew's reach from the boat's middle (m), the most way she may have on (m/s), and how long a haul takes (s). */
  reach: 8,
  way: 3.2,
  haul: 2.6,
  lift: 1.1,
  /** The pull on the heaving line (N), and how hard he turns to face the boat (N·m). */
  line: 420,
  turns: 8,
} as const;

export const survivorName = (i: number) => `survivor-${i}`;

function person(world: World, model: string, name: string, desc: { parent?: Entity; position: Vector3 }): Entity {
  const anim = must(og.load.animation(world, `base/models/${model}`));
  const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${model}`)), { name, ...desc }));
  must(world.insert(e, og.Skeleton, { asset: anim.skeleton }));
  must(world.insert(e, og.AnimationPlayer, { fade: 0.3 }));
  return e;
}

function play(world: World, e: Entity, name: string, speed = 1): void {
  const target = must(world.get(e, og.Skeleton)).asset;
  const { clip } = must(og.anim.libraryClip(world, { id: `base/anim/quaternius-ual/ual1-in-place#${name}`, target }));
  if (must(world.get(e, og.AnimationPlayer)).clip !== clip) must(world.set(e, og.AnimationPlayer, { clip, speed }));
}

export function startPeople(world: World): void {
  for (const [i, at] of PEOPLE.adrift.entries()) {
    const e = person(world, "fisher", survivorName(i), { position: { x: WRECK_AT.x + at.x, y: waterAt(world, world.find(SEA)!, WRECK_AT.x + at.x, WRECK_AT.z + at.z) - 1.38, z: WRECK_AT.z + at.z } });
    // His jacket holds him upright, shoulders out: four fifths of him under, his weight below the middle.
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 85, centerOfMass: { x: 0, y: -0.35, z: 0 }, canSleep: false }));
    must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.25, height: 1.2, offset: { x: 0, y: 0.9, z: 0 }, friction: 0.1 }));
    must(world.insert(e, og.Velocity, {}));
    must(world.insert(e, og.Buoyancy, { waterDensity: 357, samples: 3, drag: 4, angularDrag: 2 }));
    must(world.insert(e, Survivor, { index: i }));
    play(world, e, "Swim_Idle_Loop", 0.9 + i * 0.12);
    const lamp = must(world.spawn({ name: `${survivorName(i)}/lamp`, parent: e, position: { x: 0.12, y: 1.72, z: 0.2 } }));
    must(world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.95, b: 0.85 }, intensity: 0, distance: 18, radius: 0.05, mobility: "movable" }));
  }
  play(world, person(world, "crew", "crew", { parent: world.find(BOAT)!, position: { x: 0, y: PEOPLE.deck, z: PEOPLE.station } }), "Idle_Loop");
}

export const People = defineSystem(
  "People",
  { reads: [og.Skeleton], writes: [Survivor, og.Transform, og.Velocity, og.RigidBody, og.Collider, og.Buoyancy, og.Parent, og.PointLight, og.AnimationPlayer], after: ["Helm"] },
  (_q, time, world) => {
    if (time.dt === 0) return;
    const boat = world.find(BOAT)!;
    const hull = must(world.get(boat, og.Transform));
    const into = quat.invert(hull.quaternion);
    const inBoat = (p: Vector3) => vec3.applyQuaternion(vec3.sub(p, hull.position), into);
    const outOf = (p: Vector3) => vec3.add(hull.position, vec3.applyQuaternion(p, hull.quaternion));

    // Who the crewman goes to: the nearest in the water, once she is close.
    let side = 0;
    let nearest = 16;
    let hauling = false;
    for (let i = 0; i < PEOPLE.adrift.length; i++) {
      const e = world.find(survivorName(i))!;
      const s = must(world.get(e, Survivor));
      const blink = (time.elapsed + i * 0.7) % 1.6 < 0.22;
      must(world.set(world.find(`${survivorName(i)}/lamp`)!, og.PointLight, { intensity: s.state === 2 ? 0 : blink ? 0.05 : 0.002 }));
      if (s.state === 2) continue;
      if (s.state === 0) {
        const { position, quaternion } = must(world.get(e, og.Transform));
        const local = inBoat(position);
        const flat = Math.hypot(local.x, local.z - PEOPLE.station);
        const to = local.x < 0 ? -1 : 1;
        if (s.haul > 0) {
          // The line draws him to the rail.
          const way = vec3.sub(outOf({ x: to * 2.6, y: local.y, z: PEOPLE.station }), position);
          must(og.physics.applyForce(world, e, vec3.scale(way, PEOPLE.line / Math.max(1, vec3.length(way)))));
        }
        const facing = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, quaternion);
        const x = hull.position.x - position.x, z = hull.position.z - position.z;
        must(og.physics.applyTorque(world, e, { x: 0, y: PEOPLE.turns * (facing.z * x - facing.x * z) / Math.max(1, Math.hypot(x, z)), z: 0 }));
        if (flat < nearest) {
          nearest = flat;
          side = to;
          hauling = s.haul > 0;
        }
        if (s.haul >= 1) {
          must(world.set(e, Survivor, { state: 1, since: time.elapsed }));
          for (const part of [og.Buoyancy, og.Collider, og.RigidBody, og.Velocity]) must(world.remove(e, part));
          play(world, e, "Jump_Loop", 0.6);
        }
      } else {
        // Over the rail in an arc, then down on the deck, aboard for good.
        const k = Math.min(1, (time.elapsed - s.since) / PEOPLE.lift);
        const seat = PEOPLE.seats[i]!;
        const from = seat.x < 0 ? -2.8 : 2.8;
        if (k < 1) {
          const at = { x: from + (seat.x - from) * k, y: -1 + (PEOPLE.deck + 1) * k + 0.9 * math.sin(k * Math.PI), z: PEOPLE.station + (seat.z - PEOPLE.station) * k };
          must(world.set(e, og.Transform, { position: outOf(at), quaternion: hull.quaternion }));
        } else {
          must(world.set(e, Survivor, { state: 2 }));
          must(world.insert(e, og.Parent, { entity: boat }));
          must(world.set(e, og.Transform, { position: { x: seat.x, y: PEOPLE.deck, z: seat.z }, quaternion: og.transform.fromHeading(seat.x < 0 ? Math.PI / 2 : -Math.PI / 2) }));
          play(world, e, "Crouch_Idle_Loop");
        }
        side = seat.x < 0 ? -1 : 1;
        hauling = true;
        nearest = 0;
      }
    }

    const crew = world.find("crew")!;
    const x = must(world.get(crew, og.Transform)).position.x;
    const want = side * 1.35;
    const walking = Math.abs(want - x) > 0.03;
    const step = Math.max(-PEOPLE.walk * time.dt, Math.min(PEOPLE.walk * time.dt, want - x));
    const face = (walking ? Math.sign(want - x) : side) * Math.PI / 2;
    must(world.set(crew, og.Transform, { position: { x: x + step, y: PEOPLE.deck, z: PEOPLE.station }, quaternion: og.transform.fromHeading(face) }));
    play(world, crew, walking ? "Walk_Loop" : hauling ? "Push_Loop" : "Idle_Loop");
  },
);
