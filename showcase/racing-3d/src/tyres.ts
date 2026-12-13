// What the tyres leave while the rear slides: smoke (og.ParticleSystem) from
// both rear wheels and skid marks, a ring of og.Decal reused oldest first.
import { defineComponent, defineResource, defineSystem, og, quat, u32, type World } from "@origingame/engine";
import { Drive } from "./car.ts";
import { must, named } from "./must.ts";

/** Skid marks kept at once: the oldest is reused. */
const MARKS = 24;

/** How many marks were laid and for how many ticks the rear smoked. */
export const Tyres = defineResource("Tyres", { marks: u32(), smoking: u32() });
/** A skid mark's place in the ring. */
const Mark = defineComponent("Mark", { slot: u32() });

/** The rear slides: sideways slip past 0.15 above 10 km/h. */
function sliding(world: World): boolean {
  const d = must(world.resource(Drive));
  return Math.abs(d.slip) > 0.15 && d.kmh > 10;
}

export function startTyres(world: World): void {
  const car = named(world, "car");
  const smoke = must(og.load.emitter(world, "base/vfx/cinematic-realism/emitters/tire-smoke"));
  for (const side of [-1, 1]) {
    const e = must(world.spawn({ name: `smoke-${side < 0 ? "l" : "r"}`, parent: car, position: { x: side * 0.85, y: -0.25, z: -1.3 } }));
    // An empty emission interval until a slide starts; stopTick 0 means continuous.
    must(world.insert(e, og.ParticleSystem, { emitter: smoke, seed: side < 0 ? 11 : 12, startTick: 1, stopTick: 1 }));
  }
  for (let i = 0; i < MARKS; i++) {
    const e = must(world.spawn({ name: `mark-${i}`, position: { x: 0, y: -60, z: 0 }, scale: { x: 0.3, y: 1.2, z: 1 } }));
    must(world.insert(e, og.Decal, { color: { r: 0.05, g: 0.05, b: 0.05 }, opacity: 0, angleFade: 80 }));
    must(world.insert(e, Mark, { slot: i }));
  }
}

/** Smoke while the rear slides. */
export const Smoke = defineSystem("Smoke", { reads: [Drive], writes: [Tyres, og.ParticleSystem], after: ["Ground"] }, (_q, time, world) => {
  const on = sliding(world);
  for (const name of ["smoke-l", "smoke-r"]) {
    const e = named(world, name);
    const ps = must(world.get(e, og.ParticleSystem));
    const emitting = ps.stopTick === 0;
    if (on && !emitting) must(world.set(e, og.ParticleSystem, { startTick: time.tick, stopTick: 0 }));
    if (!on && emitting) must(world.set(e, og.ParticleSystem, { stopTick: time.tick }));
  }
  if (on) {
    must(world.resource(Tyres)).smoking += 1;
    og.assert.reachable("the rear slides");
  }
});

/** A skid mark every sixth tick of a slide, under the car's rear, along its heading (a query of the ring's decals). */
export const SkidMarks = defineSystem("SkidMarks", { reads: [Drive], writes: [Tyres, Mark, og.Decal, og.Transform], after: ["Smoke"] }, (q, time, world) => {
  if (!sliding(world) || time.tick % 6 !== 0) return;
  const car = named(world, "car");
  const t = must(world.get(car, og.Transform));
  const tyres = must(world.resource(Tyres));
  const slot = tyres.marks % MARKS;
  tyres.marks += 1;
  const at = must(og.transform.localToWorld(world, car, { x: 0, y: -0.3, z: -1.3 }));
  // The decal projects along its local -z: turned to face down, its length along the car.
  const down = quat.multiply(t.quaternion, og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2));
  for (const arch of q.archetypes()) {
    const m = arch.column(Mark).slot;
    const p = arch.column(og.Transform).position;
    const r = arch.column(og.Transform).quaternion;
    const decal = arch.column(og.Decal).opacity;
    for (let i = 0; i < arch.count; i++) {
      if (m[i] !== slot) continue;
      p.set([at.x, at.y, at.z], i * 3);
      r.set([down.x, down.y, down.z, down.w], i * 4);
      decal[i] = 0.8;
    }
  }
});

export function tyreFacts(world: World) {
  const tyres = must(world.resource(Tyres));
  return { marks: tyres.marks, smoking: tyres.smoking };
}
