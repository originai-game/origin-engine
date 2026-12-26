// What the wheels throw: dust while the ground is dry, clods once it is
// soaked, water in the ford.
import { defineSystem, og, type World } from "@origingame/engine";
import { Surface } from "./ground.ts";
import { must } from "./must.ts";
import { Ride, WHEELS } from "./truck.ts";

const KINDS = ["dust", "mud", "spray"] as const;

export function startEffects(world: World): void {
  for (const kind of KINDS) {
    const emitter = must(og.load.emitter(world, `base/fx/${kind}`));
    WHEELS.forEach((name, i) => {
      const e = must(world.spawn({ name: `fx/${kind}/${name}` }));
      must(world.insert(e, og.ParticleSystem, { emitter, seed: i + 1, emission: 0 }));
    });
  }
}

export const WheelEffects = defineSystem(
  "WheelEffects",
  { reads: [og.Vehicle, og.Water, og.TerrainWater, og.Terrain, og.WeatherState, Ride], writes: [og.Transform, og.ParticleSystem], after: ["Driving"] },
  (_q, _t, world) => {
    const truck = world.find("truck")!, wheels = og.physics.vehicleWheels(world, truck);
    if (!wheels.ok) return;
    const ride = must(world.resource(Ride)), wet = must(world.resource(og.WeatherState)).wetness, speed = Math.abs(must(world.get(truck, og.Vehicle)).speed);
    const loose = ride.surface === Surface.Rock ? 0.15 : ride.surface === Surface.Grass ? 0.35 : 1;
    wheels.value.forEach((w, i) => {
      const water = og.physics.water(world, { x: w.position.x, y: w.position.y - 0.38, z: w.position.z });
      const depth = water.ok && water.value ? water.value.depth : 0;
      const effort = Math.min(1, speed / 16 + w.slip * 0.6) * (i < 2 ? 0.45 : 1);
      const amounts = { dust: w.contact && depth === 0 ? effort * loose * Math.max(0, 1 - wet * 2.2) : 0, mud: w.contact && depth === 0 ? effort * loose * Math.max(0, wet * 1.4 - 0.4) : 0, spray: depth > 0.04 && speed > 1.5 ? Math.min(1, speed / 9) : 0 };
      const foot = { x: w.position.x, y: w.position.y - 0.33 + (depth > 0 ? depth : 0), z: w.position.z };
      for (const kind of KINDS) {
        const e = world.find(`fx/${kind}/${WHEELS[i]!}`)!;
        must(world.set(e, og.Transform, { position: foot }));
        must(world.set(e, og.ParticleSystem, { emission: amounts[kind] }));
      }
    });
    if (ride.depth > 0.1) og.assert.reachable("the truck fords the river");
  },
);
