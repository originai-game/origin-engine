// The farm's weather. og.Wind blows over it and the trees' leaves move
// with it (og.Sprite.sway); some days it rains (og.Weather, drawn as
// particles in the farm's 2D view), drawn at dawn from og.Rng, and the
// rain soaks the ground (og.WeatherState.wetness), which waters the field
// (src/crops.ts).
import { og, defineResource, defineSystem, u32, type World } from "@origingame/engine";
import { Dawn } from "./daylight.ts";
import { LAYER, must, type Command } from "./state.ts";

/** Days it rained so far. */
export const Rainfall = defineResource("FarmRainfall", { rainyDays: u32(), raining: u32() });

/** How likely a day is to dawn wet. */
const RAIN_CHANCE = 0.3;

export function startWeather(world: World): void {
  Object.assign(must(world.resource(og.Weather)), { kind: "clear", change: 4, layer: LAYER.birds + 10, radius: 12 });
  // A shower soaks the farm's ground in seconds and it dries over a day.
  Object.assign(must(world.resource(og.WeatherState)), { soakTime: 2, dryTime: 240 });
}

/** Start or stop the rain. */
function setRain(world: World, on: boolean): void {
  must(world.resource(og.Weather)).kind = on ? "rain" : "clear";
  const r = must(world.resource(Rainfall));
  if (on && r.raining === 0) r.rainyDays += 1;
  r.raining = on ? 1 : 0;
}

/** At each dawn the day's weather is drawn. */
export const DayWeather = defineSystem(
  "DayWeather",
  { reads: [Dawn, og.Rng], writes: [og.Weather, Rainfall] },
  (_q, _t, world) => {
    for (const ev of world.events(Dawn)) {
      setRain(world, must(world.resource(og.Rng)).fork(`weather-${ev.day}`).chance(RAIN_CHANCE));
    }
  },
);

/** Blow at `speed` m/s along +x. */
function setWind(world: World, speed: number): void {
  must(world.resource(og.Wind)).speed = speed;
}

export function weatherFacts(world: World) {
  const ws = must(world.resource(og.WeatherState));
  return { wind: must(world.resource(og.Wind)).speed, raining: must(world.resource(Rainfall)).raining, wetness: Math.round(ws.wetness * 100) / 100 };
}

export const weatherCommands: Record<string, Command> = {
  wind: { usage: "[S]", doc: "og.Wind blows along +x at S m/s (8, a fresh breeze): the trees' leaves move.", run: (world, args) => setWind(world, Number(args[0] ?? 8)) },
  rain: { usage: "[on|off]", doc: "Start (or stop) the rain: it soaks the ground and waters the field.", run: (world, args) => setRain(world, args[0] !== "off") },
};
