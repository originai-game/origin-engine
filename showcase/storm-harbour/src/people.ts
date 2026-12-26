// The people: three fishermen afloat with a lamp on each lifejacket, and the
// crewman who goes to the rail on the side they lie and brings them in.
import { defineSystem, math, og, quat, vec3, type Entity, type Vector3, type World } from "@origingame/engine";
import { BOAT } from "./boat.ts";
import { Survivor } from "./mission-state.ts";
import { must } from "./must.ts";
import { SEA, SEA_READS, waterAt } from "./sea.ts";
import { WRECK_AT } from "./wreck.ts";

export const PEOPLE = {
  /** Where they float, from the wreck. */
  adrift: [{ x: -24, z: -34 }, { x: 10, z: -44 }, { x: -34, z: 2 }],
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
    const e = person(world, "fisher", survivorName(i), { position: { x: WRECK_AT.x + at.x, y: 0, z: WRECK_AT.z + at.z } });
    must(world.insert(e, Survivor, { index: i }));
    play(world, e, "Swim_Idle_Loop", 0.9 + i * 0.12);
    const lamp = must(world.spawn({ name: `${survivorName(i)}/lamp`, parent: e, position: { x: 0.12, y: 1.72, z: 0.2 } }));
    must(world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.95, b: 0.85 }, intensity: 0, distance: 18, radius: 0.05, mobility: "movable" }));
  }
  play(world, person(world, "crew", "crew", { parent: world.find(BOAT)!, position: { x: 0, y: PEOPLE.deck, z: PEOPLE.station } }), "Idle_Loop");
}

export const People = defineSystem(
  "People",
  { reads: [...SEA_READS, og.Skeleton], writes: [Survivor, og.Transform, og.Parent, og.PointLight, og.AnimationPlayer], after: ["Helm"] },
  (_q, time, world) => {
    if (time.dt === 0) return;
    const sea = world.find(SEA)!;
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
      must(world.set(world.find(`${survivorName(i)}/lamp`)!, og.PointLight, { intensity: s.state === 2 ? 0 : blink ? 0.5 : 0.01 }));
      if (s.state === 2) continue;
      if (s.state === 0) {
        // The wind sets them slowly down; the hull shoulders them aside; a heaving line draws them to the rail.
        const p = { ...must(world.get(e, og.Transform)).position };
        p.x += 0.1 * time.dt;
        p.z -= 0.22 * time.dt;
        const local = inBoat(p);
        const flat = Math.hypot(local.x, local.z - PEOPLE.station);
        const to = local.x < 0 ? -1 : 1;
        if (flat < 20) {
          if (Math.abs(local.x) < 2.8 && Math.abs(local.z) < 7.4) local.x = to * 2.8;
          if (s.haul > 0) {
            local.x += Math.max(-1, Math.min(1, to * 2.8 - local.x)) * time.dt * 1.4;
            local.z += Math.max(-1, Math.min(1, PEOPLE.station - local.z)) * time.dt * 1.4;
          }
          const w = outOf(local);
          p.x = w.x;
          p.z = w.z;
        }
        // Shoulders out of the water.
        p.y = waterAt(world, sea, p.x, p.z) - 1.38;
        must(world.set(e, og.Transform, { position: p, quaternion: og.transform.fromHeading(math.atan2(hull.position.x - p.x, hull.position.z - p.z)) }));
        if (flat < nearest) {
          nearest = flat;
          side = to;
          hauling = s.haul > 0;
        }
        if (s.haul >= 1) {
          must(world.set(e, Survivor, { state: 1, since: time.elapsed }));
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
