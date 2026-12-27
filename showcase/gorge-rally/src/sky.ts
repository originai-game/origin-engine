// The day over the gorge: a dusty afternoon at the start, cloud over the
// woods, rain from the bridge on. It follows how far the truck has come.
import { defineSystem, og, type World } from "@origingame/engine";
import { Course, START, course } from "./course.ts";
import { must } from "./must.ts";
import { Rally } from "./rally.ts";

export function startSky(world: World): void {
  const sun = must(world.spawn({ name: "sun" }));
  must(world.insert(sun, og.DirectionalLight, { castShadow: true }));
  Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: 16.1, speed: 0, azimuth: 60 });
  Object.assign(must(world.resource(og.Clouds)), { enabled: true });
  Object.assign(must(world.resource(og.Wind)), { speed: 3.5, direction: { x: 0.8, y: 0, z: -0.6 } });
  Object.assign(must(world.resource(og.Weather)), { kind: "dust", intensity: 0.45, change: 18 });
  Object.assign(must(world.resource(og.WeatherState)), { soakTime: 22, puddleTime: 60, dustTime: 200, puddleLimit: 0.55, dustColor: { r: 0.42, g: 0.29, b: 0.17 } });
  Object.assign(must(world.resource(og.LensRain)), { enabled: true, amount: 0.5 });
}

export const Skies = defineSystem("Skies", { reads: [Rally, Course], writes: [og.Weather] }, (_q, _t, world) => {
  const c = course(world), w = must(world.resource(og.Weather));
  const done = (must(world.resource(Rally)).along - START) / (c.finish - START);
  const [kind, intensity] = done < 0.22 ? ["dust", 0.45] as const : done < 0.42 ? ["cloudy", 0.8] as const : done < 0.56 ? ["overcast", 1] as const : done < 0.68 ? ["rain", 0.7] as const : ["rain", 1.35] as const;
  if (w.kind !== kind) w.kind = kind;
  if (w.intensity !== intensity) w.intensity = intensity;
});
