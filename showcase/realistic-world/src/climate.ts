// The day and the weather: a day passes in twenty-four minutes and the
// weather moves through a fixed round, each spell building over a minute.
// The player may step the clock (T), the weather (R) and the graphics
// quality (G) on.
import { og, defineResource, defineSystem, bool, f32, u32, type GraphicsQuality, type WeatherKind, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** Game hours a simulated second: a day in 24 minutes. */
export const DAY_SPEED = 1 / 60;
/** The weather's round, a spell each: the kind, its intensity and how long it holds, in seconds. */
export const SPELLS: ReadonlyArray<{ kind: WeatherKind; intensity: number; seconds: number }> = [
  { kind: "fair", intensity: 1, seconds: 240 },
  { kind: "cloudy", intensity: 1, seconds: 150 },
  { kind: "rain", intensity: 1, seconds: 120 },
  { kind: "storm", intensity: 1, seconds: 90 },
  { kind: "drizzle", intensity: 1, seconds: 90 },
  { kind: "fog", intensity: 0.8, seconds: 120 },
  { kind: "clear", intensity: 1, seconds: 240 },
];
export const QUALITIES: readonly GraphicsQuality[] = ["low", "medium", "high"];

export const Climate = defineResource("Climate", {
  /** The spell of SPELLS drawn now. */
  spell: u32(),
  /** Seconds left in it. */
  left: f32(SPELLS[0]!.seconds),
  /** Whether the round moves on by itself (a view holds it). */
  auto: bool(true),
  /** The quality preset applied, an index into QUALITIES. */
  quality: u32(1),
});

export function defineClimateInput(world: World) {
  must(og.input.defineAction(world, { name: "time", label: "Pass the time", kind: "button", bindings: [{ control: "KeyT" }, { control: "pad.y" }] }));
  must(og.input.defineAction(world, { name: "weather", label: "Change the weather", kind: "button", bindings: [{ control: "KeyR" }, { control: "pad.x" }] }));
  must(og.input.defineAction(world, { name: "quality", label: "Graphics quality", kind: "button", bindings: [{ control: "KeyG" }, { control: "pad.back" }] }));
}

export function startClimate(world: World, hour: number) {
  const dayNight = must(world.resource(og.DayNight));
  dayNight.enabled = true;
  dayNight.speed = DAY_SPEED;
  dayNight.azimuth = 70;
  dayNight.tilt = 32;
  setHour(world, hour);
  setWeather(world, SPELLS[0]!.kind, SPELLS[0]!.intensity, true);
}

/** Sets the clock so it reads `hour` now and runs on from it. */
export function setHour(world: World, hour: number) {
  const dayNight = must(world.resource(og.DayNight));
  const elapsed = must(world.resource(og.Time)).elapsed;
  dayNight.start = (((hour - elapsed * dayNight.speed) % 24) + 24) % 24;
}

export function setWeather(world: World, kind: WeatherKind, intensity: number, now: boolean) {
  const weather = must(world.resource(og.Weather));
  weather.kind = kind;
  weather.intensity = intensity;
  weather.change = now ? 0 : 60;
}

export function setQuality(world: World, index: number) {
  const climate = must(world.resource(Climate));
  climate.quality = index % QUALITIES.length;
  must(og.render.applyQuality(world, QUALITIES[climate.quality]!));
}

export const Seasons = defineSystem("Seasons", {
  reads: [og.Time], writes: [Climate, og.DayNight, og.Weather, og.RenderSettings],
}, (_q, time, world) => {
  const climate = must(world.resource(Climate));
  if (og.input.isActionJustPressed(world, "time")) setHour(world, og.atmosphere.timeOfDay(world) + 1.5);
  if (og.input.isActionJustPressed(world, "quality")) setQuality(world, climate.quality + 1);
  const next = og.input.isActionJustPressed(world, "weather");
  if (climate.auto) climate.left -= time.dt;
  if (next || (climate.auto && climate.left <= 0)) {
    climate.spell = (climate.spell + 1) % SPELLS.length;
    const spell = SPELLS[climate.spell]!;
    climate.left = spell.seconds;
    setWeather(world, spell.kind, spell.intensity, false);
  }
});
