// What the tyres leave while the rear slides: smoke (og.ParticleSystem) from
// both rear wheels and skid marks, a ring of og.Decal reused oldest first.
import { defineResource, defineSystem, f32, og, u32, vec3, type World } from "@origingame/engine";
import { Drive } from "./car.ts";
import { must, named } from "./must.ts";

/** Skid marks kept at once: the oldest is reused. */
const MARKS = 48;

/** How many marks were laid and for how many ticks the rear smoked. */
export const Tyres = defineResource("Tyres", { marks: u32(), smoking: u32(), scrub: f32(), lateral: f32() });

export function startTyres(world: World): void {
  const smoke = must(og.load.emitter(world, "base/vfx/cinematic-realism/emitters/tire-smoke"));
  for (const side of [-1, 1]) {
    const e = must(world.spawn({ name: `smoke-${side < 0 ? "l" : "r"}` }));
    // An empty emission interval until a slide starts; stopTick 0 means continuous.
    must(world.insert(e, og.ParticleSystem, { emitter: smoke, seed: side < 0 ? 11 : 12, startTick: 1, stopTick: 1 }));
  }
  for (let i = 0; i < MARKS; i++) {
    const e = must(world.spawn({ name: `mark-${i}`, position: { x: 0, y: -60, z: 0 }, scale: { x: 0.3, y: 1.2, z: 1 } }));
    must(world.insert(e, og.Decal, { color: { r: 0.05, g: 0.05, b: 0.05 }, opacity: 0, angleFade: 80 }));
  }
}

/** Each rear contact drives its own smoke and a strip between successive road samples. */
export const TyreContacts = defineSystem("TyreContacts", { reads: [Drive, og.Vehicle], writes: [Tyres, og.ParticleSystem, og.Transform, og.Decal], after: ["Ground"] }, (_q, time, world) => {
  const tyres = must(world.resource(Tyres));
  tyres.scrub = 0;
  tyres.lateral = 0;
  const wheels = must(world.resource(Drive)).kmh > 10 ? must(og.physics.vehicleWheels(world, named(world, "car"))) : [];
  for (const [index, name] of [[2, "smoke-l"], [3, "smoke-r"]] as const) {
    const e = named(world, name);
    const emitting = must(world.get(e, og.ParticleSystem)).stopTick === 0;
    const wheel = wheels[index];
    // Combined slip includes the driven wheels spinning up on a straight.
    if (!wheel?.contact || Math.abs(wheel.sideSpeed) < (emitting ? 0.5 : 1) || wheel.slip <= 0.15) {
      if (emitting) must(world.set(e, og.ParticleSystem, { stopTick: time.tick }));
      continue;
    }
    tyres.scrub = Math.max(tyres.scrub, wheel.slip);
    tyres.lateral = Math.max(tyres.lateral, Math.abs(wheel.sideSpeed));
    const at = wheel.contactPoint;
    const previous = must(world.get(e, og.Transform)).position;
    const distance = vec3.distance(previous, at);
    // Never draw across a hop, reset or teleport. Short steps accumulate at low speed.
    if (emitting && distance < 0.55) continue;
    if (!emitting) must(world.set(e, og.ParticleSystem, { startTick: time.tick, stopTick: 0 }));
    else if (distance < 2) {
      const mark = named(world, `mark-${tyres.marks % MARKS}`);
      must(world.set(mark, og.Transform, {
        position: vec3.lerp(previous, at, 0.5),
        quaternion: og.transform.lookAt(wheel.contactNormal, { x: 0, y: 0, z: 0 }, vec3.sub(at, previous)),
        scale: { x: 0.26, y: distance + 0.04, z: 0.3 },
      }));
      must(world.set(mark, og.Decal, { opacity: Math.min(0.85, wheel.slip) }));
      tyres.marks++;
    }
    must(world.set(e, og.Transform, { position: at }));
  }
  if (tyres.scrub > 0) {
    tyres.smoking += 1;
    og.assert.reachable("the rear slides");
  }
});

export function tyreFacts(world: World) {
  const tyres = must(world.resource(Tyres));
  return { marks: tyres.marks, smoking: tyres.smoking };
}
