// The day over the valley: clear mountain air, a summer morning sun in the east
// over the driver's right shoulder, on the faces the stage drives towards, a few clouds about the tops.
import { og, type World } from "@origingame/engine";
import { must } from "./must.ts";

export function startSky(world: World): void {
  const sun = must(world.spawn({ name: "sun" }));
  must(world.insert(sun, og.DirectionalLight, { castShadow: true }));
  Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: 15.5, speed: 0, azimuth: 285 });
  Object.assign(must(world.resource(og.Clouds)), { enabled: true, shadows: 0.35, lowCoverage: 0.24, lowBase: 2900, middleCoverage: 0.12, middleBase: 6500 });
  Object.assign(must(world.resource(og.Wind)), { speed: 3.5, direction: { x: 0.8, y: 0, z: -0.6 } });
  Object.assign(must(world.resource(og.Weather)), { kind: "clear", intensity: 1, change: 18 });
  Object.assign(must(world.resource(og.WeatherState)), { soakTime: 22, puddleTime: 60, dustTime: 200, puddleLimit: 0.55, dustColor: { r: 0.42, g: 0.29, b: 0.17 } });
  Object.assign(must(world.resource(og.LensRain)), { enabled: true, amount: 0.5 });
}
