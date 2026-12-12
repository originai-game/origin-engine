import { defineResource, defineSystem, Entity, f32, og, str, u32, type WeatherKind, type World } from "@origingame/engine";

/** The sea mist's density in fair and cloudy weather: the far shore stays clear from the beach. */
const FAIR_MIST = 0.008;
/** The order R steps the island's weather through: the engine's kinds, then the island's own sea gale (an og.WeatherForm). */
const WEATHER_CYCLE = ["fair", "cloudy", "rain", "fog", "storm", "gale"] as const;
/** The day of the year the island's season stands at: early autumn. */
const SEASON_DAY = 285;

/** The sky over the island as the HUD shows it: the weather, the hour, the season, and the lightning seen. */
export const Skies = defineResource("Skies", {
  weatherIndex: u32(0),
  weatherKind: str(16, "fair"),
  hour: f32(10.5),
  temperature: f32(0),
  season: f32(0),
  strikes: u32(0),
  gale: Entity(),
});

function applyWeather(world: World, index: number): void {
  const skies = world.resource(Skies);
  const weather = world.resource(og.Weather);
  const fog = world.resource(og.Fog);
  const next = ((index % WEATHER_CYCLE.length) + WEATHER_CYCLE.length) % WEATHER_CYCLE.length;
  const kind = WEATHER_CYCLE[next]!;
  if (!skies.ok || !weather.ok) return;
  skies.value.weatherIndex = next;
  skies.value.weatherKind = kind;
  weather.value.form = kind === "gale" ? skies.value.gale : (0 as Entity);
  weather.value.kind = kind === "gale" ? "storm" : (kind as WeatherKind);
  weather.value.intensity = kind === "fog" ? 0.85 : 1.0;
  weather.value.change = 0;
  // Sea mist: height fog banks over the water in fog and the gale.
  if (fog.ok) fog.value.heightDensity = kind === "fog" ? 0.6 : kind === "gale" ? 0.25 : kind === "fair" || kind === "cloudy" ? FAIR_MIST : 0.04;
}

function advanceTimeOfDay(world: World, deltaHours: number): void {
  const dayNight = world.resource(og.DayNight);
  const time = world.resource(og.Time);
  const next = (((og.atmosphere.timeOfDay(world) + deltaHours) % 24) + 24) % 24;
  if (dayNight.ok) {
    const elapsed = time.ok ? time.value.elapsed : 0;
    dayNight.value.start = (((next - elapsed * dayNight.value.speed) % 24) + 24) % 24;
  }
}

/** The sun, the day, the season, the wind off the sea, the clouds' form, the sea gale's form and where lightning falls. */
export function startWeather(world: World): void {
  const sun = world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.4, y: -0.7, z: 0.5 }) });
  if (sun.ok) world.insert(sun.value, og.DirectionalLight, { intensity: 1.1, castShadow: true, shadowDistance: 120 });
  const dayNight = world.resource(og.DayNight);
  if (dayNight.ok) Object.assign(dayNight.value, { enabled: true, start: 10.5, speed: 1 / 90, azimuth: 65, tilt: 32 });
  const season = world.resource(og.Season);
  if (season.ok) Object.assign(season.value, { enabled: true, start: SEASON_DAY, speed: 0, latitude: 52, temperature: 11, sun: false });
  const wind = world.resource(og.Wind);
  if (wind.ok) Object.assign(wind.value, { direction: { x: 0.8, y: 0, z: -0.6 }, speed: 4.5, gust: 0.55, gustSize: 22 });
  const fog = world.resource(og.Fog);
  // The peak across the strait is only 390 m away at island scale, above the sea mist.
  if (fog.ok) Object.assign(fog.value, { density: 0.00125, start: 8, height: 2.5, falloff: 0.35, heightDensity: FAIR_MIST });

  // Tall sea-cumulus: the engine's cumulus form, lifted and built higher.
  const heaps = world.spawn({ name: "sky/heaps" });
  if (heaps.ok) {
    world.insert(heaps.value, og.CloudForm, { ...og.atmosphere.cloudForm("cumulus"), height: 1800, vigour: 0.9 });
    const clouds = world.resource(og.Clouds);
    if (clouds.ok) Object.assign(clouds.value, { lowForm: heaps.value, seed: 42 });
  }
  // The sea gale: a storm's numbers with a harder wind and more lightning.
  const gale = world.spawn({ name: "sky/gale" });
  if (gale.ok) world.insert(gale.value, og.WeatherForm, { ...og.atmosphere.weatherForm("storm"), wind: 18, gust: 0.9, lightning: 45, precipitation: 9 });
  const state = world.resource(og.WeatherState);
  if (state.ok) Object.assign(state.value, { lightningCenter: { x: 0, y: 0, z: 0 }, lightningRadius: 150 });
  const skies = world.resource(Skies);
  if (skies.ok) skies.value.gale = gale.ok ? gale.value : (0 as Entity);
  applyWeather(world, 0);
}

export const WeatherControl = defineSystem(
  "WeatherControl",
  {
    access: { resources: [og.Time, og.Season], resourcesWrite: [Skies, og.Weather, og.DayNight, og.Fog] },
    reads: [og.LightningStrike],
    state: "session",
    value: "playing",
  },
  (_q, _time, world) => {
    const skies = world.resource(Skies);
    if (!skies.ok) return;
    if (og.input.isActionJustPressed(world, "weather")) applyWeather(world, skies.value.weatherIndex + 1);
    if (og.input.isActionJustPressed(world, "time")) advanceTimeOfDay(world, 3.0);
    skies.value.hour = og.atmosphere.timeOfDay(world);
    const season = og.atmosphere.season(world);
    skies.value.temperature = season.temperature;
    skies.value.season = season.season;
    og.assert.always(season.day < 0 || (season.season >= 2 && season.season < 3), "the island stands in autumn", { season: season.season });
    for (const strike of world.events(og.LightningStrike)) {
      skies.value.strikes += 1;
      og.assert.reachable("lightning strikes the island", { strike: strike.strike });
    }
  },
);

export const weatherCommands = {
  weather_next(world: World) {
    const skies = world.resource(Skies);
    applyWeather(world, skies.ok ? skies.value.weatherIndex + 1 : 1);
  },
};

export function weatherFacts(world: World) {
  const skies = world.resource(Skies);
  const w = world.resource(og.Weather);
  return {
    weatherKind: skies.ok ? skies.value.weatherKind : "",
    galeDrawn: w.ok && skies.ok && w.value.drawnForm === skies.value.gale && skies.value.gale !== 0 ? 1 : 0,
    strikes: skies.ok ? skies.value.strikes : 0,
    temperature: skies.ok ? Math.round(skies.value.temperature) : 0,
    hour: skies.ok ? Math.round(skies.value.hour * 10) / 10 : 0,
  };
}
