// What the wheels throw off the ground: dust and stones while it is dry, clods
// and brown water once it is soaked. Clear water throws its own spray.
import { defineSystem, og, quat, type World } from "@origingame/engine";
import { Surface } from "./ground.ts";
import { must } from "./must.ts";
import { Ride, WHEELS } from "./car.ts";
import { STAGE } from "../lib/stage.ts";
import { Rally } from "./rally.ts";

const KINDS = ["dust", "stones", "mud", "slurry", "snow", "lumps"] as const;
/** Turns an emitter's way, +Y, up and back from the wheel. */
const BACK = quat.fromEuler({ x: -0.95, y: 0, z: 0 });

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
  { reads: [og.Vehicle, og.Water, og.Lake, og.River, og.Terrain, og.WeatherState, Rally], writes: [Ride, og.Transform, og.ParticleSystem], phase: "late" },
  (_q, time, world) => {
    const car = world.find("car")!, wheels = og.physics.vehicleWheels(world, car);
    if (!wheels.ok) return;
    const ride = must(world.resource(Ride)), wet = Math.max(must(world.resource(og.WeatherState)).wetness, ride.surface === Surface.Mud ? 1 : 0), speed = Math.abs(must(world.get(car, og.Vehicle)).speed);
    // Short of the snow, slush is only the mud the wheels have dragged out of it.
    const dragged = ride.surface === Surface.Slush && must(world.resource(Rally)).along < STAGE.along.slush[0]!;
    const loose = ride.surface === Surface.Rock ? 0.15 : ride.surface === Surface.Grass ? 0.35 : 1;
    const thrown = quat.multiply(must(world.get(car, og.Transform)).quaternion, BACK);
    // Tyres out of the water lay the dust for as long as they drip.
    ride.damp = Math.max(0, ride.damp - time.dt / 3);
    // What they had raised before it hangs on no longer than a second: the spray beats it down.
    ride.haze = Math.max(0, Math.min(1, ride.haze + (ride.damp > 0.4 ? -time.dt : time.dt * 2)));
    wheels.value.forEach((w, i) => {
      const depth = must(og.physics.water(world, { x: w.position.x, y: w.position.y - 0.3, z: w.position.z }))?.depth ?? 0;
      // A shore is wet as far as it stands little over the water: no dust rises there.
      const shore = depth > 0.02 || must(og.physics.water(world, { x: w.position.x, y: w.position.y - 0.33 - 0.45, z: w.position.z })) !== null;
      if (shore) ride.damp = 1;
      const effort = Math.min(1, speed / 16 + w.slip * 0.6) * (i < 2 ? 0.45 : 1);
      // The bog's water is half mud: the wheels throw it as they throw the ground.
      const mire = ride.surface === Surface.Mud, off = w.contact && depth < (mire ? 0.4 : 0.08) ? effort * loose : 0, dry = Math.max(0, 1 - Math.max(wet * 2.2, ride.damp * 1.5));
      // Leaf litter and turf hold their dust.
      const dusty = ride.surface === Surface.Grass ? 0.05 : 1;
      // Snow lays the dust. Out of slush a wheel digs some clods, and the snow it throws hides the rest.
      const snowy = ride.surface === Surface.Snow ? 1 : ride.surface === Surface.Slush && !dragged ? 0.75 : 0, bare = snowy > 0 || dragged ? 0 : 1, half = ride.surface === Surface.Slush ? off * (dragged ? 0.5 : 0.16) : 0;
      const amounts = { snow: off * snowy, lumps: off * snowy * Math.min(1, 0.35 + w.slip * 2), dust: off * dry * dusty * bare, stones: off * dry * bare * Math.min(1, 0.25 + w.slip), mud: half + off * Math.max(0, wet * 1.4 - 0.4), slurry: off * (mire ? 0.7 + Math.min(0.3, depth * 4) : Math.max(0, wet - 0.6)) };
      const foot = { x: w.position.x, y: w.position.y - 0.33, z: w.position.z };
      for (const kind of KINDS) {
        const e = world.find(`fx/${kind}/${WHEELS[i]!}`)!;
        must(world.set(e, og.Transform, { position: foot, quaternion: thrown }));
        must(world.set(e, og.ParticleSystem, { emission: amounts[kind], opacity: kind === "dust" ? ride.haze : kind === "snow" ? Math.min(1, 0.4 + speed / 16) : 1 }));
      }
    });
  },
);
