// The night: heavy rain under a city's lit cloud, and how the camera sees it.
import { og, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** The hour, from the first frame on: nothing before the loading screen is brighter than it. */
export function startHour(world: World): void {
  Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: 0.8, speed: 0 });
}

export function startNight(world: World): void {
  Object.assign(must(world.resource(og.Weather)), { kind: "rain", intensity: 0.9, change: 0, visibility: 900, wind: 1.6, gust: 0.3 });
  Object.assign(must(world.resource(og.WeatherState)), { soakTime: 0.1, puddleTime: 0.5, puddleLimit: 0.55 });
  Object.assign(must(world.resource(og.LensRain)), { enabled: true, amount: 0.12 });
  Object.assign(must(world.resource(og.GlobalIllumination)), { enabled: true, spacing: 1.2 });
  must(og.render.applyQuality(world, "high"));
}
